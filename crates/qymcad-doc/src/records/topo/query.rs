//! A reference to geometry is a query, not a number.
//!
//! A structural name records which node made a face, in what role, from which source. That is half the job. The other
//! half: a reference itself is not one name. "Round this edge" - and when an edit earlier in the timeline removed that
//! edge while a similar one appeared nearby, matching by a co-directed normal and the nearest centre attached to the
//! neighbour silently. Sometimes it guessed right; when it did not, the fillet moved to another edge and the cause
//! looked like the person's mistake.
//!
//! A reference describes an intent and is evaluated afresh on every rebuild: a pick ([`TopoQuery::Pick`],
//! [`TopoQuery::Picks`]), everything a node made ([`TopoQuery::OfNode`]), whatever grew from a source
//! ([`TopoQuery::FromSource`]), the descriptive ones from the live geometry ([`TopoQuery::Oriented`],
//! [`TopoQuery::Extreme`], [`TopoQuery::Largest`]), edges through faces ([`TopoQuery::Adjacent`],
//! [`TopoQuery::TangentChain`], [`TopoQuery::Between`]) and sets built from sets ([`TopoQuery::Union`],
//! [`TopoQuery::Minus`], [`TopoQuery::Filter`]).
//!
//! The three rules this exists for:
//!
//! 1. The result is a set, not an element. How many are expected is declared by the holder ([`Cardinality`]).
//! 2. Ambiguity is a refusal, not a guess. One face was expected and three were found: the node goes red with the
//!    count. Taking the first and staying quiet is what is removed.
//! 3. A loss is a refusal with an explanation: what was sought and where it was when picked ([`PlaceHint`]). The place
//!    serves the reader of the refusal and the last, marked step of resolution, never a silent matcher.
//!
//! A reference holds no body: the record that holds it names the body it reads ([`crate::BodyRef`]), and
//! every name of the query lies on that body.
//!
//! Resolution against the live geometry is the rebuild's: it lists the faces or edges of the body, asks the
//! [`NameTable`] for the translations by the structure of a name, and judges the count by [`TopoRef::admit`]. The
//! order a picked name is looked for, kept from the measured behaviour: the name itself; the record of a merge it gave
//! way in ([`NameTable::absorbed_target_among`]); the canonical pair of an edge ([`NameTable::canonical_edge`]); the
//! one element of the same recipe ([`NameTable::same_recipe`]); the place it was picked at, only the one element
//! standing exactly there, and that step is told to the person; the other piece ([`NameTable::other_piece`]).
//! Otherwise the name drops out and the holder says so.

use super::{NameId, TopoRole};

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::Lean;
use qymcad_math::{Angle, Point3, Unit3};
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

use crate::records::{EntityRec, Node, SketchPointRec};
use crate::{AnyId, Axis3, Id, IdMap};

/// How many elements the holder expects. The holder declares it: "one edge" and "every edge of this face" are
/// different intents and must not be confused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Cardinality {
    /// Exactly one. Two is a refusal ([`RefFault::Ambiguous`]), none is a loss ([`RefFault::Lost`]).
    One,
    /// At least one; the exact count does not matter.
    AtLeastOne,
    /// Any number, zero included, as in "every through hole".
    Any,
}

/// Where a picked element was when it was picked, in the local space of its body: the middle of an edge with its
/// direction, the centre of a face with its normal, a vertex with no direction.
///
/// The old matching by "nearest co-directed" lived on exactly these numbers and got them wrong silently. Here they let
/// a refusal read "the top face of the extrusion was sought and is gone; when picked it was here" rather than "the
/// reference is lost", and they are the last step of resolution: only the one element standing exactly where the pick
/// saw it, and that step is told to the person.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaceHint {
    /// The middle of an edge, the centre of a face, the vertex.
    pub at: Point3,
    /// The direction of an edge, the normal of a face; `None` for a vertex, which has neither.
    pub way: Option<Unit3>,
}

/// One picked element: its name and where it was when picked.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Picked {
    /// The name.
    pub name: NameId,
    /// Where it was; `None` when the pick had no live geometry to read (a reference made from a description).
    pub seen: Option<PlaceHint>,
}

