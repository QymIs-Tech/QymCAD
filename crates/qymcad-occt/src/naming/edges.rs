//! THE EDGES, after the pair of faces they run between. An edge between two named faces is named whatever the rest of
//! the body is (measured: one nameless face cancelling the whole body left 190 edges positional). The one edge of its
//! pair is named by the pair alone; edges of one pair are told apart by the faces at their ends - the upper and the
//! lower edge of a slot - never by their place in an order of the pair (numbered within the pair, an edit that took one
//! of them away renumbered the others: a chamfer on "the wall with the end cap, 2" took the edge beside its own).
//! Edges of one pair with the same ends are numbered by where they stand; a number a neighbour wears through the
//! history passes to the next (measured: a newcomer given it made two edges one address on 8 of 24 edges of a shelled
//! pocket).
//!
//! AN EDGE NAMED BESIDE A FACE GONE FROM THE BODY is named again by the pair it runs between, the old name recorded as
//! yielded to the new one: a strip taken out between a rounding and a wall makes its two long sides one edge, and the
//! name it kept says "beside the strip" (measured on a sample: the rounding above the strip lost two of its four
//! edges). A name of another pair whose faces are all in the body stays: a reference reads it through its pair, and
//! renaming those too left 28 edges of a rounding of a sample unfound after an edit.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use qymcad_kernel_port::{Absorbed, EdgeName, EndFaces, FacePair, NameId};
use qymcad_math::Point3;

use super::order::{Orders, smallest};
use super::{Book, FaceNames, Grain, rounded};
use crate::bridge::{EdgeOnFace, Label, NamingFacts, OnFace};

/// Where an edge stands is measured to a tenth of a micrometre: what orders twins of one pair with the same ends.
const EDGE_PLACE: Grain = Grain { per_unit: 1e4 };

/// The first number of each kind of edge with one face on both sides: the seam where the face closes along U from 0,
/// along V from 1000, an edge inside the face from 2000, an edge with one named face only from 3000. A kind holds at
/// most 999 numbers.
const ALONG_U: u16 = 0;
/// See [`ALONG_U`].
const ALONG_V: u16 = 1000;
/// See [`ALONG_U`].
const INSIDE: u16 = 2000;
/// See [`ALONG_U`].
const ONE_FACE: u16 = 3000;
/// See [`ALONG_U`].
const PER_KIND: u16 = 999;

/// An edge given a name by this rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct GivenEdge {
    /// The edge, by the label it wears.
    pub(super) edge: Label,
    /// Its name.
    pub(super) name: NameId,
}

/// What the naming of the edges gave: the names, and the names that yielded to the name of their pair.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct EdgeNames {
    /// The edges named.
    pub(super) given: Vec<GivenEdge>,
    /// The names of other pairs that yielded.
    pub(super) yielded: Vec<Absorbed>,
}

/// The two faces of an edge in a fixed order, as an order key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct PairKey {
    /// The face of the smaller name.
    low: NameId,
    /// The face of the larger name.
    high: NameId,
}

/// The faces at the ends of an edge, as an order key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct EndsKey {
    /// The smaller.
    first: Option<NameId>,
    /// The larger.
    second: Option<NameId>,
}

/// Where an edge stands, rounded.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot {
    /// The point.
    at: Point3,
}

impl Spot {
    /// The order of two spots.
    fn order(self, other: Spot) -> Ordering {
        self.at.x.total_cmp(&other.at.x).then(self.at.y.total_cmp(&other.at.y)).then(self.at.z.total_cmp(&other.at.z))
    }
}

/// Where an edge stands, if the facts placed it.
#[derive(Clone, Copy, Debug)]
struct Seen {
    spot: Option<Spot>,
}

impl Seen {
    /// Where the edge `label` stands among the placed `spots`.
    fn of(spots: &HashMap<Label, Spot>, label: &Label) -> Seen {
        Seen { spot: spots.get(label).copied() }
    }

    /// The order of two edges by where they stand, a placed edge first.
    fn order(self, other: Seen) -> Ordering {
        match (self.spot, other.spot) {
            (Some(x), Some(y)) => x.order(y),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        }
    }
}

