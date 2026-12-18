//! THE NAMING ENGINE: every face and edge of a result named, by one rule for every operation, and the names returned
//! as [`NamedAfter`] values. The C++ side makes no name: it carries labels through the history of each algorithm and
//! reports the facts of a shape; this module reads the document's names through [`NameLookup`] and never writes them.
//!
//! The principles (a name comes from the recipe and the history, never from the order of a walk; the same document
//! gives the same names; an edit renames only what it touched; the operand worked on keeps its name in a merge; the
//! last resort, where a face lies, is said by its role):
//!
//! 1. the role labels the operation gave are named by its [`qymcad_kernel_port::RoleRecipe`] (`roles`);
//! 2. the pieces of a split face are named after the face they were cut from and what cut them off (`pieces`), and
//!    the pieces the history did not tell, found on the surface of a named face (`pieces`);
//! 3. the faces the history was silent about are named after a named neighbour, in waves (`faces`);
//! 4. what has no named neighbour, a body brought in from a file or made of a mesh, by where it lies (`faces`);
//! 5. the edges after the pair of faces they run between, told apart by the faces at their ends and by where they
//!    stand (`edges`);
//! 6. the vertices after the three smallest names of the edges meeting there ([`vertices`]).
//!
//! Every label is read once (`qym_naming_facts`) and written once (`qym_naming_relabel`): the renames of every rule
//! are values, applied together at the end, so no rule reads what another half wrote.

mod edges;
mod faces;
mod order;
mod pieces;
mod roles;

use std::collections::{BTreeSet, HashMap, HashSet};

use qymcad_kernel_port::{
    Absorbed, EdgeName, FaceIndex, FaceName, MeetingEdge, NameId, NameLookup, NamedAfter, NewName, NoNames,
    PiecesTaken, ReadFaceName, SiteName, VertexName,
};

use crate::bridge::{self, Context, Label, NamingFacts, Refused, Relabel, Relabels, Shape};

pub(crate) use order::{NameOrder, Orders};
pub(crate) use roles::Recipe;

use order::smallest;

/// What a naming is asked with besides the shape: the recipe of the operation's roles, the document's names, and the
/// factor a brought-in body came at (a place is told in the frame of its file).
#[derive(Clone, Copy)]
pub(crate) struct NamingAsk<'a> {
    /// The recipe of the roles.
    pub(crate) recipe: Recipe<'a>,
    /// The document's names, read-only.
    pub(crate) book: &'a dyn NameLookup,
    /// The factor a brought-in body came at; 1.0 for every other.
    pub(crate) scale: f64,
    /// What a piece of a face alone in the body is named: a half of a split body takes the name of its whole.
    pub(crate) pieces: PiecesTaken,
}

/// The document's names with the names this naming gave beside them: what a rule asks to know a name, and where the
/// names given are kept for [`NamedAfter::new_names`].
pub(crate) struct Book<'a> {
    /// The document's names.
    lookup: &'a dyn NameLookup,
    /// Face names given here.
    faces: HashMap<NameId, FaceName>,
    /// Edge names given here.
    edges: HashMap<NameId, EdgeName>,
    /// Every name given here the document did not hold, in the order given.
    new: Vec<NewName>,
    /// The ids in `new`, so a name is told once.
    told: BTreeSet<NameId>,
}