/// Which roles [`TopoQuery::OfNode`] takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RoleFilter {
    /// Every element the node made.
    Every,
    /// Only the faces of this role: walls only, the end cap only.
    Only(TopoRole),
}

/// The source [`TopoQuery::FromSource`] follows: what a face was made from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TopoSource {
    /// A sketch curve (the wall of a profile edge).
    Entity(Id<EntityRec>),
    /// A sketch point (the bore of a hole placed at it).
    Point(Id<SketchPointRec>),
    /// A face or an edge of a body (the image of a face in a copy, the blend of an edge).
    Name(NameId),
}

/// Which end of an axis [`TopoQuery::Extreme`] takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ExtremeEnd {
    /// The least coordinate: the lowest, the leftmost.
    Least,
    /// The greatest coordinate: the topmost, the rightmost.
    Greatest,
}

/// How to find geometry, from the exact to the descriptive.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum TopoQuery {
    /// One picked element.
    Pick(Picked),
    /// Several picked elements in one flat list: what was picked with the mouse.
    ///
    /// Flat on purpose. A selection used to fold into a ladder of unions whose depth grew with the number of picks:
    /// 52 edges gave 51 levels of nesting, the reader hit its depth limit, and the document saved and would not open
    /// again. How many elements someone picked must not change the structure of the file.
    Picks(Vec<Picked>),
    /// Everything a node made, narrowed by role.
    OfNode {
        /// The node.
        node: Id<Node>,
        /// Which roles.
        roles: RoleFilter,
    },
    /// Whatever grew from a source.
    FromSource {
        /// The source.
        source: TopoSource,
    },
    /// The faces whose normal lies within `within` of `direction`.
    Oriented {
        /// The direction, in the body's local space.
        direction: Unit3,
        /// How far a normal may turn from it.
        within: Angle,
    },
    /// The elements at the end of an axis. A set, not one element: a box has several top faces when it is stepped,
    /// and claiming one of them is the silent guess again; [`Cardinality`] decides.
    Extreme {
        /// The axis, in the body's local space.
        axis: Axis3,
        /// Which end.
        end: ExtremeEnd,
    },
    /// The largest faces by area (a set for the same reason as [`TopoQuery::Extreme`]).
    Largest,
    /// Every face of the body. "Round every edge of the part" is [`TopoQuery::Adjacent`] of it: a boss added later
    /// brings its edges into the rounding, where a list of names would stay as it was.
    Whole,
    /// The edges of a set whose faces meet one way: the convex ones (an outer corner, a blend takes material off) or
    /// the concave ones (an inner corner, a blend lays material on); a smooth edge or one whose way is not told is in
    /// neither. "Round the outer edges of the part" keeps saying the same when the part changes.
    Leaning {
        /// The edges.
        edges: Box<TopoQuery>,
        /// Which way they go.
        lean: Lean,
    },
    /// The edges touching these faces on at least one side.
    ///
    /// "Round every edge of this face" is the most common selection there is, and a list of names cannot say it: trim
    /// the face and it has more edges, while the list stays as it was. An edge has no recipe of its own (it is named
    /// by its faces, [`crate::EdgeName`]), so every question about edges is put through faces.
    Adjacent {
        /// The faces.
        faces: Box<TopoQuery>,
    },
    /// A tangent chain: the edges that continue the seed smoothly, grown as a wave across shared vertices.
    ///
    /// Click one edge and the whole run round the part comes with it; a list cannot say it for the same reason as
    /// [`TopoQuery::Adjacent`]. Smoothness is judged at the shared vertex by the tangents there, not at the middle
    /// of the edges: the tangent of an arc at its middle points elsewhere than at its end, and two tangent arcs would
    /// look like a kink.
    TangentChain {
        /// The edges the chain grows from.
        seed: Box<TopoQuery>,
        /// How far two tangents may turn apart at a shared vertex and still continue each other.
        within: Angle,
    },
    /// The edges where two sets of faces meet: one side in the first set, the other in the second. "Round where the
    /// boss meets the plate": raise the boss and the junction changes in length and in edge count, while the
    /// description stays right.
    Between {
        /// The first set of faces.
        first: Box<TopoQuery>,
        /// The second set of faces.
        second: Box<TopoQuery>,
    },
    /// Every element of either set.
    Union {
        /// The first set.
        first: Box<TopoQuery>,
        /// The second set.
        second: Box<TopoQuery>,
    },
    /// The elements of a set that are not in another.
    Minus {
        /// The set.
        from: Box<TopoQuery>,
        /// What is taken away.
        take: Box<TopoQuery>,
    },
    /// The elements of a set that are also in another.
    Filter {
        /// The set.
        from: Box<TopoQuery>,
        /// What is kept.
        keep: Box<TopoQuery>,
    },
}

