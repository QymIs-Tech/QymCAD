//! The references between records, written once per record type.
//!
//! Every record lists the ids and topological names it holds through one walk over its fields ([`Record::refs`]),
//! and the same walk rewrites them for a copy ([`Record::remap`], [`Record::rename_topology`]). The walk of each type
//! destructures the record and every enum inside it without `..`, so a field added to a record without a line in its
//! walk does not compile; and since reading and rewriting go through the one walk, the list of references and the
//! remap of a copy cannot disagree. Reported behaviour: the old dependency list omitted the axis datum of a revolve,
//! the body a thickening welds into and the sketch of a hole, and the copy of a part left a datum point's body and a
//! projection's body pointing at the original.
//!
//! The dependency graph ([`DependencyIndex`]), the copy of a subtree ([`clone_subtree`], [`graft()`],
//! [`subproject_of`]) and the document check ([`crate::Document::audit`]) are built on that one list.
//!
//! A reference is either part of the record's structure ([`RefRole::Structure`]: a curve without its points, a joint
//! without its connectors means nothing) or an input of building ([`RefRole::Input`]: the sketch a prism pushes, the
//! datum a sketch lies on). A structural reference that does not resolve is a fault of the document; an input that
//! is gone leaves the reader standing, red with the named cause, until it is given a new input.

use std::collections::BTreeSet;

use crate::records::{
    AxisRec, BodyRef, CompPatternRec, ComponentRec, ConnectorRec, ConstraintRec, ContourRec, EntityRec, ExternalRefRec,
    FeatureKind, FigureRec, FreeContourRec, JointRec, MateRec, NameId, NameTable, Node, NoteRec, OffsetRec, ParamRec,
    PatternRec, PlaceHint, PlaneRec, PointRec, ProjectionRec, RelationRec, SketchPointRec, SketchRec, SourceRec,
    TextRec, TopoMap,
};
use crate::{AnyId, Id, IdMap, Store, Stored};

mod assembly;
mod datum;
mod feature;
mod graft;
mod leaves;
mod listing;
mod node_reads;
mod sketch;
mod topo;

pub use graft::*;
pub use leaves::{CurvesLeaving, NoNumber};

pub use feature::{SketchReads, held_refs, sketches_read};
pub use feature::{foreign_sketches, held_by, node_holding};
pub(crate) use listing::{Asked, Between, Held, each_item, each_record_of, on_held, written_items};
pub use listing::{DependencyIndex, RecordEntry, each_record, nodes_of_name};
pub use node_reads::{BuildTurn, NodeReads, Read, RecordNodes, node_of};
pub use topo::seen_at;

/// A record of the document: something stored under its own [`Id`] that may refer to other records.
///
/// Implemented for every record kind of [`AnyId`]. A record that holds other records (a sketch holds its points,
/// curves, constraints, ...) lists in [`Record::refs`] only the references of its own fields: the records inside it
/// are records of their own, each with its own list. [`Record::remap`] and [`Record::rename_topology`] take the whole
/// record, the records inside it included, since a copy copies them.
pub trait Record: Stored + Sized {
    /// The id of this kind as an id of any kind.
    fn any(id: Id<Self>) -> AnyId;

    /// Adds every id and topological name the record holds to `out`, in the order of its fields. The record's own id
    /// is not a reference and is not listed.
    fn refs(&self, out: &mut RefSet);

    /// Takes every id the record holds, its own included, through `map`. An id the map does not hold stays.
    fn remap(&mut self, map: &IdMap);

    /// Takes every topological name the record holds through `map`. A name the map does not hold stays.
    fn rename_topology(&mut self, map: &TopoMap);
}

/// What a reference is to the record that holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RefRole {
    /// Part of the record's structure: the record means nothing without it (the points of a curve, the connectors
    /// of a joint, the part a node belongs to). A structural reference that does not resolve is a fault of the
    /// document.
    Structure,
    /// An input of building (the sketch a prism pushes, the body a fillet rounds, the datum a sketch lies on). When
    /// it is gone the record stays and its rebuild is red with the named cause.
    Input,
}

/// One reference: the record referred to and what it is to the holder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RefTo {
    /// The record referred to.
    pub id: AnyId,
    /// What it is to the holder.
    pub role: RefRole,
}

/// The references of one record, in the order of its fields: ids, the bodies among them, and topological names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RefSet {
    refs: Vec<RefTo>,
    bodies: Vec<BodyRef>,
    names: Vec<NameId>,
}

impl RefSet {
    /// An empty list.
    #[must_use]
    pub fn new() -> RefSet {
        RefSet::default()
    }

    /// The references by id, in the order of the record's fields. A body counts as its node.
    #[must_use]
    pub fn refs(&self) -> &[RefTo] {
        &self.refs
    }