impl<'a> Book<'a> {
    /// A book over the document's names.
    pub(crate) fn new(lookup: &'a dyn NameLookup) -> Book<'a> {
        Book { lookup, faces: HashMap::new(), edges: HashMap::new(), new: Vec::new(), told: BTreeSet::new() }
    }

    /// The face name of `id`.
    pub(crate) fn face(&self, id: NameId) -> Option<FaceName> {
        self.faces.get(&id).copied().or_else(|| self.lookup.face(id))
    }

    /// The edge name of `id`.
    pub(crate) fn edge(&self, id: NameId) -> Option<EdgeName> {
        self.edges.get(&id).copied().or_else(|| self.lookup.edge(id))
    }

    /// The id of a face name, told as new when the document does not hold it.
    pub(crate) fn face_id(&mut self, name: FaceName) -> NameId {
        let id = NameId::of_face(&name);
        self.faces.insert(id, name);
        if !self.lookup.knows(id) && self.told.insert(id) {
            self.new.push(NewName::Face { id, name });
        }
        id
    }

    /// The id of an edge name, told as new when the document does not hold it.
    pub(crate) fn edge_id(&mut self, name: EdgeName) -> NameId {
        let id = NameId::of_edge(&name);
        self.edges.insert(id, name);
        if !self.lookup.knows(id) && self.told.insert(id) {
            self.new.push(NewName::Edge { id, name });
        }
        id
    }

    /// The names given here the document does not hold.
    fn into_new(self) -> Vec<NewName> {
        self.new
    }
}

impl Orders for Book<'_> {
    fn face_of(&self, id: NameId) -> Option<FaceName> {
        self.face(id)
    }

    fn edge_of(&self, id: NameId) -> Option<EdgeName> {
        self.edge(id)
    }
}

/// The faces of a shape as the naming works on them: the live faces by label, and the name each holds now.
pub(crate) struct FaceNames {
    /// The live faces, in the order of the walk.
    pub(crate) live: Vec<Label>,
    /// The name each face holds now; a face not in it holds none yet.
    pub(crate) now: HashMap<Label, NameId>,
}

impl FaceNames {
    /// The name `face` holds now: its own when it is Named, the one a rule gave it otherwise.
    pub(crate) fn name(&self, face: Label) -> Option<NameId> {
        self.now.get(&face).copied().or_else(|| face.name())
    }

    /// The live faces holding no name yet.
    pub(crate) fn orphans(&self) -> Vec<Label> {
        self.live.iter().copied().filter(|f| self.name(*f).is_none()).collect()
    }

    /// The names the live faces hold now, each once: what a rule giving names face by face asks whether a name is taken
    /// in, keeping it up to date as it gives them. Asked of every live face for each name given, a rule naming the
    /// faces of a large blend walks the body once a name, quadratic in its faces.
    pub(crate) fn worn_names(&self) -> HashSet<NameId> {
        self.live.iter().filter_map(|face| self.name(*face)).collect()
    }

    /// `face` given `name`.
    pub(crate) fn give(&mut self, face: Label, name: NameId) {
        self.now.insert(face, name);
    }
}

/// What a naming gives back: the naming facts the document interns, and the name every Positional face landed as.
pub(crate) struct Naming {
    /// The names absorbed and given.
    pub(crate) after: NamedAfter,
    /// The name each face that came in labelled Positional took, by the place its label numbers: for a solid read from
    /// a file, the place the file's face colours count by.
    pub(crate) positional: Vec<ReadFaceName>,
}

/// The name every face labelled Positional before the naming took, by its place. A born shape numbers its faces from
/// 1 in the order of its walk (`qym_born`), the order the reader counts face colours and the display mesh of a read
/// solid in, so the place is the number less one. A Positional face the cleaning merged into another takes the name
/// of the face it gave way to.
fn positional(told: &NamingFacts, faces: &FaceNames) -> Vec<ReadFaceName> {
    let place = |label: Label| match label {
        Label::Positional { index } => index.checked_sub(1).map(|index| FaceIndex { index }),
        Label::Role(_) | Label::Named { .. } => None,
    };
    let mut out: Vec<ReadFaceName> = faces
        .live
        .iter()
        .filter_map(|f| Some(ReadFaceName { face: place(*f)?, name: faces.name(*f)? }))
        .chain(
            told.absorbed
                .iter()
                .filter_map(|a| Some(ReadFaceName { face: place(a.loser)?, name: faces.name(a.winner)? })),
        )
        .collect();
    out.sort();
    out.dedup_by_key(|r| r.face);
    out
}