/// A query and its depth below the top, for the walk that measures the depth without recursion.
struct Level<'a> {
    query: &'a TopoQuery,
    depth: usize,
}

impl TopoQuery {
    /// The queries directly inside this one.
    fn parts(&self) -> Vec<&TopoQuery> {
        match self {
            TopoQuery::Adjacent { faces } => vec![&**faces],
            TopoQuery::Leaning { edges, .. } => vec![&**edges],
            TopoQuery::TangentChain { seed, .. } => vec![&**seed],
            TopoQuery::Between { first, second } | TopoQuery::Union { first, second } => vec![&**first, &**second],
            TopoQuery::Minus { from, take } => vec![&**from, &**take],
            TopoQuery::Filter { from, keep } => vec![&**from, &**keep],
            TopoQuery::Pick(_)
            | TopoQuery::Picks(_)
            | TopoQuery::OfNode { .. }
            | TopoQuery::FromSource { .. }
            | TopoQuery::Oriented { .. }
            | TopoQuery::Extreme { .. }
            | TopoQuery::Largest
            | TopoQuery::Whole => Vec::new(),
        }
    }

    /// The queries directly inside this one, to change.
    fn parts_mut(&mut self) -> Vec<&mut TopoQuery> {
        match self {
            TopoQuery::Adjacent { faces } => vec![&mut **faces],
            TopoQuery::Leaning { edges, .. } => vec![&mut **edges],
            TopoQuery::TangentChain { seed, .. } => vec![&mut **seed],
            TopoQuery::Between { first, second } | TopoQuery::Union { first, second } => {
                vec![&mut **first, &mut **second]
            }
            TopoQuery::Minus { from, take } => vec![&mut **from, &mut **take],
            TopoQuery::Filter { from, keep } => vec![&mut **from, &mut **keep],
            TopoQuery::Pick(_)
            | TopoQuery::Picks(_)
            | TopoQuery::OfNode { .. }
            | TopoQuery::FromSource { .. }
            | TopoQuery::Oriented { .. }
            | TopoQuery::Extreme { .. }
            | TopoQuery::Largest
            | TopoQuery::Whole => Vec::new(),
        }
    }

    /// Calls `visit` on this query and every query inside it. The walk keeps its own stack, so a deeply nested query
    /// read from a file cannot overflow the call stack.
    fn walk(&self, visit: &mut dyn FnMut(&TopoQuery)) {
        let mut stack = vec![self];
        while let Some(query) = stack.pop() {
            visit(query);
            stack.extend(query.parts().into_iter().rev());
        }
    }

    /// Calls `visit` on this query and every query inside it, to change them.
    fn walk_mut(&mut self, visit: &mut dyn FnMut(&mut TopoQuery)) {
        let mut stack = vec![self];
        while let Some(query) = stack.pop() {
            visit(query);
            stack.extend(query.parts_mut());
        }
    }

    /// The depth of nesting: 1 for a query with no query inside it. The file reader refuses a query deeper than its
    /// limit; the walks here do not recurse, so the limit guards the reader, not them.
    #[must_use]
    pub fn depth(&self) -> usize {
        let mut deepest = 0;
        let mut stack = vec![Level { query: self, depth: 1 }];
        while let Some(level) = stack.pop() {
            deepest = deepest.max(level.depth);
            stack.extend(level.query.parts().into_iter().map(|query| Level { query, depth: level.depth + 1 }));
        }
        deepest
    }