    /// The ids referred to, in the order of the record's fields.
    pub fn ids(&self) -> impl Iterator<Item = AnyId> + '_ {
        self.refs.iter().map(|r| r.id)
    }

    /// The bodies read, each also listed by its node in [`RefSet::refs`].
    #[must_use]
    pub fn bodies(&self) -> &[BodyRef] {
        &self.bodies
    }

    /// The topological names held: picked faces, edges and vertices, the sources of described sets, the faces of a
    /// projected edge.
    #[must_use]
    pub fn names(&self) -> &[NameId] {
        &self.names
    }

    /// Whether `id` is referred to.
    #[must_use]
    pub fn holds(&self, id: AnyId) -> bool {
        self.refs.iter().any(|r| r.id == id)
    }
}

/// How the walk of a record meets one of its ids.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Seen {
    /// The record's own id (and the ids of the records inside it).
    Own,
    /// A reference.
    Ref(RefRole),
}

/// What walks over the fields of a record: a list of references, a remap, a rename, a check.
pub(crate) trait Walker {
    /// Meets an id; returns its replacement, or `None` to keep it.
    fn id(&mut self, id: AnyId, seen: Seen) -> Option<u64>;

    /// Meets a body read, after its node was met as an id; returns its replacement, or `None` to keep it.
    fn body(&mut self, _body: BodyRef) -> Option<BodyRef> {
        None
    }

    /// Meets a topological name; returns its replacement, or `None` to keep it.
    fn name(&mut self, _name: NameId) -> Option<NameId> {
        None
    }

    /// Meets the place a picked element was seen at, under its name as the walk leaves it.
    fn seen(&mut self, _name: NameId, _seen: PlaceHint) {}

    /// Meets a stored topological query, by its depth of nesting.
    fn query(&mut self, _depth: usize) {}
}

/// The walk over the fields of a record. Written once per record type, destructuring without `..`.
pub(crate) trait Walk {
    /// Walks the record's own fields.
    fn walk(&mut self, w: &mut dyn Walker);

    /// Walks the records held inside this one (the stores of a sketch). Most records hold none.
    fn walk_inner(&mut self, _w: &mut dyn Walker) {}
}

impl Walker for RefSet {
    fn id(&mut self, id: AnyId, seen: Seen) -> Option<u64> {
        if let Seen::Ref(role) = seen {
            self.refs.push(RefTo { id, role });
        }
        None
    }

    fn body(&mut self, body: BodyRef) -> Option<BodyRef> {
        self.bodies.push(body);
        None
    }

    fn name(&mut self, name: NameId) -> Option<NameId> {
        self.names.push(name);
        None
    }
}

/// The walker of [`Record::remap`].
struct Remap<'a> {
    map: &'a IdMap,
}

impl Walker for Remap<'_> {
    fn id(&mut self, id: AnyId, _seen: Seen) -> Option<u64> {
        let raw = raw_of(id);
        // read by the kind of the number: a document of schema 2 let records of two kinds hold one number
        let to = moved_to(self.map, id);
        (to != raw).then_some(to)
    }
}

/// The walker of [`Record::rename_topology`].
struct Rename<'a> {
    map: &'a TopoMap,
}

impl Walker for Rename<'_> {
    fn id(&mut self, _id: AnyId, _seen: Seen) -> Option<u64> {
        None
    }

    fn name(&mut self, name: NameId) -> Option<NameId> {
        let to = self.map.get(name);
        (to != name).then_some(to)
    }
}

/// Meets one id of a record in the walk, writing back its replacement.
pub(crate) fn walk_id<T: Record>(w: &mut dyn Walker, id: &mut Id<T>, seen: Seen) {
    if let Some(raw) = w.id(T::any(*id), seen) {
        *id = Id::from_raw(raw);
    }
}

/// Meets the record's own id.
pub(crate) fn walk_own<T: Record>(w: &mut dyn Walker, id: &mut Id<T>) {
    walk_id(w, id, Seen::Own);
}

/// Meets a structural reference.
pub(crate) fn walk_part<T: Record>(w: &mut dyn Walker, id: &mut Id<T>) {
    walk_id(w, id, Seen::Ref(RefRole::Structure));
}

/// Meets an input reference.
pub(crate) fn walk_input<T: Record>(w: &mut dyn Walker, id: &mut Id<T>) {
    walk_id(w, id, Seen::Ref(RefRole::Input));
}

/// Meets a body read: its node as an input, then the body itself.
pub(crate) fn walk_body(w: &mut dyn Walker, body: &mut BodyRef) {
    let BodyRef { node, slot: _ } = body;
    walk_input(w, node);
    if let Some(to) = w.body(*body) {
        *body = to;
    }
}