/// Every edge of the facts named after its pair of faces.
pub(super) fn name(told: &NamingFacts, faces: &FaceNames, book: &mut Book<'_>) -> EdgeNames {
    let spots: HashMap<Label, Spot> = told
        .edge_middles
        .iter()
        .map(|m| {
            let at = Point3 {
                x: rounded(m.at.x, EDGE_PLACE),
                y: rounded(m.at.y, EDGE_PLACE),
                z: rounded(m.at.z, EDGE_PLACE),
            };
            (m.edge, Spot { at })
        })
        .collect();
    // the names worn on the whole body, not only by the edges with a pair: a seam and a degenerate edge have none, and
    // their names stayed free to be handed out twice
    let mut worn: HashSet<NameId> = told
        .edge_faces
        .iter()
        .map(|p| p.edge)
        .chain(told.edge_middles.iter().map(|m| m.edge))
        .filter_map(Label::name)
        .collect();
    let mut out = EdgeNames::default();
    let taken = on_their_face(told, faces, book, &mut out);
    worn.extend(taken.iter().copied());
    let body_faces: HashSet<NameId> =
        told.edge_faces.iter().flat_map(|p| [p.first, p.second]).filter_map(|f| faces.name(f)).collect();
    let mut of_pair: HashMap<PairKey, usize> = HashMap::new();
    let mut by_pair: BTreeMap<PairKey, Vec<Label>> = BTreeMap::new();
    for p in &told.edge_faces {
        let (Some(a), Some(b)) = (faces.name(p.first), faces.name(p.second)) else { continue };
        let pair = PairKey { low: a.min(b), high: a.max(b) };
        *of_pair.entry(pair).or_default() += 1;
        // an edge with one face on both sides is numbered above
        if a == b {
            continue;
        }
        // named through the history, the name telling no face gone from the body and not taken by a seam
        let current = p.edge.name();
        let yields = current.is_some_and(|n| taken.contains(&n));
        let keeps = current.is_some_and(|n| {
            book.edge(n).is_none_or(|e| body_faces.contains(&e.faces.low()) && body_faces.contains(&e.faces.high()))
        });
        if !yields && keeps {
            continue;
        }
        by_pair.entry(pair).or_default().push(p.edge);
    }
    let around = ends_of(told, faces, book);
    for (pair, edges) in by_pair {
        // the one edge of its pair is named by the pair alone: the faces at its ends change with any edit beside it
        // (measured: told by its ends, 901 edges of the examples that did not move were renamed over the matrix)
        let twins = of_pair.get(&pair).copied().unwrap_or(0) > 1;
        let mut by_ends: BTreeMap<EndsKey, Vec<Label>> = BTreeMap::new();
        for e in edges {
            let ends = if twins { around.get(&e).copied().unwrap_or_default() } else { EndFaces::default() };
            by_ends.entry(EndsKey { first: ends.first(), second: ends.second() }).or_default().push(e);
        }
        for (ends, mut twins) in by_ends {
            twins.sort_by(|a, b| Seen::of(&spots, a).order(Seen::of(&spots, b)).then(a.cmp(b)));
            let ends = EndFaces::of([ends.first, ends.second]);
            let mut next: u16 = 0;
            for e in twins {
                let name = loop {
                    let name = EdgeName { faces: FacePair::of([pair.low, pair.high]), ends, index: next };
                    next = next.saturating_add(1);
                    if !worn.contains(&NameId::of_edge(&name)) || next == u16::MAX {
                        break name;
                    }
                };
                let id = book.edge_id(name);
                worn.insert(id);
                give(&mut out, GivenEdge { edge: e, name: id }, book);
            }
        }
    }
    one_face(told, faces, &spots, book, &mut out);
    out
}

/// `given` recorded; the name the edge wore, when it named another pair, recorded as yielded to it.
fn give(out: &mut EdgeNames, given: GivenEdge, book: &Book<'_>) {
    if let Some(old) = given.edge.name() {
        if old == given.name {
            return;
        }
        if book.edge(old).is_some() {
            out.yielded.push(Absorbed { loser: old, winner: given.name });
        }
    }
    out.given.push(given);
}

