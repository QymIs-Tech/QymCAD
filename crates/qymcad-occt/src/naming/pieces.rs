//! The pieces of a split face: one piece keeps the name of the whole, every other is named after what cut it off -
//! the face of the node beside it first in the order of its recipe, and the side of that face it lies on - and
//! numbered among the pieces cut off alike. Neither depends on how many other pieces there are, so taking one piece
//! away renames no other.
//!
//! Measured on the examples before this rule: numbered by their place among all the pieces, an edit that closed a gap
//! took one piece away and renumbered the rest (8 faces that did not move renamed over the matrix of edits of the
//! filter, the case and the vacuum cleaner).

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use qymcad_kernel_port::{CutOff, FaceName, FaceRole, NameId, NameSource, NodeKey, Side};
use qymcad_math::Point3;

use super::roles::Recipe;
use super::{Book, FaceNames, Grain, rounded};
use crate::bridge::{self, Context, Label, NamingFacts, Refused, Shape};

/// The pieces of the face a place is measured to: a micrometre. Two pieces the recipe cannot tell apart are told by
/// where they stand to this, never by the number the kernel gave them.
const PIECE_PLACE: Grain = Grain { per_unit: 1e3 };

/// A piece of a face and the name of the face it was cut from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Split {
    /// The piece.
    pub(crate) piece: Label,
    /// The name of the whole.
    pub(crate) origin: NameId,
}

/// What the naming of one set of pieces reads.
#[derive(Clone, Copy)]
pub(crate) struct PieceAsk<'a> {
    /// The node of the operation: the faces of the node beside a piece are what cut it off.
    pub(crate) node: NodeKey,
    /// The facts of the shape.
    pub(crate) facts: &'a NamingFacts,
    /// The pieces.
    pub(crate) splits: &'a [Split],
    /// The names of the faces of the operation each face merged away, by the face they merged into: a face beside a
    /// piece cut it off under the name of a face of the node it absorbed.
    pub(crate) merged_into: &'a HashMap<Label, Vec<NameId>>,
}

/// The pieces the history recorded, after the names of the faces they were cut from.
pub(super) fn recorded(recipe: &Recipe<'_>, told: &NamingFacts, book: &mut Book<'_>) -> Vec<Split> {
    told.face_splits
        .iter()
        .filter_map(|s| Some(Split { piece: s.face, origin: recipe.label_name(s.split_of, book)? }))
        .collect()
}

/// THE PIECES THE HISTORY DID NOT TELL: a nameless face on one surface of the kernel with named faces that are all the
/// whole or pieces of one face, that face standing among them, is a piece of it. Measured on the filter: a window
/// through a tube widened, the history told only the upper half of a wall; the lower half was named as a seam after
/// the tube beside it, and the upper half took the name of the whole. A recorded fact of the kernel - the pieces of a
/// split face keep its surface - not a search by place.
pub(super) fn untold(told: &NamingFacts, faces: &FaceNames, book: &Book<'_>) -> Vec<Split> {
    let live: HashSet<Label> = faces.live.iter().copied().collect();
    let mut on: BTreeMap<Label, BTreeSet<Label>> = BTreeMap::new();
    for row in &told.same_surfaces {
        let group = on.entry(row.first).or_default();
        group.insert(row.first);
        group.insert(row.face);
    }
    let whole = |name: FaceName| FaceName { piece: 0, cut: None, ..name };
    let mut out = Vec::new();
    for group in on.values() {
        let members: Vec<Label> = group.iter().copied().filter(|f| live.contains(f)).collect();
        let named: Vec<NameId> = members.iter().filter_map(|f| faces.name(*f)).collect();
        let nameless: Vec<Label> = members.iter().copied().filter(|f| faces.name(*f).is_none()).collect();
        let wholes: BTreeSet<NameId> =
            named.iter().filter_map(|n| book.face(*n)).map(|n| NameId::of_face(&whole(n))).collect();
        let (Some(only), 1, false) = (wholes.first().copied(), wholes.len(), nameless.is_empty()) else { continue };
        let Some(origin) = named.iter().copied().find(|n| *n == only) else { continue };
        out.extend(nameless.iter().map(|piece| Split { piece: *piece, origin }));
    }
    out
}

/// A name in the order of its recipe: the node, the role, the source, the piece - not the place the table holds it at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct InRecipe {
    /// The node.
    node: NodeKey,
    /// The role.
    role: FaceRole,
    /// The source.
    source: NameSource,
    /// The piece.
    piece: u16,
}

impl InRecipe {
    /// The order of `name`.
    fn of(name: FaceName) -> InRecipe {
        InRecipe { node: name.node, role: name.role, source: name.source, piece: name.piece }
    }
}