    /// Whether the query asks about edges by what it asks, not by the kind of name it holds: "adjacent to these
    /// faces" and "where these two sets meet" are put through faces but ask for edges. The view needs it to show the
    /// result with the right highlight.
    #[must_use]
    pub fn yields_edges(&self) -> bool {
        match self {
            TopoQuery::Adjacent { .. }
            | TopoQuery::Between { .. }
            | TopoQuery::TangentChain { .. }
            | TopoQuery::Leaning { .. } => true,
            TopoQuery::Pick(_)
            | TopoQuery::Picks(_)
            | TopoQuery::OfNode { .. }
            | TopoQuery::FromSource { .. }
            | TopoQuery::Oriented { .. }
            | TopoQuery::Extreme { .. }
            | TopoQuery::Largest
            | TopoQuery::Whole
            | TopoQuery::Union { .. }
            | TopoQuery::Minus { .. }
            | TopoQuery::Filter { .. } => false,
        }
    }

    /// Whether the query is a plain list of picks: a pick, picks, or a union of them.
    ///
    /// Decided by the kind of query, not by whether names appear inside it: [`TopoQuery::Adjacent`] of a picked face
    /// holds a name, but the name is a face while the query asks for edges. Taking the two for one fed the kernel a
    /// face where an edge was expected, and the program crashed on "shell, then round one of its faces".
    #[must_use]
    pub fn is_pick_list(&self) -> bool {
        let mut picks_only = true;
        self.walk(&mut |query| match query {
            TopoQuery::Pick(_) | TopoQuery::Picks(_) | TopoQuery::Union { .. } => {}
            TopoQuery::OfNode { .. }
            | TopoQuery::FromSource { .. }
            | TopoQuery::Oriented { .. }
            | TopoQuery::Extreme { .. }
            | TopoQuery::Largest
            | TopoQuery::Whole
            | TopoQuery::Leaning { .. }
            | TopoQuery::Adjacent { .. }
            | TopoQuery::TangentChain { .. }
            | TopoQuery::Between { .. }
            | TopoQuery::Minus { .. }
            | TopoQuery::Filter { .. } => picks_only = false,
        });
        picks_only
    }

    /// The picked names of the query, in the order they stand. For a descriptive query these are the names it is put
    /// through (faces, for [`TopoQuery::Adjacent`]), not what it will return: telling a pick from a description is
    /// [`TopoQuery::is_pick_list`]'s job, not this list's. A description such as "every top face" has none, and the
    /// empty list is honest: there is nothing to highlight from it until the body is rebuilt.
    #[must_use]
    pub fn picked(&self) -> Vec<Picked> {
        let mut out = Vec::new();
        self.walk(&mut |query| match query {
            TopoQuery::Pick(one) => out.push(*one),
            TopoQuery::Picks(many) => out.extend(many.iter().copied()),
            TopoQuery::OfNode { .. }
            | TopoQuery::FromSource { .. }
            | TopoQuery::Oriented { .. }
            | TopoQuery::Extreme { .. }
            | TopoQuery::Largest
            | TopoQuery::Whole
            | TopoQuery::Leaning { .. }
            | TopoQuery::Adjacent { .. }
            | TopoQuery::TangentChain { .. }
            | TopoQuery::Between { .. }
            | TopoQuery::Union { .. }
            | TopoQuery::Minus { .. }
            | TopoQuery::Filter { .. } => {}
        });
        out
    }

    /// Every record id the query holds: the nodes of [`TopoQuery::OfNode`], the sketch items of
    /// [`TopoQuery::FromSource`]. Names are not records; [`TopoQuery::rename_topology`] moves them.
    pub fn each_id(&self, out: &mut dyn FnMut(AnyId)) {
        self.walk(&mut |query| match query {
            TopoQuery::OfNode { node, .. } => out(AnyId::Node(*node)),
            TopoQuery::FromSource { source: TopoSource::Entity(entity) } => out(AnyId::Entity(*entity)),
            TopoQuery::FromSource { source: TopoSource::Point(point) } => out(AnyId::SketchPoint(*point)),
            TopoQuery::FromSource { source: TopoSource::Name(_) }
            | TopoQuery::Pick(_)
            | TopoQuery::Picks(_)
            | TopoQuery::Oriented { .. }
            | TopoQuery::Extreme { .. }
            | TopoQuery::Largest
            | TopoQuery::Whole
            | TopoQuery::Leaning { .. }
            | TopoQuery::Adjacent { .. }
            | TopoQuery::TangentChain { .. }
            | TopoQuery::Between { .. }
            | TopoQuery::Union { .. }
            | TopoQuery::Minus { .. }
            | TopoQuery::Filter { .. } => {}
        });
    }