/// A body read by a record, to be read from another body instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyChange {
    /// The body read now.
    pub from: BodyRef,
    /// The body read after.
    pub to: BodyRef,
}

/// The walker of [`repoint`].
struct Repoint {
    change: BodyChange,
}

impl Walker for Repoint {
    fn id(&mut self, _id: AnyId, _seen: Seen) -> Option<u64> {
        None
    }

    fn body(&mut self, body: BodyRef) -> Option<BodyRef> {
        (body == self.change.from).then_some(self.change.to)
    }
}

/// Makes `node` read `change.to` wherever its own fields read `change.from`. Only the body is moved: a topological
/// name or a query by node the node holds stays, since a face made by the node above keeps its name in the body below.
/// A tool reopened on a node reads it so where a piece it reads stands in another body now.
pub fn repoint(node: &mut Node, change: BodyChange) {
    node.walk(&mut Repoint { change });
}

/// Makes the operation `kind` read `change.to` wherever it reads `change.from`: what [`repoint`] does to a node, for an
/// operation whose node is not made yet.
pub fn repoint_kind(kind: &mut FeatureKind, change: BodyChange) {
    feature::walk_kind(&mut Repoint { change }, kind);
}

/// Makes every record of the draft of `edit` read `change.to` wherever it reads `change.from` ([`Edit::hand_body_on`]).
pub(crate) fn repoint_every(edit: &mut crate::Edit<'_>, change: BodyChange) {
    listing::walk_every_record(edit, &mut Repoint { change });
}

/// The bodies a node reads through its own fields, in the order of its fields.
pub(crate) fn bodies_read(node: &Node) -> Vec<BodyRef> {
    let mut refs = RefSet::new();
    node.refs(&mut refs);
    refs.bodies().to_vec()
}

/// Walks every record of a store, rebuilding the store so a record whose id changed is stored under its new id.
pub(crate) fn walk_store<T: Record + Walk>(store: &mut Store<T>, w: &mut dyn Walker) {
    let mut records: Vec<T> = store.iter().cloned().collect();
    let mut fresh = Store::default();
    for record in &mut records {
        record.walk(w);
        record.walk_inner(w);
    }
    let map = fresh.map_mut();
    for record in records {
        map.insert(record.id(), record);
    }
    *store = fresh;
}

/// Implements [`Record`] for a record type through its [`Walk`].
macro_rules! record {
    ($ty:ty, $variant:ident) => {
        impl Record for $ty {
            fn any(id: Id<$ty>) -> AnyId {
                AnyId::$variant(id)
            }

            fn refs(&self, out: &mut RefSet) {
                // The walk takes the record mutably, for the remap; reading walks a copy. The stores inside a
                // sketch are shared, so the copy costs the record's own fields only.
                let mut copy = self.clone();
                copy.walk(out);
            }

            fn remap(&mut self, map: &IdMap) {
                let mut w = Remap { map };
                self.walk(&mut w);
                self.walk_inner(&mut w);
            }

            fn rename_topology(&mut self, map: &TopoMap) {
                let mut w = Rename { map };
                self.walk(&mut w);
                self.walk_inner(&mut w);
            }
        }
    };
}

record!(ParamRec, Param);
record!(SketchRec, Sketch);
record!(SketchPointRec, SketchPoint);
record!(EntityRec, Entity);
record!(ConstraintRec, Constraint);
record!(FigureRec, Figure);
record!(PatternRec, Pattern);
record!(TextRec, Text);
record!(NoteRec, Note);
record!(ProjectionRec, Projection);
record!(OffsetRec, Offset);
record!(ContourRec, Contour);
record!(Node, Node);
record!(PlaneRec, Plane);
record!(PointRec, Point);
record!(AxisRec, Axis);
record!(ComponentRec, Component);
record!(ConnectorRec, Connector);
record!(JointRec, Joint);
record!(MateRec, Mate);
record!(RelationRec, Relation);
record!(CompPatternRec, CompPattern);
record!(ExternalRefRec, ExternalRef);
record!(SourceRec, Source);
record!(FreeContourRec, FreeContour);

/// A store made of records, each under its own id: how a sketch is put together with its points and curves before it
/// is written into a document. A later record with the id of an earlier one takes its place.
impl<T: Stored> FromIterator<T> for Store<T> {
    fn from_iter<I: IntoIterator<Item = T>>(records: I) -> Store<T> {
        let mut store = Store::default();
        let map = store.map_mut();
        for record in records {
            map.insert(record.id(), record);
        }
        store
    }
}