/// THE ORDER OF THE PIECES OF A SPLIT FACE, which tells the one keeping the name of the whole: the faces the node made
/// beside it, then the faces of the node the split face comes from. The faces of other nodes beside a piece do not
/// take part: they come and go with edits beside it (measured on the filter: an edit brought the walls of another
/// window beside the halves of a wall, and told by them the name of the whole went to the other half). The faces of its
/// own node stay (measured on the same filter: without them the ring of a cap beside its own wall came first one time
/// and not the next, the rings on the axis having one centre).
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct PieceKey {
    /// The faces of the node beside it.
    cut_by: Vec<InRecipe>,
    /// The faces of the split face's own node beside it.
    of_its_node: Vec<InRecipe>,
}

/// The face of the node that cut a piece off, and the side of it the piece lies on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct CutBy {
    /// The face.
    face: InRecipe,
    /// The side.
    side: Side,
}

/// Where a piece stands, rounded to [`PIECE_PLACE`]: what orders pieces the recipe cannot tell apart.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot {
    /// The point, rounded.
    at: Point3,
}

impl Spot {
    /// The order of two spots, coordinate by coordinate.
    fn order(self, other: Spot) -> Ordering {
        self.at.x.total_cmp(&other.at.x).then(self.at.y.total_cmp(&other.at.y)).then(self.at.z.total_cmp(&other.at.z))
    }
}

/// A face of the node beside a piece: in the order of its recipe, its name, and the face it is.
#[derive(Clone, Copy)]
struct Cutter {
    /// Its order.
    at: InRecipe,
    /// Its name.
    name: FaceName,
    /// The face.
    face: Label,
}

/// A piece and what tells it.
struct Keyed {
    /// Its place in the order of the recipe.
    key: PieceKey,
    /// What cut it off.
    by: Option<CutBy>,
    /// The name of what cut it off.
    cut: Option<CutOff>,
    /// Where it stands.
    spot: Option<Spot>,
    /// The piece.
    face: Label,
}

/// Every piece of `ask.splits` named; the piece keeping the name of the whole among them.
pub(super) fn name(
    cx: &Context,
    shape: &Shape,
    ask: PieceAsk<'_>,
    faces: &mut FaceNames,
    book: &mut Book<'_>,
) -> Result<(), Refused> {
    if ask.splits.is_empty() {
        return Ok(());
    }
    let mut groups: BTreeMap<NameId, Vec<Label>> = BTreeMap::new();
    for s in ask.splits {
        groups.entry(s.origin).or_default().push(s.piece);
    }
    // the piece holding the name of the whole takes part in the split too
    for (origin, members) in &mut groups {
        let holders: Vec<Label> =
            faces.live.iter().copied().filter(|f| faces.name(*f) == Some(*origin) && !members.contains(f)).collect();
        members.extend(holders);
    }
    let asked: Vec<Label> = groups.values().flatten().copied().collect();
    let sides = bridge::piece_sides(cx, shape, &asked)?;
    let neighbours = neighbours(ask.facts);
    let origin_of: HashMap<Label, NameId> = ask.splits.iter().map(|s| (s.piece, s.origin)).collect();
    let spots: HashMap<Label, Spot> = ask
        .facts
        .face_places
        .iter()
        .map(|p| {
            let at = Point3 {
                x: rounded(p.at.x, PIECE_PLACE),
                y: rounded(p.at.y, PIECE_PLACE),
                z: rounded(p.at.z, PIECE_PLACE),
            };
            (p.face, Spot { at })
        })
        .collect();
    for (origin, members) in groups {
        let Some(base) = book.face(origin) else { continue };
        let own: HashSet<Label> = members.iter().copied().collect();
        let name_of = |f: Label| faces.name(f).or_else(|| origin_of.get(&f).copied()).and_then(|n| book.face(n));
        let merged = |f: Label| -> Vec<FaceName> {
            ask.merged_into.get(&f).into_iter().flatten().filter_map(|n| book.face(*n)).collect()
        };
        let mut all: Vec<Keyed> = members
            .iter()
            .map(|f| {
                let key_ask =
                    KeyAsk { face: *f, node: ask.node, base, own: &own, neighbours: &neighbours, sides: &sides };
                keyed(key_ask, Names { of: &name_of, merged: &merged }, spots.get(f).copied())
            })
            .collect();
        all.sort_by(|a, b| {
            a.key
                .cmp(&b.key)
                .then(a.by.cmp(&b.by))
                .then(match (a.spot, b.spot) {
                    (Some(x), Some(y)) => x.order(y),
                    (x, y) => x.is_some().cmp(&y.is_some()),
                })
                .then(a.face.cmp(&b.face))
        });
        let mut in_group: HashMap<Option<CutBy>, u16> = HashMap::new();
        for (place, k) in all.iter().enumerate() {
            let name = if place == 0 {
                base
            } else {
                let counted = in_group.entry(k.by).or_insert(u16::from(k.by.is_none()));
                let split = *counted;
                *counted = counted.saturating_add(1);
                // the piece of a copy holds its copy number, of a seam its seam number: written over, five pieces of a
                // copied face came under one name; so their whole is the face itself, "piece k of origin"
                if base.piece != 0 || base.role == FaceRole::Seam {
                    FaceName {
                        node: base.node,
                        role: base.role,
                        source: NameSource::Name { name: origin },
                        piece: split,
                        cut: k.cut,
                    }
                } else {
                    FaceName { piece: split, cut: k.cut, ..base }
                }
            };
            let id = book.face_id(name);
            faces.give(k.face, id);
        }
    }
    Ok(())
}

