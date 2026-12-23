//! Every record of a document in one walk ([`each_record`]), and the graph of who refers to whom built from it
//! ([`DependencyIndex`]), and its writing twin ([`walk_every_record`]). The one job owned here is "visit every record
//! once", so the audit, the dependency graph, the delete cascade and the greatest id cannot each forget a store.

use super::{
    AnyId, AxisRec, BTreeSet, CompPatternRec, ComponentRec, ConnectorRec, ConstraintRec, ContourRec, EntityRec,
    ExternalRefRec, FigureRec, FreeContourRec, Id, JointRec, MateRec, NameId, NameLinks, Node, NoteRec, OffsetRec,
    ParamRec, PatternRec, PlaneRec, PointRec, ProjectionRec, Record, RefSet, RelationRec, SketchPointRec, SketchRec,
    SourceRec, Store, TextRec, Walk, Walker,
};

use crate::{DocView, Edit, StoreEdit};

use std::collections::BTreeMap;

use super::topo::node_of_key;
use crate::records::NameTable;

/// One record of every kind, borrowed.
#[derive(Clone, Copy)]
pub(crate) enum Held<'a> {
    /// A parameter.
    Param(&'a ParamRec),
    /// A sketch.
    Sketch(&'a SketchRec),
    /// A point of a sketch.
    SketchPoint(&'a SketchPointRec),
    /// A curve of a sketch.
    Entity(&'a EntityRec),
    /// A constraint of a sketch.
    Constraint(&'a ConstraintRec),
    /// A figure of a sketch.
    Figure(&'a FigureRec),
    /// A pattern of a sketch.
    Pattern(&'a PatternRec),
    /// A text of a sketch.
    Text(&'a TextRec),
    /// A note of a sketch.
    Note(&'a NoteRec),
    /// A projection of a sketch.
    Projection(&'a ProjectionRec),
    /// An offset of a sketch.
    Offset(&'a OffsetRec),
    /// A contour of a sketch.
    Contour(&'a ContourRec),
    /// A node.
    Node(&'a Node),
    /// A datum plane.
    Plane(&'a PlaneRec),
    /// A datum point.
    Point(&'a PointRec),
    /// A datum axis.
    Axis(&'a AxisRec),
    /// A component.
    Component(&'a ComponentRec),
    /// A connector.
    Connector(&'a ConnectorRec),
    /// A joint.
    Joint(&'a JointRec),
    /// A mate.
    Mate(&'a MateRec),
    /// A relation.
    Relation(&'a RelationRec),
    /// A pattern of components.
    CompPattern(&'a CompPatternRec),
    /// An external reference.
    ExternalRef(&'a ExternalRefRec),
    /// An embedded source file.
    Source(&'a SourceRec),
    /// A free contour.
    FreeContour(&'a FreeContourRec),
}

/// Runs `$body` with `$r` bound to the record inside a [`Held`], whatever its kind.
macro_rules! on_held {
    ($held:expr, $r:ident => $body:expr) => {
        match $held {
            Held::Param($r) => $body,
            Held::Sketch($r) => $body,
            Held::SketchPoint($r) => $body,
            Held::Entity($r) => $body,
            Held::Constraint($r) => $body,
            Held::Figure($r) => $body,
            Held::Pattern($r) => $body,
            Held::Text($r) => $body,
            Held::Note($r) => $body,
            Held::Projection($r) => $body,
            Held::Offset($r) => $body,
            Held::Contour($r) => $body,
            Held::Node($r) => $body,
            Held::Plane($r) => $body,
            Held::Point($r) => $body,
            Held::Axis($r) => $body,
            Held::Component($r) => $body,
            Held::Connector($r) => $body,
            Held::Joint($r) => $body,
            Held::Mate($r) => $body,
            Held::Relation($r) => $body,
            Held::CompPattern($r) => $body,
            Held::ExternalRef($r) => $body,
            Held::Source($r) => $body,
            Held::FreeContour($r) => $body,
        }
    };
}

pub(crate) use on_held;

/// One record met by [`each_record`]: the record, the id it is stored under, and the sketch it lives in.
#[derive(Clone, Copy)]
pub struct RecordEntry<'a> {
    /// The record.
    pub(crate) held: Held<'a>,
    /// The id the store keeps it under (the record's own id, unless the document is damaged).
    pub(crate) stored: AnyId,
    /// The sketch it lives in, for the items of a sketch.
    pub(crate) sketch: Option<Id<SketchRec>>,
}

impl RecordEntry<'_> {
    /// The record's own id.
    #[must_use]
    pub fn id(&self) -> AnyId {
        on_held!(self.held, r => any_of(r))
    }

    /// The sketch the record lives in, for the items of a sketch.
    #[must_use]
    pub fn sketch(&self) -> Option<Id<SketchRec>> {
        self.sketch
    }

    /// The references of the record ([`Record::refs`]).
    #[must_use]
    pub fn refs(&self) -> RefSet {
        let mut out = RefSet::new();
        on_held!(self.held, r => r.refs(&mut out));
        out
    }

    /// Walks a copy of the record's own fields with `w`, for a check that only reads.
    pub(crate) fn read(&self, w: &mut dyn Walker) {
        on_held!(self.held, r => r.clone().walk(w));
    }
}

/// The id of a record as an id of any kind.
fn any_of<T: Record>(record: &T) -> AnyId {
    T::any(record.id())
}

/// Which records a walk visits.
#[derive(Clone, Copy)]
pub(crate) enum Asked<'n> {
    /// Every record.
    Every,
    /// Every record outside the sketches, and of the items of sketches those stored under these numbers.
    Items(&'n BTreeSet<u64>),
}

/// Two states of one thing.
pub(crate) struct Between<'a, R> {
    /// The earlier.
    pub(crate) was: &'a R,
    /// The later.
    pub(crate) now: &'a R,
}

// by hand: a derive would ask it of what is read
impl<R> Clone for Between<'_, R> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<R> Copy for Between<'_, R> {}

/// Hands the records of `store` that `asked` names to `f`, in the order of their ids.
fn each_in<'a, T: Record>(
    store: &'a Store<T>,
    sketch: Option<Id<SketchRec>>,
    hold: fn(&'a T) -> Held<'a>,
    asked: Asked<'_>,
    f: &mut dyn FnMut(RecordEntry<'a>),
) {
    let entry = |stored: Id<T>, record: &'a T| RecordEntry { held: hold(record), stored: T::any(stored), sketch };
    match asked {
        Asked::Every => {
            for (stored, record) in store.ids().zip(store.iter()) {
                f(entry(stored, record));
            }
        }
        // looked up by number, or passed over, whichever reads less
        Asked::Items(numbers) if numbers.len() < store.len() => {
            for stored in numbers.iter().map(|raw| Id::from_raw(*raw)) {
                if let Some(record) = store.get(stored) {
                    f(entry(stored, record));
                }
            }
        }
        Asked::Items(numbers) => {
            for (stored, record) in store.ids().zip(store.iter()).filter(|(id, _)| numbers.contains(&id.raw())) {
                f(entry(stored, record));
            }
        }
    }
}

/// Hands the items of `sketch` that `asked` names to `f`, store by store.
pub(crate) fn each_item<'v>(sketch: &'v SketchRec, asked: Asked<'_>, f: &mut dyn FnMut(RecordEntry<'v>)) {
    let home = Some(sketch.id);
    let SketchRec {
        id: _,
        name: _,
        plane: _,
        frame: _,
        source: _,
        points,
        entities,
        constraints,
        figures,
        patterns,
        texts,
        notes,
        projections,
        offsets,
        contours,
        remembered: _,
    } = sketch;
    each_in(points, home, Held::SketchPoint, asked, f);
    each_in(entities, home, Held::Entity, asked, f);
    each_in(constraints, home, Held::Constraint, asked, f);
    each_in(figures, home, Held::Figure, asked, f);
    each_in(patterns, home, Held::Pattern, asked, f);
    each_in(texts, home, Held::Text, asked, f);
    each_in(notes, home, Held::Note, asked, f);
    each_in(projections, home, Held::Projection, asked, f);
    each_in(offsets, home, Held::Offset, asked, f);
    each_in(contours, home, Held::Contour, asked, f);
}

/// Hands every record of the document to `f`: every store, and every store inside every sketch. The one walk over
/// every record of the program; a store added to the document is added here and every reader follows.
pub fn each_record<'v>(view: DocView<'v>, f: &mut dyn FnMut(RecordEntry<'v>)) {
    each_record_of(view, Asked::Every, f);
}

/// The records of the document that `asked` names handed to `f`, in the order of [`each_record`].
pub(crate) fn each_record_of<'v>(view: DocView<'v>, asked: Asked<'_>, f: &mut dyn FnMut(RecordEntry<'v>)) {
    let all = Asked::Every;
    each_in(view.params(), None, Held::Param, all, f);
    each_in(view.sketches(), None, Held::Sketch, all, f);
    for sketch in view.sketches().iter() {
        each_item(sketch, asked, f);
    }
    each_in(view.timeline().nodes(), None, Held::Node, all, f);
    each_in(view.planes(), None, Held::Plane, all, f);
    each_in(view.points(), None, Held::Point, all, f);
    each_in(view.axes(), None, Held::Axis, all, f);
    each_in(view.components().store(), None, Held::Component, all, f);
    each_in(view.connectors(), None, Held::Connector, all, f);
    each_in(view.joints(), None, Held::Joint, all, f);
    each_in(view.mates(), None, Held::Mate, all, f);
    each_in(view.relations(), None, Held::Relation, all, f);
    each_in(view.comp_patterns(), None, Held::CompPattern, all, f);
    each_in(view.external_refs(), None, Held::ExternalRef, all, f);
    each_in(view.sources(), None, Held::Source, all, f);
    each_in(view.free_contours(), None, Held::FreeContour, all, f);
}

/// The numbers of the records of one store written between two states of it, those taken out included; every number of
/// both where the log does not say.
fn written_in<T: Record>(between: Between<'_, Store<T>>, out: &mut BTreeSet<u64>) {
    let Between { was, now } = between;
    let ids = now.written_between(was).known().unwrap_or_else(|| was.ids().chain(now.ids()).collect());
    for id in ids {
        out.insert(id.raw());
        // a damaged record stands under an id not its own: both are asked about
        out.extend(now.get(id).map(|record| record.id().raw()));
    }
}

/// The numbers of the items written between two states of a sketch.
pub(crate) fn written_items(between: Between<'_, SketchRec>, out: &mut BTreeSet<u64>) {
    let Between { was, now } = between;
    let SketchRec {
        id: _,
        name: _,
        plane: _,
        frame: _,
        source: _,
        points,
        entities,
        constraints,
        figures,
        patterns,
        texts,
        notes,
        projections,
        offsets,
        contours,
        remembered: _,
    } = now;
    written_in(Between { was: &was.points, now: points }, out);
    written_in(Between { was: &was.entities, now: entities }, out);
    written_in(Between { was: &was.constraints, now: constraints }, out);
    written_in(Between { was: &was.figures, now: figures }, out);
    written_in(Between { was: &was.patterns, now: patterns }, out);
    written_in(Between { was: &was.texts, now: texts }, out);
    written_in(Between { was: &was.notes, now: notes }, out);
    written_in(Between { was: &was.projections, now: projections }, out);
    written_in(Between { was: &was.offsets, now: offsets }, out);
    written_in(Between { was: &was.contours, now: contours }, out);
}

/// The records of `store` a walk of `w` changes, as changed.
fn changed<T: Record + Walk + PartialEq>(store: &Store<T>, w: &mut dyn Walker) -> Vec<T> {
    store
        .iter()
        .filter_map(|record| {
            let mut copy = record.clone();
            copy.walk(w);
            copy.walk_inner(w);
            (copy != *record).then_some(copy)
        })
        .collect()
}

/// Writes `records` back over the records of their ids in `store`.
fn put_back<T: Record>(mut store: StoreEdit<'_, T>, records: Vec<T>) {
    for record in records {
        if let Some(slot) = store.get_mut(record.id()) {
            *slot = record;
        }
    }
}

/// EVERY RECORD OF THE DRAFT OF `edit` TAKEN THROUGH THE WALKER `w`, the stores inside a sketch with their sketch: the
/// writing twin of [`each_record`], listing the stores the same way, so a store added to the document is added to
/// both. Only a record the walk changes is written, so a store holding none is left untouched.
pub(crate) fn walk_every_record(edit: &mut Edit<'_>, w: &mut dyn Walker) {
    let found = changed(edit.view().as_view().params(), w);
    put_back(edit.params(), found);
    let found = changed(edit.view().as_view().sketches(), w);
    put_back(edit.sketches(), found);
    let found = changed(edit.view().as_view().timeline().nodes(), w);
    let mut timeline = edit.timeline();
    for node in found {
        timeline.put(node);
    }
    let found = changed(edit.view().as_view().planes(), w);
    put_back(edit.planes(), found);
    let found = changed(edit.view().as_view().points(), w);
    put_back(edit.points(), found);
    let found = changed(edit.view().as_view().axes(), w);
    put_back(edit.axes(), found);
    let found = changed(edit.view().as_view().components().store(), w);
    let mut components = edit.components();
    for component in found {
        components.put(component);
    }
    let found = changed(edit.view().as_view().connectors(), w);
    put_back(edit.connectors(), found);
    let found = changed(edit.view().as_view().joints(), w);
    put_back(edit.joints(), found);
    let found = changed(edit.view().as_view().mates(), w);
    put_back(edit.mates(), found);
    let found = changed(edit.view().as_view().relations(), w);
    put_back(edit.relations(), found);
    let found = changed(edit.view().as_view().comp_patterns(), w);
    put_back(edit.comp_patterns(), found);
    let found = changed(edit.view().as_view().external_refs(), w);
    put_back(edit.external_refs(), found);
    let found = changed(edit.view().as_view().sources(), w);
    put_back(edit.sources(), found);
    let found = changed(edit.view().as_view().free_contours(), w);
    put_back(edit.free_contours(), found);
}

/// The nodes that made the element a name names: the node of a face; the nodes of the two faces of an edge; the nodes
/// of the faces of the edges of a vertex. A name the table does not hold names no node.
#[must_use]
pub fn nodes_of_name(table: &NameTable, name: NameId) -> Vec<Id<Node>> {
    let mut faces = Vec::new();
    if table.face_name(name).is_some() {
        faces.push(name);
    } else if let Some(edge) = table.edge_name(name) {
        faces.push(edge.faces.low());
        faces.push(edge.faces.high());
    } else if let Some(vertex) = table.vertex_name(name) {
        for edge in vertex.edges().iter().filter_map(|e| table.edge_name(*e)) {
            faces.push(edge.faces.low());
            faces.push(edge.faces.high());
        }
    }
    let mut nodes: Vec<Id<Node>> =
        faces.iter().filter_map(|f| table.face_name(*f)).map(|face| node_of_key(face.node)).collect();
    nodes.sort_unstable();
    nodes.dedup();
    nodes
}

/// Who refers to whom in one document, built once from every record's [`Record::refs`]: the dependents of a record
/// are then a lookup, so a cascade over many records, a delete policy or the order check of the timeline walks the
/// document once instead of once per record asked about.
///
/// Derived data: built from a view for one question or one batch of questions, never stored with the document.
#[derive(Clone, Debug, Default)]
pub struct DependencyIndex {
    /// Referred-to id -> the records referring to it.
    users: BTreeMap<AnyId, BTreeSet<AnyId>>,
    /// Node -> the records holding a name the node made.
    named: BTreeMap<Id<Node>, BTreeSet<AnyId>>,
    /// Sketch -> the items inside it.
    inside: BTreeMap<Id<SketchRec>, BTreeSet<AnyId>>,
    /// Record -> its own references.
    refs: BTreeMap<AnyId, RefSet>,
}

impl DependencyIndex {
    /// The index of the document `view` shows; a record holding a topological name counts as a dependent of the node
    /// that made it when `links` gives the table that says which node that is.
    #[must_use]
    pub fn of(view: DocView<'_>, links: NameLinks<'_>) -> DependencyIndex {
        DependencyIndex::over(view, links, Asked::Every)
    }

    /// The index of the records outside the sketches, by id: who reads a contour. No item of a sketch reads one but a
    /// contour nested in it.
    #[must_use]
    pub fn outside_sketches(view: DocView<'_>) -> DependencyIndex {
        DependencyIndex::over(view, NameLinks::IdsOnly, Asked::Items(&BTreeSet::new()))
    }

    /// The index of the records `asked` names.
    fn over(view: DocView<'_>, links: NameLinks<'_>, asked: Asked<'_>) -> DependencyIndex {
        let mut index = DependencyIndex::default();
        each_record_of(view, asked, &mut |entry| {
            let holder = entry.id();
            if let Some(sketch) = entry.sketch() {
                index.inside.entry(sketch).or_default().insert(holder);
            }
            let refs = entry.refs();
            for target in refs.ids() {
                index.users.entry(target).or_default().insert(holder);
            }
            if let NameLinks::Table(table) = links {
                for name in refs.names() {
                    for node in nodes_of_name(table, *name) {
                        index.named.entry(node).or_default().insert(holder);
                    }
                }
            }
            index.refs.insert(holder, refs);
        });
        index
    }

    /// The references of the record `id`, or `None` when the document holds no such record.
    #[must_use]
    pub fn refs_of(&self, id: AnyId) -> Option<&RefSet> {
        self.refs.get(&id)
    }

    /// The records that refer to `of` directly: by id, or (for a node, when the index was built with the table of
    /// names) through a topological name the node made. For a sketch, the records that refer to anything inside it
    /// count too; the records inside it are its parts, not its dependents. Ordered, without repeats, without `of`.
    #[must_use]
    pub fn dependents_of(&self, of: AnyId) -> BTreeSet<AnyId> {
        let empty = BTreeSet::new();
        let parts = match of {
            AnyId::Sketch(sketch) => self.inside.get(&sketch).unwrap_or(&empty),
            AnyId::Param(_)
            | AnyId::SketchPoint(_)
            | AnyId::Entity(_)
            | AnyId::Constraint(_)
            | AnyId::Figure(_)
            | AnyId::Pattern(_)
            | AnyId::Text(_)
            | AnyId::Note(_)
            | AnyId::Projection(_)
            | AnyId::Offset(_)
            | AnyId::Contour(_)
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
            | AnyId::FreeContour(_) => &empty,
        };
        let mut found = BTreeSet::new();
        for target in std::iter::once(of).chain(parts.iter().copied()) {
            if let Some(users) = self.users.get(&target) {
                found.extend(users.iter().copied());
            }
            if let AnyId::Node(node) = target
                && let Some(users) = self.named.get(&node)
            {
                found.extend(users.iter().copied());
            }
        }
        found.remove(&of);
        for part in parts {
            found.remove(part);
        }
        found
    }

    /// The records that read the node `node` or the record it holds ([`crate::held_by`]: a sketch and what it holds, a
    /// datum), each once, `node` itself left out: what is built on a node, as a card lists it - by id, and by name where
    /// the index holds the reads by name.
    fn readers_of_node(&self, node: &Node) -> BTreeSet<AnyId> {
        let mut readers = self.dependents_of(AnyId::Node(node.id));
        if let Some(record) = crate::held_by(&node.kind) {
            readers.extend(self.dependents_of(record));
        }
        readers
    }

    /// THE NODES BUILT ON THE NODE `node`, BY ID AND BY NAME: each record reading it or the record it holds, as the
    /// node it stands for in `nodes` - a sketch or a datum standing on a face of `node` by its own node - each once,
    /// `node` left out: what the card of a node and the card of a sketch list as built on it. By id alone the one
    /// graph of reads answers it ([`crate::NodeReads::readers_of`]); this door adds the reads through a topological
    /// name the index holds ([`NameLinks::Table`]) - the records alone do not hold the makers of names.
    #[must_use]
    pub fn reader_nodes(&self, node: &Node, nodes: &crate::RecordNodes<'_>) -> BTreeSet<Id<Node>> {
        let mut readers: BTreeSet<Id<Node>> =
            self.readers_of_node(node).into_iter().filter_map(|read| nodes.node_of(read)).collect();
        readers.remove(&node.id);
        readers
    }
}