/// THE FACES OF THIS OPERATION EACH FACE MERGED AWAY, by their names: a face of the operation merged into a face beside
/// it still tells the pieces it cut off, and the face it merged into is read as it too. The faces of other nodes it
/// absorbed are left out: they cut nothing off in this operation.
fn merged_into(told: &NamingFacts, recipe: &Recipe<'_>, book: &mut Book<'_>) -> HashMap<Label, Vec<NameId>> {
    let mut merged: HashMap<Label, Vec<NameId>> = HashMap::new();
    for a in &told.absorbed {
        let Some(loser) = recipe.label_name(a.loser, book) else { continue };
        if book.face(loser).is_some_and(|name| name.node == recipe.node) {
            merged.entry(a.winner).or_default().push(loser);
        }
    }
    merged
}

/// Every face and edge of `shape` named, the labels written back, the names returned.
///
/// # Errors
///
/// The refusal of an entry of the naming; a shape that cannot be named is not landed.
pub(crate) fn name(cx: &Context, shape: &mut Shape, ask: NamingAsk<'_>) -> Result<Naming, Refused> {
    bridge::unshare_edges(cx, shape)?;
    let told = bridge::facts(cx, shape)?;
    let mut book = Book::new(ask.book);
    let mut faces = FaceNames { live: live_faces(&told), now: HashMap::new() };
    roles::name_roles(&ask.recipe, &mut faces, &mut book);
    let duplicates = roles::duplicates(&mut faces);
    let mut splits = pieces::recorded(&ask.recipe, &told, &mut book);
    splits.extend(duplicates);
    let node = ask.recipe.node;
    let merged_into = merged_into(&told, &ask.recipe, &mut book);
    let told_pieces = |splits| pieces::PieceAsk { node, facts: &told, splits, merged_into: &merged_into };
    pieces::name(cx, shape, told_pieces(&splits), &mut faces, &mut book)?;
    let untold = pieces::untold(&told, &faces, &book);
    pieces::name(cx, shape, told_pieces(&untold), &mut faces, &mut book)?;
    if ask.pieces == PiecesTaken::Whole {
        pieces::wholes(&mut faces, &book);
    }
    faces::seams(ask.recipe.node, &told, &mut faces, &mut book);
    faces::placed(faces::PlacedAsk { node: ask.recipe.node, scale: ask.scale, facts: &told }, &mut faces, &mut book);
    let edge_names = edges::name(&told, &faces, &mut book);
    let face_relabels: Vec<Relabel> = faces
        .live
        .iter()
        .filter_map(|f| {
            let name = faces.name(*f)?;
            let order = book.face_ranked(name).order;
            (f.name() != Some(name)).then_some(Relabel { from: *f, to: name, order })
        })
        .collect();
    let edge_relabels: Vec<Relabel> = edge_names
        .given
        .iter()
        .map(|g| Relabel { from: g.edge, to: g.name, order: book.edge_ranked(g.name).order })
        .collect();
    bridge::relabel(cx, shape, Relabels { faces: &face_relabels, edges: &edge_relabels })?;
    // a loser of this operation told by its role yields under the name its role gives, as the released program recorded
    // the number it had handed the face
    let mut absorbed: Vec<Absorbed> = Vec::new();
    for a in &told.absorbed {
        let (Some(loser), Some(winner)) = (ask.recipe.label_name(a.loser, &mut book), faces.name(a.winner)) else {
            continue;
        };
        if loser != winner {
            absorbed.push(Absorbed { loser, winner });
        }
    }
    absorbed.extend(edge_names.yielded);
    let positional = positional(&told, &faces);
    Ok(Naming { after: NamedAfter { absorbed, new_names: book.into_new() }, positional })
}

/// The step a place is rounded to, as steps per millimetre.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Grain {
    /// Steps per millimetre: `1e3` rounds to a micrometre.
    pub(crate) per_unit: f64,
}