    /// The same query with every record id it holds taken through `map` (clone, graft, paste).
    pub fn remap(&mut self, map: &IdMap) {
        self.walk_mut(&mut |query| match query {
            TopoQuery::OfNode { node, .. } => *node = map.get(*node),
            TopoQuery::FromSource { source: TopoSource::Entity(entity) } => *entity = map.get(*entity),
            TopoQuery::FromSource { source: TopoSource::Point(point) } => *point = map.get(*point),
            TopoQuery::FromSource { source: TopoSource::Name(_) }
            | TopoQuery::Pick(_)
            | TopoQuery::Picks(_)
            | TopoQuery::Oriented { .. }
            | TopoQuery::Extreme { .. }
            | TopoQuery::Largest
            | TopoQuery::Whole
            | TopoQuery::Leaning { .. }
            | TopoQuery::Adjacent { .. }
            | TopoQuery::TangentChain { .. }
            | TopoQuery::Between { .. }
            | TopoQuery::Union { .. }
            | TopoQuery::Minus { .. }
            | TopoQuery::Filter { .. } => {}
        });
    }

    /// The same query with every name it holds taken through `map`: a copy of a part gets new node ids and so new
    /// names, and the references of the copied nodes move onto them. A query may hold no name ([`TopoQuery::Oriented`])
    /// or many (a union of picks), so carrying names is a walk, not an assignment.
    pub fn rename_topology(&mut self, map: &TopoMap) {
        self.walk_mut(&mut |query| match query {
            TopoQuery::Pick(one) => one.name = map.get(one.name),
            TopoQuery::Picks(many) => many.iter_mut().for_each(|one| one.name = map.get(one.name)),
            TopoQuery::FromSource { source: TopoSource::Name(name) } => *name = map.get(*name),
            TopoQuery::FromSource { source: TopoSource::Entity(_) | TopoSource::Point(_) }
            | TopoQuery::OfNode { .. }
            | TopoQuery::Oriented { .. }
            | TopoQuery::Extreme { .. }
            | TopoQuery::Largest
            | TopoQuery::Whole
            | TopoQuery::Leaning { .. }
            | TopoQuery::Adjacent { .. }
            | TopoQuery::TangentChain { .. }
            | TopoQuery::Between { .. }
            | TopoQuery::Union { .. }
            | TopoQuery::Minus { .. }
            | TopoQuery::Filter { .. } => {}
        });
    }
}

/// A reference in full: what to look for and how many are expected. The body it reads is named by the record that
/// holds it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TopoRef {
    /// What to look for.
    pub query: TopoQuery,
    /// How many are expected.
    pub expect: Cardinality,
}

impl TopoRef {
    /// A pick of one element, with exactly one expected.
    #[must_use]
    pub fn one(pick: Picked) -> TopoRef {
        TopoRef { query: TopoQuery::Pick(pick), expect: Cardinality::One }
    }

    /// A set of picks: what someone makes by clicking faces. It behaves as a list and does not grow with the model;
    /// for a set to grow it has to be described ("every top face of this node"), and both are one type. However many
    /// picks there are, the query stays flat. No pick expects any number; one or more expect at least one.
    #[must_use]
    pub fn picks(picks: Vec<Picked>) -> TopoRef {
        if let [one] = picks.as_slice() {
            return TopoRef { query: TopoQuery::Pick(*one), expect: Cardinality::AtLeastOne };
        }
        let expect = if picks.is_empty() { Cardinality::Any } else { Cardinality::AtLeastOne };
        TopoRef { query: TopoQuery::Picks(picks), expect }
    }

    /// A described set: however many are found is how many are taken.
    #[must_use]
    pub fn many(query: TopoQuery) -> TopoRef {
        TopoRef { query, expect: Cardinality::Any }
    }

