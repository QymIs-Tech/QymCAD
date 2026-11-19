//! Typed ids. Every record kind has its own id type (`Id<SketchRec>`, `Id<JointRec>`), so an id of one kind cannot be
//! passed where another is asked. Ids are allocated by [`IdAlloc`], which the history owns: they grow monotonically
//! across undo and redo, so an id is never handed out twice in one document's life. There is no zero id and no
//! `Default`: "no reference" is `Option<Id<T>>`.

use core::cmp::Ordering;
use core::fmt;
use core::hash::{Hash, Hasher};
use core::marker::PhantomData;
use std::any::TypeId;
use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::records::{
    AxisRec, CompPatternRec, ComponentRec, ConnectorRec, ConstraintRec, ContourRec, EntityRec, ExternalRefRec,
    FigureRec, FreeContourRec, JointRec, MateRec, Node, NoteRec, OffsetRec, ParamRec, PatternRec, PlaneRec, PointRec,
    ProjectionRec, RelationRec, SketchPointRec, SketchRec, SourceRec, TextRec,
};

/// The id of a record of kind `T`. Copy, ordered, stored in files as a plain number.
pub struct Id<T> {
    raw: u64,
    kind: PhantomData<fn() -> T>,
}

impl<T> Id<T> {
    /// The number stored in files and shown in diagnostics.
    #[must_use]
    pub fn raw(self) -> u64 {
        self.raw
    }

    /// An id read back from a file. Only the file reader and [`IdMap`] build ids from numbers; everything else gets
    /// them from [`IdAlloc`].
    #[must_use]
    pub(crate) fn from_raw(raw: u64) -> Id<T> {
        Id { raw, kind: PhantomData }
    }
}

impl<T> Clone for Id<T> {
    fn clone(&self) -> Id<T> {
        *self
    }
}
impl<T> Copy for Id<T> {}
impl<T> PartialEq for Id<T> {
    fn eq(&self, other: &Id<T>) -> bool {
        self.raw == other.raw
    }
}
impl<T> Eq for Id<T> {}
impl<T> PartialOrd for Id<T> {
    fn partial_cmp(&self, other: &Id<T>) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl<T> Ord for Id<T> {
    fn cmp(&self, other: &Id<T>) -> Ordering {
        self.raw.cmp(&other.raw)
    }
}
impl<T> Hash for Id<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.raw.hash(state);
    }
}
impl<T> fmt::Debug for Id<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{}", self.raw)
    }
}
impl<T> Serialize for Id<T> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u64(self.raw)
    }
}
impl<'de, T> Deserialize<'de> for Id<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Id<T>, D::Error> {
        u64::deserialize(d).map(Id::from_raw)
    }
}

/// The source of ids of one document. Monotonic: undo does not give ids back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdAlloc {
    next: u64,
}

impl IdAlloc {
    /// The allocator of a document read from a file: past both the stored `next_id` and every id in the document, so
    /// a hand-edited file cannot make the allocator hand out an id already in use.
    #[must_use]
    pub fn past(stored_next: u64, greatest_in_document: Option<u64>) -> IdAlloc {
        let past_greatest = greatest_in_document.map_or(1, |g| g.saturating_add(1));
        IdAlloc { next: stored_next.max(past_greatest).max(1) }
    }

    /// A fresh id of kind `T`.
    pub fn fresh<T>(&mut self) -> Id<T> {
        let id = Id::from_raw(self.next);
        self.next = self.next.saturating_add(1);
        id
    }

    /// The number written to the file as `next_id`.
    #[must_use]
    pub fn stored_next(&self) -> u64 {
        self.next
    }
}

/// The id of any record, for the places that hold references of mixed kinds: the dependency graph, a refusal's
/// place, a fault's place, the delete cascade.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AnyId {
    /// A parameter.
    Param(Id<ParamRec>),
    /// A sketch.
    Sketch(Id<SketchRec>),
    /// A point of a sketch.
    SketchPoint(Id<SketchPointRec>),
    /// An entity (curve) of a sketch.
    Entity(Id<EntityRec>),
    /// A constraint or dimension of a sketch.
    Constraint(Id<ConstraintRec>),
    /// A figure (rectangle, polygon, slot) of a sketch.
    Figure(Id<FigureRec>),
    /// A pattern of a sketch.
    Pattern(Id<PatternRec>),
    /// A text of a sketch.
    Text(Id<TextRec>),
    /// A note of a sketch.
    Note(Id<NoteRec>),
    /// A projection into a sketch.
    Projection(Id<ProjectionRec>),
    /// An offset group of a sketch.
    Offset(Id<OffsetRec>),
    /// A closed contour of a sketch.
    Contour(Id<ContourRec>),
    /// A node of the timeline.
    Node(Id<Node>),
    /// A datum plane.
    Plane(Id<PlaneRec>),
    /// A datum point.
    Point(Id<PointRec>),
    /// A datum axis.
    Axis(Id<AxisRec>),
    /// A part or an assembly.
    Component(Id<ComponentRec>),
    /// A mate connector.
    Connector(Id<ConnectorRec>),
    /// A joint.
    Joint(Id<JointRec>),
    /// A mate (group, width, tangent).
    Mate(Id<MateRec>),
    /// A relation between joints (gear, rack, screw).
    Relation(Id<RelationRec>),
    /// A pattern of components.
    CompPattern(Id<CompPatternRec>),
    /// A reference into another component's geometry.
    ExternalRef(Id<ExternalRefRec>),
    /// An embedded source file.
    Source(Id<SourceRec>),
    /// A free contour, standing outside every sketch.
    FreeContour(Id<FreeContourRec>),
}

/// One id carried onto another by [`IdMap::insert`].
pub struct IdMove<T> {
    /// The old id.
    pub from: Id<T>,
    /// The new id.
    pub to: Id<T>,
}

impl<T> Clone for IdMove<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for IdMove<T> {}

/// A map from old ids to new ids, for clone, graft and paste. Built by allocating a fresh id for every record copied;
/// applied by [`crate::Record::remap`]. A move is kept by the kind of the record as well as its number: a document of
/// schema 2 lets a point of a sketch hold the number of a node, and a move kept by the number alone moves both.
#[derive(Clone, Debug, Default)]
pub struct IdMap {
    moves: BTreeMap<MoveKey, u64>,
}

/// The record a move is kept for: its kind and its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct MoveKey {
    kind: TypeId,
    raw: u64,
}

impl IdMap {
    /// Records that `step.from` becomes `step.to`.
    pub fn insert<T: 'static>(&mut self, step: IdMove<T>) {
        self.moves.insert(MoveKey { kind: TypeId::of::<T>(), raw: step.from.raw }, step.to.raw);
    }

    /// The new id of `from`, or `from` itself when it was not copied (a reference to a record outside the copied
    /// set stays pointing at the original).
    #[must_use]
    pub fn get<T: 'static>(&self, from: Id<T>) -> Id<T> {
        self.moves.get(&MoveKey { kind: TypeId::of::<T>(), raw: from.raw }).map_or(from, |raw| Id::from_raw(*raw))
    }
}

/// The first node among `made`, the records a step made: the node an operation or a datum it laid holds.
#[must_use]
pub fn first_node(made: &[AnyId]) -> Option<Id<Node>> {
    made.iter().find_map(|id| if let AnyId::Node(node) = id { Some(*node) } else { None })
}