/// What tells one piece.
#[derive(Clone, Copy)]
struct KeyAsk<'a> {
    /// The piece.
    face: Label,
    /// The node of the operation.
    node: NodeKey,
    /// The name of the whole.
    base: FaceName,
    /// The pieces of the same whole.
    own: &'a HashSet<Label>,
    /// The faces beside each face.
    neighbours: &'a HashMap<Label, Vec<Label>>,
    /// The sides of the pieces.
    sides: &'a [bridge::PieceSide],
}

/// How a face beside a piece is named: by its own name, and by the names of the faces of the operation it merged away.
#[derive(Clone, Copy)]
struct Names<'a> {
    of: &'a dyn Fn(Label) -> Option<FaceName>,
    merged: &'a dyn Fn(Label) -> Vec<FaceName>,
}

/// A piece with what tells it: the faces of the node and of its own node beside it, the first face of the node that
/// cut it off and the side it lies on. A face beside it that absorbed a face of the node counts as that face too.
/// Reported behaviour: the window through a tube widened, its floor merged into the floor of another window beside
/// it, and the half of a wall it had cut off lost the name it had.
fn keyed(ask: KeyAsk<'_>, names: Names<'_>, spot: Option<Spot>) -> Keyed {
    let mut key = PieceKey::default();
    let mut cutters: Vec<Cutter> = Vec::new();
    for n in ask.neighbours.get(&ask.face).into_iter().flatten().filter(|n| !ask.own.contains(n)) {
        for g in (names.of)(*n).into_iter().chain((names.merged)(*n)) {
            let at = InRecipe::of(g);
            if g.node == ask.node {
                key.cut_by.push(at);
                cutters.push(Cutter { at, name: g, face: *n });
            } else if g.node == ask.base.node {
                key.of_its_node.push(at);
            }
        }
    }
    let first = cutters.into_iter().min_by(|a, b| a.at.cmp(&b.at).then(a.face.cmp(&b.face)));
    let side = first.map_or(Side::On, |c| {
        ask.sides.iter().find(|s| s.piece == ask.face && s.beside == c.face).map_or(Side::On, |s| s.side)
    });
    for list in [&mut key.cut_by, &mut key.of_its_node] {
        list.sort_unstable();
        list.dedup();
    }
    let by = first.map(|c| CutBy { face: c.at, side });
    let cut = first.map(|c| CutOff {
        node: c.name.node,
        role: c.name.role,
        source: c.name.source,
        piece: c.name.piece,
        side,
    });
    Keyed { key, by, cut, spot, face: ask.face }
}

/// The faces beside each face, by the edges between them.
pub(super) fn neighbours(told: &NamingFacts) -> HashMap<Label, Vec<Label>> {
    let mut nb: HashMap<Label, Vec<Label>> = HashMap::new();
    for p in &told.edge_faces {
        nb.entry(p.first).or_default().push(p.second);
        nb.entry(p.second).or_default().push(p.first);
    }
    nb
}

/// A PIECE ALONE IN ITS BODY TAKES THE NAME OF ITS WHOLE: the face the piece was cut from is not in the body, nor any
/// other piece of it. A half of a body split by a plane is taken as a body of its own (`PiecesTaken::Whole`), and the
/// released program named each half alone - the piece of a wall in it under the name of the wall. Named in the split
/// body, the halves of a wall competed for its name, and an edit above handed it to the other half: with the node
/// between the base and the split suppressed, the walls of the upper half came out `cut[cut_section ...]`, and a mate
/// on an edge of the upper half stood nowhere. A seam keeps its number: its pieces are numbered by where they stand.
pub(super) fn wholes(faces: &mut FaceNames, book: &Book<'_>) {
    let worn: HashSet<NameId> = faces.live.iter().filter_map(|f| faces.name(*f)).collect();
    let mut by_whole: BTreeMap<NameId, Vec<Label>> = BTreeMap::new();
    for face in &faces.live {
        let Some(name) = faces.name(*face).and_then(|n| book.face(n)) else { continue };
        if (name.piece == 0 && name.cut.is_none()) || name.role == FaceRole::Seam {
            continue;
        }
        // only a whole the document or this naming knows: the piece of a copy is named after the copied face itself
        let whole = NameId::of_face(&FaceName { piece: 0, cut: None, ..name });
        if book.face(whole).is_some() {
            by_whole.entry(whole).or_default().push(*face);
        }
    }
    for (whole, pieces) in by_whole {
        if let [piece] = pieces.as_slice()
            && !worn.contains(&whole)
        {
            faces.give(*piece, whole);
        }
    }
}