    /// Judges what resolution found against what the reference expects. `what` names the reference for the person
    /// (the edge of a fillet, the face of a sketch).
    ///
    /// # Errors
    ///
    /// [`RefFault::Lost`] when nothing was found and [`Cardinality::One`] or [`Cardinality::AtLeastOne`] was expected;
    /// [`RefFault::Ambiguous`] when more than one was found and exactly one was expected.
    pub fn admit(&self, found: Vec<NameId>, what: Phrase) -> Result<Vec<NameId>, RefFault> {
        match self.expect {
            Cardinality::One => match found.len() {
                1 => Ok(found),
                0 => Err(RefFault::Lost { what, was: self.seen().map(Box::new) }),
                count => Err(RefFault::Ambiguous { what, found: count }),
            },
            Cardinality::AtLeastOne => {
                if found.is_empty() {
                    Err(RefFault::Lost { what, was: self.seen().map(Box::new) })
                } else {
                    Ok(found)
                }
            }
            Cardinality::Any => Ok(found),
        }
    }

    /// Where the element was when picked, for a reference to one picked element.
    fn seen(&self) -> Option<PlaceHint> {
        match &self.query {
            TopoQuery::Pick(one) => one.seen,
            TopoQuery::Picks(_)
            | TopoQuery::OfNode { .. }
            | TopoQuery::FromSource { .. }
            | TopoQuery::Oriented { .. }
            | TopoQuery::Extreme { .. }
            | TopoQuery::Largest
            | TopoQuery::Whole
            | TopoQuery::Leaning { .. }
            | TopoQuery::Adjacent { .. }
            | TopoQuery::TangentChain { .. }
            | TopoQuery::Between { .. }
            | TopoQuery::Union { .. }
            | TopoQuery::Minus { .. }
            | TopoQuery::Filter { .. } => None,
        }
    }
}

/// Why a reference did not resolve. A refusal always names the reason; the silent guess is gone.
#[derive(Clone, Debug, PartialEq)]
pub enum RefFault {
    /// Nothing was found where something was expected.
    Lost {
        /// What the reference is (the edge of a fillet).
        what: Phrase,
        /// Where the element was when picked, when one element was picked. Boxed: a refusal travels in a `Result`,
        /// and the place would make every such result as large as itself.
        was: Option<Box<PlaceHint>>,
    },
    /// More was found than expected.
    Ambiguous {
        /// What the reference is.
        what: Phrase,
        /// How many were found.
        found: usize,
    },
}

/// A coordinate of a refusal, a length.
fn coordinate(mm: f64) -> Arg {
    Arg::length(mm)
}

impl Said for RefFault {
    fn phrase(&self) -> Phrase {
        match self {
            RefFault::Lost { what, was: None } => {
                Phrase::new(key!("ref-not-found")).with("what", Arg::Phrase(Box::new(what.clone())))
            }
            RefFault::Lost { what, was: Some(hint) } => Phrase::new(key!("ref-lost-was-at"))
                .with("what", Arg::Phrase(Box::new(what.clone())))
                .with("x", coordinate(hint.at.x))
                .with("y", coordinate(hint.at.y))
                .with("z", coordinate(hint.at.z)),
            RefFault::Ambiguous { what, found } => Phrase::new(key!("ref-many-found"))
                .with("what", Arg::Phrase(Box::new(what.clone())))
                .with("count", Arg::count(*found)),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            RefFault::Lost { .. } | RefFault::Ambiguous { .. } => Tone::Refusal,
        }
    }
}

/// One name carried onto another by [`TopoMap::insert`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NameMove {
    /// The old name.
    pub from: NameId,
    /// The new name.
    pub to: NameId,
}

/// A map from old names to new names, for a clone of a part: its nodes get new ids, so its faces get new names, and
/// the references of the copied records move onto them ([`TopoQuery::rename_topology`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TopoMap {
    names: BTreeMap<NameId, NameId>,
}

impl TopoMap {
    /// Records that `step.from` becomes `step.to`.
    pub fn insert(&mut self, step: NameMove) {
        self.names.insert(step.from, step.to);
    }

    /// The new name of `from`, or `from` itself when it was not carried (a name of a body outside the copied set
    /// stays pointing at the original).
    #[must_use]
    pub fn get(&self, from: NameId) -> NameId {
        self.names.get(&from).copied().unwrap_or(from)
    }
}