/// The number `id` is moved to by `map`, read by its kind; its own when it does not move.
fn moved_to(map: &IdMap, id: AnyId) -> u64 {
    match id {
        AnyId::Param(i) => map.get(i).raw(),
        AnyId::Sketch(i) => map.get(i).raw(),
        AnyId::SketchPoint(i) => map.get(i).raw(),
        AnyId::Entity(i) => map.get(i).raw(),
        AnyId::Constraint(i) => map.get(i).raw(),
        AnyId::Figure(i) => map.get(i).raw(),
        AnyId::Pattern(i) => map.get(i).raw(),
        AnyId::Text(i) => map.get(i).raw(),
        AnyId::Note(i) => map.get(i).raw(),
        AnyId::Projection(i) => map.get(i).raw(),
        AnyId::Offset(i) => map.get(i).raw(),
        AnyId::Contour(i) => map.get(i).raw(),
        AnyId::Node(i) => map.get(i).raw(),
        AnyId::Plane(i) => map.get(i).raw(),
        AnyId::Point(i) => map.get(i).raw(),
        AnyId::Axis(i) => map.get(i).raw(),
        AnyId::Component(i) => map.get(i).raw(),
        AnyId::Connector(i) => map.get(i).raw(),
        AnyId::Joint(i) => map.get(i).raw(),
        AnyId::Mate(i) => map.get(i).raw(),
        AnyId::Relation(i) => map.get(i).raw(),
        AnyId::CompPattern(i) => map.get(i).raw(),
        AnyId::ExternalRef(i) => map.get(i).raw(),
        AnyId::Source(i) => map.get(i).raw(),
        AnyId::FreeContour(i) => map.get(i).raw(),
    }
}

/// The number of an id of any kind.
#[must_use]
pub fn raw_of(id: AnyId) -> u64 {
    match id {
        AnyId::Param(i) => i.raw(),
        AnyId::Sketch(i) => i.raw(),
        AnyId::SketchPoint(i) => i.raw(),
        AnyId::Entity(i) => i.raw(),
        AnyId::Constraint(i) => i.raw(),
        AnyId::Figure(i) => i.raw(),
        AnyId::Pattern(i) => i.raw(),
        AnyId::Text(i) => i.raw(),
        AnyId::Note(i) => i.raw(),
        AnyId::Projection(i) => i.raw(),
        AnyId::Offset(i) => i.raw(),
        AnyId::Contour(i) => i.raw(),
        AnyId::Node(i) => i.raw(),
        AnyId::Plane(i) => i.raw(),
        AnyId::Point(i) => i.raw(),
        AnyId::Axis(i) => i.raw(),
        AnyId::Component(i) => i.raw(),
        AnyId::Connector(i) => i.raw(),
        AnyId::Joint(i) => i.raw(),
        AnyId::Mate(i) => i.raw(),
        AnyId::Relation(i) => i.raw(),
        AnyId::CompPattern(i) => i.raw(),
        AnyId::ExternalRef(i) => i.raw(),
        AnyId::Source(i) => i.raw(),
        AnyId::FreeContour(i) => i.raw(),
    }
}

/// Whether an id names an item that lives inside a sketch.
#[must_use]
pub fn is_sketch_item(id: AnyId) -> bool {
    match id {
        AnyId::SketchPoint(_)
        | AnyId::Entity(_)
        | AnyId::Constraint(_)
        | AnyId::Figure(_)
        | AnyId::Pattern(_)
        | AnyId::Text(_)
        | AnyId::Note(_)
        | AnyId::Projection(_)
        | AnyId::Offset(_)
        | AnyId::Contour(_) => true,
        AnyId::Param(_)
        | AnyId::Sketch(_)
        | AnyId::Node(_)
        | AnyId::Plane(_)
        | AnyId::Point(_)
        | AnyId::Axis(_)
        | AnyId::Component(_)
        | AnyId::Connector(_)
        | AnyId::Joint(_)
        | AnyId::Mate(_)
        | AnyId::Relation(_)
        | AnyId::CompPattern(_)
        | AnyId::ExternalRef(_)
        | AnyId::Source(_)
        | AnyId::FreeContour(_) => false,
    }
}

/// Whether a record that holds a topological name made by a node counts as a dependent of that node.
///
/// A name is the content hash of its recipe, so which node made it is known only to the table of names, and that
/// table is derived: the rebuild owns it. A caller holding the rebuild's table passes it; an edit, which holds the
/// authored document alone, reads the references by id, and a record that reads a node only through a name it made
/// is red at the rebuild with the named cause instead of being listed here.
#[derive(Clone, Copy, Debug)]
pub enum NameLinks<'a> {
    /// Only references by id count.
    IdsOnly,
    /// References by id, and a record holding a name counts as a dependent of every node the table says made it.
    Table(&'a NameTable),
}