/// `value` rounded to a step of `1 / grain.per_unit`, with no sign on zero: what a place is keyed and ordered by, so
/// the same place keys alike whether it came out as `0.0` or `-0.0`.
pub(crate) fn rounded(value: f64, grain: Grain) -> f64 {
    let r = (value * grain.per_unit).round();
    if r == 0.0 { 0.0 } else { r }
}

/// The live faces of a shape: every face the facts place, once, in the order of the walk.
fn live_faces(told: &NamingFacts) -> Vec<Label> {
    let mut seen = BTreeSet::new();
    told.face_places.iter().map(|p| p.face).filter(|f| seen.insert(*f)).collect()
}

/// The document's names with the names a landing gave beside them, as the order of names reads them.
struct Given<'a> {
    /// The document's names.
    lookup: &'a dyn NameLookup,
    /// Face names given by the landing.
    faces: HashMap<NameId, FaceName>,
    /// Edge names given by the landing.
    edges: HashMap<NameId, EdgeName>,
}

impl Orders for Given<'_> {
    fn face_of(&self, id: NameId) -> Option<FaceName> {
        self.faces.get(&id).copied().or_else(|| self.lookup.face(id))
    }

    fn edge_of(&self, id: NameId) -> Option<EdgeName> {
        self.edges.get(&id).copied().or_else(|| self.lookup.edge(id))
    }
}

/// THE NAMES OF THE VERTICES OF A SHAPE NO DOCUMENT HOLDS, by their place among the listing's vertices: [`vertices`]
/// with the edges ranked by no table of names ([`NoNames`]) - a copy drawn, the edges a question reads.
pub(crate) fn vertices_of_no_document(meetings: &[Vec<MeetingEdge>]) -> Vec<Option<NameId>> {
    vertices(meetings, &NoNames, &mut NamedAfter::default())
}

/// The name of every vertex of a listing, by its place among the listing's vertices: the three smallest names of the
/// edges meeting there (`meetings`, as [`crate::door::land::meetings`] reads them off the listing), smallest by the
/// order of names ([`order`]) as the released program took them, so a vertex with four edges or more is named as a
/// document it saved holds it; a vertex one edge alone ends at by the end of it that stands there ([`VertexEnd`]);
/// `None` for a vertex no named edge meets. The names the document does not hold yet are
/// added to `after`.
pub(crate) fn vertices(
    meetings: &[Vec<MeetingEdge>],
    lookup: &dyn NameLookup,
    after: &mut NamedAfter,
) -> Vec<Option<NameId>> {
    let mut given = Given { lookup, faces: HashMap::new(), edges: HashMap::new() };
    for new in &after.new_names {
        match new {
            NewName::Face { id, name } => {
                given.faces.insert(*id, *name);
            }
            NewName::Edge { id, name } => {
                given.edges.insert(*id, *name);
            }
            NewName::Vertex { .. } => {}
        }
    }
    let rank = |id: NameId| given.edge_ranked(id);
    let three: Vec<Vec<NameId>> =
        meetings.iter().map(|met| smallest(met.iter().map(|m| m.edge), &rank, VertexName::MOST_EDGES)).collect();
    let mut told: BTreeSet<NameId> = after
        .new_names
        .iter()
        .filter_map(|n| match n {
            NewName::Vertex { id, .. } => Some(*id),
            NewName::Face { .. } | NewName::Edge { .. } => None,
        })
        .collect();
    three
        .into_iter()
        .zip(meetings)
        .map(|(met, all)| {
            if met.is_empty() {
                return None;
            }
            let name = VertexName::of_meetings(all, met);
            let id = NameId::of_vertex(&name);
            if !lookup.knows(id) && told.insert(id) {
                after.new_names.push(NewName::Vertex { id, name });
            }
            Some(id)
        })
        .collect()
}

/// The name a hole site's wall takes its source from.
pub(crate) fn site_names(sites: &[qymcad_kernel_port::HoleSite]) -> Vec<SiteName> {
    sites.iter().map(|s| s.name).collect()
}
