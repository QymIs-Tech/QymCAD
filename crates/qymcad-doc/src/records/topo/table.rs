//! The table of topological names: name id to name, for faces, edges and vertices, and the record of names that gave
//! way in a merge. It is derived data: the rebuild owns it and fills it from what every landing reports, and it is
//! never stored in the document, in an undo step, in the dirty key or in the file. A reference holds a [`NameId`],
//! the content hash of its name, so the rebuild of a document read from a file gives the same ids again and every
//! reference resolves against the table the rebuild made. The type lives here, beside [`TopoRef`], because the
//! copy of a part reads the names of the original from it to rename what the copy's references stand on.
//!
//! The table only grows while a rebuild runs. An id is the hash of its name, so it can never come to mean another
//! name; a name is kept after its node is deleted, so a reference to it still reads as a lost face of a known
//! recipe, not as noise.

use super::{EdgeName, NameId, TopoName, TopoRole, VertexName};

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use qymcad_kernel_port::{Absorbed, EndFaces, FacePair, NameLookup, NameSource, NamedAfter, NewName, NodeKey};
use qymcad_phrase::{Phrase, Said, Tone, key};

/// The most steps a walk through absorbed names and pieces takes. A piece returns to its whole and that whole may have
/// yielded to a neighbour, so the walk goes on while there is somewhere to go; the limit keeps a damaged table from
/// looping. Eight steps were never reached on the example documents (the longest chain seen was three).
const ABSORB_WALK: usize = 8;

/// The names of a document.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct NameTable {
    /// Face names by id.
    faces: BTreeMap<NameId, TopoName>,
    /// Edge names by id.
    edges: BTreeMap<NameId, EdgeName>,
    /// Vertex names by id.
    vertices: BTreeMap<NameId, VertexName>,
    /// Absorbed names: the name that gave way -> the name of the merged element.
    ///
    /// Merging coplanar faces into one legitimately collapses two named faces into one, and one of the names has to
    /// give way. Without this record it simply disappeared, taking everything that stood on it: a single sketch edit
    /// lost six walls and eighteen edge names, leaving a fillet without its edges. The yielding name is remembered, so
    /// a reference to it finds the merged face. This is a record of the merge having happened, reported by the kernel,
    /// not a fallback that guesses from geometry.
    ///
    /// Ordered, because it is written to the file: a hash order changes between runs, and saving one document twice
    /// gave two files differing in thousands of lines with nothing edited in between.
    absorbed: BTreeMap<NameId, NameId>,
}

/// What kind of element a name names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TopoKind {
    /// A face.
    Face,
    /// An edge.
    Edge,
    /// A vertex.
    Vertex,
}

/// A name the table refused to file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameClash {
    /// Another name already holds this id: two names hash to one id. The table keeps the first; the second would make
    /// every reference to the first ambiguous.
    Collision {
        /// The id.
        id: NameId,
    },
    /// The id handed in with a name is not the hash of that name.
    Misfiled {
        /// The id handed in.
        id: NameId,
    },
}

impl Said for NameClash {
    fn phrase(&self) -> Phrase {
        match self {
            NameClash::Collision { .. } => Phrase::new(key!("topo-name-collision")),
            NameClash::Misfiled { .. } => Phrase::new(key!("topo-name-misfiled")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            NameClash::Collision { .. } | NameClash::Misfiled { .. } => Tone::Error,
        }
    }
}

/// Whether a live element of the same recipe is a piece where the reference is a piece and whole where it is whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PieceMatch {
    /// Both pieces, or both whole.
    Same,
    /// One a piece, the other whole.
    Different,
}

/// An element of the same recipe as a reference.
#[derive(Clone, Copy, Debug)]
struct RecipeHit {
    /// Its name.
    id: NameId,
    /// Whether it is a piece alike the reference.
    piece: PieceMatch,
}

/// The recipe of a face without its piece: who made it, in what role, from what. Two pieces of one wall share it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Recipe {
    node: NodeKey,
    role: TopoRole,
    source: NameSource,
}

impl Recipe {
    fn of(name: &TopoName) -> Recipe {
        Recipe { node: name.node, role: name.role, source: name.source }
    }
}

/// A name with the id it is to be filed under, as the kernel handed it and as hashed here.
struct Filing<'a, N> {
    given: NameId,
    hashed: NameId,
    name: &'a N,
}

/// Whether a face name names a piece of a split face rather than a whole face.
fn is_piece(name: &TopoName) -> bool {
    name.piece != 0 || name.cut.is_some()
}