/// THE TWO SMALLEST NAMED FACES AT THE ENDS OF EACH EDGE, apart from its own two: what tells twin edges apart.
/// Smallest by the order of names ([`super::order`]), the two the released program took: by the hash, an edge with
/// three or more faces at its ends was told by two others and named otherwise than a document it saved holds it.
fn ends_of(told: &NamingFacts, faces: &FaceNames, book: &Book<'_>) -> HashMap<Label, EndFaces> {
    let own: HashMap<Label, PairKey> = told
        .edge_faces
        .iter()
        .filter_map(|p| {
            let (a, b) = (faces.name(p.first)?, faces.name(p.second)?);
            Some((p.edge, PairKey { low: a.min(b), high: a.max(b) }))
        })
        .collect();
    let mut around: BTreeMap<Label, BTreeSet<NameId>> = BTreeMap::new();
    for r in &told.end_faces {
        let Some(face) = faces.name(r.face) else { continue };
        if own.get(&r.edge).is_some_and(|p| p.low == face || p.high == face) {
            continue;
        }
        around.entry(r.edge).or_default().insert(face);
    }
    around
        .into_iter()
        .map(|(edge, faces)| {
            let mut two = smallest(faces, &|id| book.face_ranked(id), 2).into_iter();
            (edge, EndFaces::of([two.next(), two.next()]))
        })
        .collect()
}

/// THE EDGES WITH ONE FACE ON BOTH SIDES, numbered by where they come from and where they stand - never by the order
/// the kernel gives them in, never as the first number free (measured on the vacuum cleaner: numbered as the first
/// number free, the seam of a revolved wall went from 1 to 0 when an edge of another pair wearing "the wall with
/// itself, 0" took the name of its own pair after an edit). Returns the names the seams took.
fn on_their_face(told: &NamingFacts, faces: &FaceNames, book: &mut Book<'_>, out: &mut EdgeNames) -> HashSet<NameId> {
    let on: HashMap<Label, EdgeOnFace> = told.edges_on_face.iter().map(|e| (e.edge, *e)).collect();
    let mut by_face: BTreeMap<NameId, Vec<EdgeOnFace>> = BTreeMap::new();
    for p in &told.edge_faces {
        let (Some(a), Some(b)) = (faces.name(p.first), faces.name(p.second)) else { continue };
        if a != b {
            continue;
        }
        let standing =
            on.get(&p.edge).copied().unwrap_or(EdgeOnFace { edge: p.edge, kind: OnFace::Inside, along: 0, across: 0 });
        by_face.entry(a).or_default().push(standing);
    }
    let mut taken = HashSet::new();
    for (face, mut edges) in by_face {
        edges.sort_by_key(|x| (x.kind, x.along, x.across, x.edge));
        let mut in_kind: HashMap<OnFace, u16> = HashMap::new();
        for e in edges {
            let rank = in_kind.entry(e.kind).or_insert(0);
            let base = match e.kind {
                OnFace::SeamAlongU => ALONG_U,
                OnFace::SeamAlongV => ALONG_V,
                OnFace::Inside => INSIDE,
            };
            let name = EdgeName {
                faces: FacePair::of([face, face]),
                ends: EndFaces::default(),
                index: base.saturating_add((*rank).min(PER_KIND)),
            };
            *rank = rank.saturating_add(1);
            let id = book.edge_id(name);
            taken.insert(id);
            give(out, GivenEdge { edge: e.edge, name: id }, book);
        }
    }
    taken
}

/// The edges no pair names - a free edge of a sheet with nothing beside it, an edge whose second face the facts do
/// not tell: named with their one named face on both sides, numbered from [`ONE_FACE`] by where they stand, so every
/// edge of a landed body is named.
fn one_face(
    told: &NamingFacts,
    faces: &FaceNames,
    spots: &HashMap<Label, Spot>,
    book: &mut Book<'_>,
    out: &mut EdgeNames,
) {
    let named: HashSet<Label> = out.given.iter().map(|g| g.edge).collect();
    let mut by_face: BTreeMap<NameId, BTreeSet<Label>> = BTreeMap::new();
    for p in &told.edge_faces {
        if p.edge.name().is_some() || named.contains(&p.edge) {
            continue;
        }
        let Some(face) = faces.name(p.first).or_else(|| faces.name(p.second)) else { continue };
        by_face.entry(face).or_default().insert(p.edge);
    }
    for (face, edges) in by_face {
        let mut edges: Vec<Label> = edges.into_iter().collect();
        edges.sort_by(|a, b| Seen::of(spots, a).order(Seen::of(spots, b)).then(a.cmp(b)));
        let mut rank: u16 = 0;
        for edge in edges {
            let name = EdgeName {
                faces: FacePair::of([face, face]),
                ends: EndFaces::default(),
                index: ONE_FACE.saturating_add(rank.min(PER_KIND)),
            };
            rank = rank.saturating_add(1);
            let id = book.edge_id(name);
            give(out, GivenEdge { edge, name: id }, book);
        }
    }
}

#[cfg(test)]
mod tests;