/// The name of the whole face a piece was cut from.
fn whole_of(name: &TopoName) -> TopoName {
    TopoName { piece: 0, cut: None, ..*name }
}

/// Files `filing` on `shelf`: the id must be the hash of the name, and an id already filed must hold the same name.
fn file<N: PartialEq + Clone>(shelf: &mut BTreeMap<NameId, N>, filing: &Filing<'_, N>) -> Result<NameId, NameClash> {
    if filing.given != filing.hashed {
        return Err(NameClash::Misfiled { id: filing.given });
    }
    match shelf.get(&filing.hashed) {
        Some(held) if held == filing.name => Ok(filing.hashed),
        Some(_) => Err(NameClash::Collision { id: filing.hashed }),
        None => {
            shelf.insert(filing.hashed, filing.name.clone());
            Ok(filing.hashed)
        }
    }
}

impl NameTable {
    /// The table of a document nothing was built for yet: no names. A constant, so a reader with no rebuild behind it
    /// can hand out a `&'static` empty table from a `static` instead of holding one of its own.
    pub const EMPTY: NameTable = NameTable {
        faces: BTreeMap::new(),
        edges: BTreeMap::new(),
        vertices: BTreeMap::new(),
        absorbed: BTreeMap::new(),
    };

    /// What kind of element `id` names, when the table holds it.
    #[must_use]
    pub fn kind(&self, id: NameId) -> Option<TopoKind> {
        if self.faces.contains_key(&id) {
            Some(TopoKind::Face)
        } else if self.edges.contains_key(&id) {
            Some(TopoKind::Edge)
        } else if self.vertices.contains_key(&id) {
            Some(TopoKind::Vertex)
        } else {
            None
        }
    }

    /// The face name of `id`.
    #[must_use]
    pub fn face_name(&self, id: NameId) -> Option<&TopoName> {
        self.faces.get(&id)
    }

    /// The edge name of `id`.
    #[must_use]
    pub fn edge_name(&self, id: NameId) -> Option<&EdgeName> {
        self.edges.get(&id)
    }

    /// The vertex name of `id`.
    #[must_use]
    pub fn vertex_name(&self, id: NameId) -> Option<&VertexName> {
        self.vertices.get(&id)
    }

    /// Every face id, in order. A copy of a part gets new node ids and so new face names; the references of the
    /// copied nodes (a thread on an edge, a shell on faces) have to move onto them, and the clone reads the names of
    /// the original here. Without that a copy of a threaded part reported a missing crest, because its reference led
    /// to a name of the original.
    pub fn face_ids(&self) -> impl Iterator<Item = NameId> + '_ {
        self.faces.keys().copied()
    }

    /// Every edge id, in order. See [`NameTable::face_ids`].
    pub fn edge_ids(&self) -> impl Iterator<Item = NameId> + '_ {
        self.edges.keys().copied()
    }

    /// Every vertex id, in order. See [`NameTable::face_ids`].
    pub fn vertex_ids(&self) -> impl Iterator<Item = NameId> + '_ {
        self.vertices.keys().copied()
    }

    /// Every recorded absorption, in the order of the names that gave way.
    pub fn absorptions(&self) -> impl Iterator<Item = Absorbed> + '_ {
        self.absorbed
            .keys()
            .filter_map(|loser| self.absorbed.get(loser).map(|winner| Absorbed { loser: *loser, winner: *winner }))
    }

    /// The table of the names a file of an earlier schema held, each filed once: what the references of its document
    /// read until its first rebuild. A name that clashes with one filed already is left to the rebuild.
    #[must_use]
    pub fn holding(held: &[NewName]) -> NameTable {
        let mut names = NameTable::default();
        for name in held {
            let _taken = names.intern(name);
        }
        names
    }

    /// Files one name the kernel gave.
    ///
    /// # Errors
    ///
    /// [`NameClash::Misfiled`] when the id is not the hash of the name, [`NameClash::Collision`] when another name
    /// already holds the id (of any kind).
    pub fn intern(&mut self, new: &NewName) -> Result<NameId, NameClash> {
        match new {
            NewName::Face { id, name } => {
                let hashed = NameId::of_face(name);
                self.refuse_other_kind(hashed, TopoKind::Face)?;
                file(&mut self.faces, &Filing { given: *id, hashed, name })
            }
            NewName::Edge { id, name } => {
                let hashed = NameId::of_edge(name);
                self.refuse_other_kind(hashed, TopoKind::Edge)?;
                file(&mut self.edges, &Filing { given: *id, hashed, name })
            }
            NewName::Vertex { id, name } => {
                let hashed = NameId::of_vertex(name);
                self.refuse_other_kind(hashed, TopoKind::Vertex)?;
                file(&mut self.vertices, &Filing { given: *id, hashed, name })
            }
        }
    }

    /// Refuses an id already filed as a name of another kind. The ids are tagged by kind before hashing, so this is a
    /// collision of the hash, never two kinds meaning one element.
    fn refuse_other_kind(&self, id: NameId, kind: TopoKind) -> Result<(), NameClash> {
        match self.kind(id) {
            Some(held) if held != kind => Err(NameClash::Collision { id }),
            Some(_) | None => Ok(()),
        }
    }

    /// Takes in the naming facts of one landed body: files every new name, forgets the absorptions whose name is alive
    /// again, and records the merges of this landing. `live` is every face and edge name the landed body carries
    /// (the names of [`qymcad_kernel_port::Landed::built`]).
    ///
    /// A record "name A gave way to name B" is true exactly as long as nothing carries A. A rebuild with other values
    /// can bring face A back, and then the old record misleads: a live name is mapped onto another and the reference
    /// looks for itself in the wrong place. Measured: both candidates of an edge came out 80 mm from where it was
    /// picked, because both faces of its pair had been reduced to absorbers that no longer existed. So every landing
    /// drops the records of the names it carries.
    ///
    /// # Errors
    ///
    /// The first [`NameClash`] met; names filed before it stay filed (each is valid on its own).
    pub fn land(&mut self, named: &NamedAfter, live: &[NameId]) -> Result<(), NameClash> {
        for new in &named.new_names {
            self.intern(new)?;
        }
        let live: BTreeSet<NameId> = live.iter().copied().collect();
        self.forget_absorbed(&live);
        for merge in &named.absorbed {
            self.absorb(*merge);
        }
        Ok(())
    }

    /// Records that `merge.loser` gave its element to `merge.winner`. No chain is built: when the winner itself once
    /// gave way, the record points straight at the last one, so a lookup stays one step and a cycle is impossible by
    /// construction. A record between unknown names, of a name to itself, or a mutual one (nobody left to follow) is
    /// not made.
    fn absorb(&mut self, merge: Absorbed) {
        if merge.loser == merge.winner || self.kind(merge.loser).is_none() || self.kind(merge.winner).is_none() {
            return;
        }
        let target = self.absorbed_face(merge.winner).unwrap_or(merge.winner);
        if target == merge.loser {
            return;
        }
        self.absorbed.insert(merge.loser, target);
        for followed in self.absorbed.values_mut() {
            if *followed == merge.loser {
                *followed = target;
            }
        }
    }

    /// Drops the absorptions whose name is alive again. `live` is a set: a slice walked for every record costs the records
    /// times the faces and edges of the body landed.
    fn forget_absorbed(&mut self, live: &BTreeSet<NameId>) {
        self.absorbed.retain(|loser, _| !live.contains(loser));
    }

    /// The whole a piece was cut from, when the table holds that whole.
    fn whole_of_piece(&self, id: NameId) -> Option<NameId> {
        let name = self.faces.get(&id)?;
        if !is_piece(name) {
            return None;
        }
        let whole = NameId::of_face(&whole_of(name));
        self.faces.contains_key(&whole).then_some(whole)
    }

    /// The name a face gave way to, if it gave way at all.
    ///
    /// Two cases, both a recorded fact rather than a search for something similar:
    ///
    /// 1. An absorption when coplanar faces merged, reported by the kernel.
    /// 2. A piece returned to the whole. "Piece k of face F" is by construction part of F. When the operation stopped
    ///    splitting that face, the piece is gone while F is there, and everything that stood on the piece stands on
    ///    F. This follows from the name itself; no geometry is checked. A sketch edit collapsed four pieces back and
    ///    left a fillet without four of its edges.
    ///
    /// The two chain: a piece returns to its whole, which may itself have yielded to a neighbour. The walk goes on
    /// while there is somewhere to go, at most eight steps.
    #[must_use]
    pub fn absorbed_face(&self, id: NameId) -> Option<NameId> {
        let mut current = id;
        for _ in 0..ABSORB_WALK {
            let next = self.absorbed.get(&current).copied().or_else(|| self.whole_of_piece(current));
            match next {
                Some(n) if n != current => current = n,
                Some(_) | None => break,
            }
        }
        (current != id).then_some(current)
    }

    /// Where a former name leads, for faces and edges alike.
    ///
    /// An edge has no recipe of its own: it is named by the pair of its faces, so once a face is absorbed the edge is
    /// named by the new pair. An edge name is therefore translated face by face, and only to a name the table already
    /// holds: nothing carries a name that was never given. An edge that gave way itself (in a merge, or a name that
    /// told another pair than the edge runs between) is recorded under its own name, and the record is asked before
    /// its faces; the name its faces translate to may have given way the same way. Measured on a sample: a reference
    /// to "piece 1 of a wall beside itself" went through its whole to the edge once wearing that name, now named after
    /// the wall a cut put beside it, and without the second record it took the seam of the wall, the one other edge of
    /// that pair: the rounding lost its surface without a word.
    #[must_use]
    pub fn absorbed_target(&self, id: NameId) -> Option<NameId> {
        let Some(edge) = self.edges.get(&id) else {
            return self.absorbed_face(id);
        };
        if let Some(target) = self.absorbed.get(&id) {
            return Some(*target);
        }
        let translated = self.translated_edge(edge);
        if translated == *edge {
            return None;
        }
        let target = NameId::of_edge(&translated);
        if !self.edges.contains_key(&target) {
            return None;
        }
        Some(self.absorbed.get(&target).copied().unwrap_or(target))
    }

    /// Where a former name leads among the live elements `live` (faces, or edges): [`NameTable::absorbed_target`],
    /// kept only when it is one of them, and a piece returned to its whole only while the face is whole again. With
    /// another piece of the same whole alive, the whole is a neighbour of the piece, not the piece: an edge of piece 1
    /// read as the edge of the whole is the edge of the piece beside it. Measured on a sample: 20 picked edges of a
    /// rounding moved onto the pieces beside theirs once the pieces were renumbered, and the rounding changed its shape
    /// without a word. The reference then goes on to the steps after the record, which take nothing between two
    /// pieces.
    #[must_use]
    pub fn absorbed_target_among(&self, id: NameId, live: &[NameId]) -> Option<NameId> {
        let target = self.absorbed_target(id).filter(|t| live.contains(t))?;
        if self.absorbed.contains_key(&id) {
            return Some(target);
        }
        let pieces: Vec<Recipe> = self
            .faces_of(id)
            .into_iter()
            .filter(|f| !self.absorbed.contains_key(f))
            .filter_map(|f| self.faces.get(&f))
            .filter(|n| is_piece(n))
            .map(Recipe::of)
            .collect();
        if pieces.is_empty() {
            return Some(target);
        }
        // A piece named after what cut it off keeps piece number 0, so pieces are told by `is_piece`, not by the
        // number (measured on the filter: "piece 1" went to the edge of the whole on the other side of the part).
        let split_still = live
            .iter()
            .flat_map(|d| self.faces_of(*d))
            .filter_map(|f| self.faces.get(&f))
            .any(|n| is_piece(n) && pieces.contains(&Recipe::of(n)));
        (!split_still).then_some(target)
    }

    /// The faces of an element: the pair of an edge, or a face itself.
    fn faces_of(&self, id: NameId) -> Vec<NameId> {
        match self.edges.get(&id) {
            Some(edge) => vec![edge.faces.low(), edge.faces.high()],
            None => vec![id],
        }
    }

    /// The canonical form of an edge name: its pair and the faces at its ends reduced to where they were absorbed,
    /// pieces to their wholes.
    ///
    /// An edge is named by a pair of faces, and a later operation may split one of them: the edge then lies between a
    /// piece and a neighbour and is named differently, although it is the same edge of the same body. The converse
    /// holds too. Reducing both faces equates these records, and a reference survives either change. This is a
    /// translation by the structure of the name: there is not a single coordinate here.
    #[must_use]
    pub fn canonical_edge(&self, id: NameId) -> Option<EdgeName> {
        self.edges.get(&id).map(|e| self.translated_edge(e))
    }

    /// An edge name with every face of it (its pair and the faces at its ends) taken where it was absorbed. One rule
    /// for both sides: a piece used to be reduced only to its whole and a whole only to its absorber, so "piece 177"
    /// and "177" were reduced differently and one edge compared against itself as different.
    fn translated_edge(&self, edge: &EdgeName) -> EdgeName {
        let whole = |d: NameId| self.absorbed_face(d).unwrap_or(d);
        EdgeName {
            faces: FacePair::of([whole(edge.faces.low()), whole(edge.faces.high())]),
            ends: EndFaces::of([edge.ends.first().map(whole), edge.ends.second().map(whole)]),
            index: edge.index,
        }
    }

    /// The one live element of the same recipe as `id` among `live`: a face made by the same node in the same role
    /// from the same source (another piece of it), or an edge between two such faces, either way round. A translation
    /// by the structure of the name, not a search by place: taken only when exactly one element answers, since two
    /// pieces of one wall are two places, and a guess between them is worse than a reference said lost.
    #[must_use]
    pub fn same_recipe(&self, id: NameId, live: &[NameId]) -> Option<NameId> {
        match self.recipe_hits(id, live)?.as_slice() {
            [one] => Some(one.id),
            [] | [_, _, ..] => None,
        }
    }

    /// The other piece: of the live elements of the same recipe as `id`, the one that is a piece where `id` is a piece
    /// and whole where it is whole. Of two pieces of a wall, one keeps the name of the whole, and a reference to the
    /// other is the other. Measured on the filter: an edit brought the walls of another window beside the halves of a
    /// wall, the half named after what cut it off came under a number, and a rounding's references to it, with no place
    /// recorded, were lost. Asked after the place, which witnesses better where it was picked.
    #[must_use]
    pub fn other_piece(&self, id: NameId, live: &[NameId]) -> Option<NameId> {
        let hits = self.recipe_hits(id, live)?;
        let alike: Vec<&RecipeHit> = hits.iter().filter(|h| h.piece == PieceMatch::Same).collect();
        match alike.as_slice() {
            [one] => Some(one.id),
            [] | [_, _, ..] => None,
        }
    }

    /// The live elements of the same recipe as `id`, each with whether it is a piece where `id` is a piece.
    fn recipe_hits(&self, id: NameId, live: &[NameId]) -> Option<Vec<RecipeHit>> {
        let piece_match = |a: &TopoName, b: &TopoName| {
            if is_piece(a) == is_piece(b) { PieceMatch::Same } else { PieceMatch::Different }
        };
        if let Some(edge) = self.edges.get(&id) {
            let a = self.faces.get(&edge.faces.low())?;
            let b = self.faces.get(&edge.faces.high())?;
            let pair = |other: &EdgeName| -> Option<PieceMatch> {
                let p = self.faces.get(&other.faces.low())?;
                let q = self.faces.get(&other.faces.high())?;
                let both = |x: &TopoName, y: &TopoName| {
                    if piece_match(p, x) == PieceMatch::Same && piece_match(q, y) == PieceMatch::Same {
                        PieceMatch::Same
                    } else {
                        PieceMatch::Different
                    }
                };
                if Recipe::of(p) == Recipe::of(a) && Recipe::of(q) == Recipe::of(b) {
                    Some(both(a, b))
                } else if Recipe::of(p) == Recipe::of(b) && Recipe::of(q) == Recipe::of(a) {
                    Some(both(b, a))
                } else {
                    None
                }
            };
            return Some(
                live.iter()
                    .copied()
                    .filter(|d| *d != id)
                    .filter_map(|d| self.edges.get(&d).and_then(pair).map(|piece| RecipeHit { id: d, piece }))
                    .collect(),
            );
        }
        let name = self.faces.get(&id)?;
        Some(
            live.iter()
                .copied()
                .filter(|d| *d != id)
                .filter_map(|d| {
                    let other = self.faces.get(&d)?;
                    (Recipe::of(other) == Recipe::of(name))
                        .then_some(RecipeHit { id: d, piece: piece_match(other, name) })
                })
                .collect(),
        )
    }

    /// The ids whose name does not hash to them: a table that was not filed through [`NameTable::intern`]. Read by
    /// the rebuild that owns the table.
    #[must_use]
    pub fn misfiled(&self) -> Vec<NameId> {
        let faces = self.face_ids().filter(|id| self.faces.get(id).is_some_and(|n| NameId::of_face(n) != *id));
        let edges = self.edge_ids().filter(|id| self.edges.get(id).is_some_and(|n| NameId::of_edge(n) != *id));
        let vertices =
            self.vertex_ids().filter(|id| self.vertices.get(id).is_some_and(|n| NameId::of_vertex(n) != *id));
        faces.chain(edges).chain(vertices).collect()
    }

    /// The absorptions that name an id the table does not hold, or follow another record (a chain the table never
    /// builds). Read by the rebuild that owns the table.
    #[must_use]
    pub fn dangling_absorptions(&self) -> Vec<Absorbed> {
        self.absorptions()
            .filter(|a| {
                self.kind(a.loser).is_none() || self.kind(a.winner).is_none() || self.absorbed.contains_key(&a.winner)
            })
            .collect()
    }
}

impl NameLookup for NameTable {
    fn knows(&self, id: NameId) -> bool {
        self.kind(id).is_some()
    }

    fn face(&self, id: NameId) -> Option<TopoName> {
        self.faces.get(&id).copied()
    }

    fn edge(&self, id: NameId) -> Option<EdgeName> {
        self.edges.get(&id).copied()
    }
}
