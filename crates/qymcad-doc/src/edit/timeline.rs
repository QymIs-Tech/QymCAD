//! The write guard of the timeline: nodes put in at the rollback bar or after a node, reordered, switched off, removed,
//! and the bar moved. Every write that changes the order or what a node reads keeps the rule of building: a node
//! stands after everything it reads. A write that would break it is refused and leaves the timeline as it was.
//!
//! A body is carried down the timeline by a chain of nodes, each reading the body the node above it made
//! ([`BodyRef`]). A node put in between two links of a chain takes the body over: the next node that read the body
//! the new node reads now reads the new node's body, as a step added between two steps of building in every
//! parametric modeller does. A reorder moves a node out of its chain (the node below it reads what it read) and into
//! the chain at its new place (it reads the last body of the chain above it, and the next node of the chain reads its
//! body), so moving a fillet above a hole swaps the two in the chain instead of leaving both reading one body. The
//! chains are read from [`crate::Record::refs`]; a node that reads several bodies (a boolean of two) is no link of a
//! chain and keeps what it reads.

use std::collections::BTreeMap;

use super::{Arc, Document, Id, IdTaken, Mark, Node, Refusal};

use crate::document::bar_place;
use crate::record::{BodyChange, Record, RefSet, bodies_read, repoint};
use crate::records::{
    BarAt, BasePlane, BodyRef, BodySlot, ComponentRec, FeatureKind, NodeState, PartBar, ProjectionSource, RollbackBar,
    SketchPlane, SketchRec,
};
use crate::{AnyId, DependencyIndex, DocView, Name, NameLinks, StructureRefusal, Timeline, held_by};

/// Where a node is put in the timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NodePlace {
    /// At the rollback bar: right below the last built node. The bar moves past the new node, so it is built; with the
    /// bar at the end this is the end.
    AtBar,
    /// Before every node: the first step of building. The bar stays where it stands, so with the bar at the start the
    /// new node is not built.
    AtStart,
    /// Right after this node.
    After(Id<Node>),
}

/// A write guard over the timeline of a draft.
pub struct TimelineEdit<'e> {
    doc: &'e mut Document,
    mark: Mark<'e>,
}

impl<'e> TimelineEdit<'e> {
    pub(super) fn new(doc: &'e mut Document, mark: Mark<'e>) -> TimelineEdit<'e> {
        TimelineEdit { doc, mark }
    }

    fn timeline(&mut self) -> &mut Timeline {
        self.mark.hit();
        self.doc.fields_mut().timeline
    }

    /// The node with this id, as it stands in the draft.
    #[must_use]
    pub fn get(&self, id: Id<Node>) -> Option<&Node> {
        self.doc.view().timeline().node(id)
    }

    /// Puts a node in at `place`. Put in above other nodes, it takes over the bodies it reads: for every body it
    /// reads, the next node below it that read that body reads the new node's body instead. A node of a part asked
    /// to stand past a node that reads the part whole (a mirror of it, a clone) stands right before that reader, the
    /// bar left where it stood, unless it reads a body made after the reader. A sketch the node reads that stands
    /// below it - past the bar, which puts bodies aside and not sketches - is moved up to stand right before it, so an
    /// operation made of a sketch drawn after the place it is put in builds; one whose plane is read from below stays,
    /// and the node is refused.
    ///
    /// # Errors
    ///
    /// [`IdTaken`] (as a [`Refusal`]) when a node with the node's id exists; [`StructureRefusal::Gone`] when the node
    /// to put it after does not exist; [`StructureRefusal::OrderBreaksInputs`] when the node reads a node that would
    /// stand after it. The timeline is left as it was.
    pub fn insert(&mut self, node: Node, place: NodePlace) -> Result<Id<Node>, Refusal> {
        self.mark.hit();
        insert_into(self.doc, node, place)
    }

    /// Replaces the operation of a node, keeping its id, name, part and state: the edit path of a node uses the same
    /// value the create path made.
    ///
    /// # Errors
    ///
    /// [`StructureRefusal::Gone`] when there is no such node; [`StructureRefusal::OrderBreaksInputs`] when the new
    /// operation reads a node that stands after it. The node is left as it was.
    pub fn replace_kind(&mut self, node: Id<Node>, kind: FeatureKind) -> Result<(), Refusal> {
        let old = {
            let record = self.node_mut(node)?;
            core::mem::replace(&mut record.kind, kind)
        };
        if order_holds(self.doc) {
            return Ok(());
        }
        if let Some(record) = self.doc.fields_mut().timeline.nodes.map_mut().get_mut(&node) {
            record.kind = old;
        }
        Err(order_breaks(node))
    }

    /// Switches a node on or off.
    ///
    /// # Errors
    ///
    /// [`StructureRefusal::Gone`] when there is no such node.
    pub fn set_state(&mut self, node: Id<Node>, state: NodeState) -> Result<(), Refusal> {
        self.node_mut(node)?.state = state;
        Ok(())
    }

    /// Moves a node into another component, keeping its id, name, place in the order and state: a sketch cut from
    /// one part and pasted into another stays the sketch it was. A bar of the part it leaves standing right below it
    /// moves up to the node of that part above. Which component may hold it is the operation's to
    /// judge.
    ///
    /// # Errors
    ///
    /// [`StructureRefusal::Gone`] when there is no such node.
    pub fn set_part(&mut self, node: Id<Node>, part: Id<ComponentRec>) -> Result<(), Refusal> {
        let at = self.doc.view().timeline().position(node);
        let held = self.node_mut(node)?;
        let from = held.part;
        held.part = part;
        if from != part
            && let Some(at) = at
        {
            bar_lets_go(self.timeline(), from, NodeAt { node, at });
        }
        Ok(())
    }

    /// Renames a node.
    ///
    /// # Errors
    ///
    /// [`StructureRefusal::Gone`] when there is no such node.
    pub fn set_name(&mut self, node: Id<Node>, name: Name) -> Result<(), Refusal> {
        self.node_mut(node)?.name = name;
        Ok(())
    }

    /// Takes a node out of the timeline; answers it, or `None` when there was none. A bar standing right below it
    /// moves up to the node of its part above. What read the node is not touched here: the delete operation decides,
    /// by one policy for every record, whether its dependents go along or stay and turn red, and hands the readers of a
    /// node it deletes alone the body the node stood on first ([`crate::Edit::hand_body_on`]).
    pub fn remove(&mut self, node: Id<Node>) -> Option<Node> {
        let at = self.doc.view().timeline().position(node)?;
        let timeline = self.timeline();
        let part = timeline.node(node).map(|held| held.part);
        Arc::make_mut(&mut timeline.order).remove(at);
        let removed = timeline.nodes.map_mut().remove(&node);
        if let Some(part) = part {
            bar_lets_go(timeline, part, NodeAt { node, at });
        }
        removed
    }

    /// Puts `node` over the node of its id; nothing for a node the timeline does not hold.
    pub(crate) fn put(&mut self, node: Node) {
        if let Ok(slot) = self.node_mut(node.id) {
            *slot = node;
        }
    }

    /// THE BODY `body` HANDED ON TO THE NODE `node`: the first node below it that reads `body` reads the body of
    /// `node` instead, as [`TimelineEdit::insert`] hands on a body the new node names. For a node whose tool lands on
    /// the body of its part, which it does not name, put in at the bar or after a node: a box added to the part's body
    /// above a hole on the block takes the block over, and the hole works on the box joined to it, not on the block
    /// again beside it (two bodies, 16499 mm^3, where one of 8497 mm^3 is). Nothing changes where no node below reads
    /// `body`.
    ///
    /// # Errors
    ///
    /// [`StructureRefusal::Gone`] when `node` is not in the timeline.
    pub fn hand_on(&mut self, body: BodyRef, node: Id<Node>) -> Result<(), Refusal> {
        let timeline = self.timeline();
        let at = timeline.position(node).ok_or_else(|| Refusal::gone(AnyId::Node(node)))?;
        if let Some(next) = next_consumer(timeline, at, body) {
            repoint_in(timeline, next, BodyChange { from: body, to: own(node) });
        }
        Ok(())
    }

    /// Moves a node to `to`. The bar names a node, so it stays on the node it named. A node that carries one body on
    /// leaves its chain at the old place and joins the chain at the new one (see the module documentation).
    ///
    /// # Errors
    ///
    /// The refusals of [`check_reorder`]; the order is left as it was.
    pub fn reorder(&mut self, node: Id<Node>, to: NodePlace) -> Result<(), Refusal> {
        if let Some(moved) = reordered(self.doc, node, to)? {
            *self.timeline() = moved;
        }
        Ok(())
    }

    /// Moves a rollback bar: the bar of one part, or of every part at once ([`BarAt`]); the bars of the other parts
    /// stay where they stand.
    ///
    /// # Errors
    ///
    /// [`StructureRefusal::Gone`] when the bar is to stand after a node that does not exist, or the part named does
    /// not exist.
    pub fn set_bar(&mut self, at: BarAt) -> Result<(), Refusal> {
        let view = self.doc.view();
        let part_of = |part: Id<ComponentRec>| {
            if view.components().store().contains(part) { Ok(part) } else { Err(Refusal::gone(AnyId::Component(part))) }
        };
        let moved = match at {
            BarAt::After(node) => {
                let part = view.timeline().node(node).ok_or_else(|| Refusal::gone(AnyId::Node(node)))?.part;
                Some(PartMoved { part, bar: RollbackBar::After(node) })
            }
            BarAt::StartOf(part) => Some(PartMoved { part: part_of(part)?, bar: RollbackBar::AtStart }),
            BarAt::EndOf(part) => Some(PartMoved { part: part_of(part)?, bar: RollbackBar::AtEnd }),
            BarAt::StartOfEvery | BarAt::EndOfEvery => None,
        };
        let parts: Vec<Id<ComponentRec>> = view.timeline().in_order().map(|node| node.part).collect();
        let timeline = self.timeline();
        if let Some(PartMoved { part, bar }) = moved {
            keep_bar(timeline, part, bar);
        } else if at == BarAt::StartOfEvery {
            for part in parts {
                keep_bar(timeline, part, RollbackBar::AtStart);
            }
        } else {
            timeline.bars.clear();
        }
        Ok(())
    }

    fn node_mut(&mut self, node: Id<Node>) -> Result<&mut Node, Refusal> {
        if !self.doc.view().timeline().nodes().contains(node) {
            return Err(Refusal::gone(AnyId::Node(node)));
        }
        self.timeline().nodes.map_mut().get_mut(&node).ok_or_else(|| Refusal::gone(AnyId::Node(node)))
    }
}

/// A node to be put in, before it has an id of its own: what [`check_insert`] tries.
#[derive(Clone, Copy, Debug)]
pub struct NodeDraft<'a> {
    /// The operation and its values.
    pub kind: &'a FeatureKind,
    /// The part it belongs to.
    pub part: Id<ComponentRec>,
    /// Where it is put in.
    pub place: NodePlace,
    /// The sketches the write fixes where they stand before it puts the node in, each on a datum plane of its own
    /// laid at the place: on the copy they lie on a base plane, reading nothing of the history.
    pub loose: &'a [Id<SketchRec>],
}

/// Whether a node of `draft` may be put in, with the refusal [`TimelineEdit::insert`] would answer: the insert run on a
/// copy of the document, the sketches it reads from below lifted up to it and the order of building checked, so an
/// operation answers before Enter what Apply would answer.
///
/// # Errors
///
/// As [`TimelineEdit::insert`]: [`StructureRefusal::Gone`] when the node to put it after does not exist;
/// [`StructureRefusal::OrderBreaksInputs`] when the node reads a node that would stand after it.
pub fn check_insert(view: &DocView<'_>, draft: NodeDraft<'_>) -> Result<(), Refusal> {
    let doc = view.doc();
    // an id no record holds: past the greatest of the document, as its allocator hands them out
    let raw = doc.greatest_id().map_or(1, |most| most.saturating_add(1));
    let node = Node {
        id: Id::from_raw(raw),
        name: Name::Given(String::new()),
        kind: draft.kind.clone(),
        part: draft.part,
        state: NodeState::Active,
    };
    let mut trial = Document::clone(doc);
    let sketches = trial.fields_mut().sketches.map_mut();
    for sketch in draft.loose {
        if let Some(record) = sketches.get_mut(sketch) {
            record.plane = SketchPlane::World(BasePlane::Xy);
        }
    }
    insert_into(&mut trial, node, draft.place).map(drop)
}

/// THE ONE PLACE A NODE IS PUT IN, for the write ([`TimelineEdit::insert`]) and for the check ([`check_insert`]).
fn insert_into(doc: &mut Document, node: Node, place: NodePlace) -> Result<Id<Node>, Refusal> {
    let id = node.id;
    let view = doc.view();
    let timeline = view.timeline();
    if timeline.nodes().contains(id) {
        return Err(IdTaken { raw: id.raw() }.into());
    }
    let part = node.part;
    let before_bar = timeline.bar(part);
    let len = timeline.len();
    let asked = match place {
        NodePlace::AtBar => timeline.bar_position(part),
        NodePlace::AtStart => 0,
        NodePlace::After(anchor) => {
            timeline.position(anchor).ok_or_else(|| Refusal::gone(AnyId::Node(anchor)))?.saturating_add(1)
        }
    };
    let at = place_of(PlaceAsked { view, node: &node, asked });
    let bar = if at == asked {
        match place {
            NodePlace::AtBar if before_bar == RollbackBar::AtEnd => before_bar,
            NodePlace::AtBar => RollbackBar::After(id),
            NodePlace::After(anchor) if before_bar == RollbackBar::After(anchor) => RollbackBar::After(id),
            NodePlace::AtStart | NodePlace::After(_) => before_bar,
        }
    } else {
        before_bar
    };
    let saved = timeline.clone();
    let reads = bodies_read(&node);
    let timeline = doc.fields_mut().timeline;
    Arc::make_mut(&mut timeline.order).insert(at, id);
    timeline.nodes.map_mut().insert(id, node);
    keep_bar(timeline, part, bar);
    if at < len {
        for body in reads {
            if let Some(next) = next_consumer(timeline, at, body) {
                repoint_in(timeline, next, BodyChange { from: body, to: own(id) });
            }
        }
        lift_sketches_read(doc, id);
        if !order_holds(doc) {
            *doc.fields_mut().timeline = saved;
            return Err(order_breaks(id));
        }
    }
    Ok(id)
}

/// Whether `node` may move to `to`, with the refusal [`TimelineEdit::reorder`] would answer: the move tried on a copy
/// of the timeline, chains and all, and the order of building checked on it, so an operation answers before Enter what
/// Apply would answer.
///
/// # Errors
///
/// [`StructureRefusal::Gone`] when the node or the node to put it after does not exist;
/// [`StructureRefusal::OrderBreaksInputs`] when the new order puts a node before something it reads.
pub fn check_reorder(view: &DocView<'_>, node: Id<Node>, to: NodePlace) -> Result<(), Refusal> {
    reordered(view.doc(), node, to).map(drop)
}

/// The timeline of `doc` with `node` moved to `to`, or why the move is refused; `None` when the move changes nothing.
/// The one place the move is worked out, for the check and for the write.
fn reordered(doc: &Document, node: Id<Node>, to: NodePlace) -> Result<Option<Timeline>, Refusal> {
    if to == NodePlace::After(node) {
        return Ok(None);
    }
    let view = doc.view();
    let timeline = view.timeline();
    let from = timeline.position(node).ok_or_else(|| Refusal::gone(AnyId::Node(node)))?;
    let input = timeline.node(node).and_then(chain_input);
    let mut order = timeline.order().to_vec();
    order.remove(from);
    let at = match to {
        NodePlace::AtBar => timeline.node(node).map_or(order.len(), |held| {
            bar_place(&order, timeline.nodes(), PartBar { part: held.part, bar: timeline.bar(held.part) })
        }),
        NodePlace::AtStart => 0,
        NodePlace::After(anchor) => {
            order.iter().position(|n| *n == anchor).ok_or_else(|| Refusal::gone(AnyId::Node(anchor)))? + 1
        }
    };
    order.insert(at, node);
    let mut moved = timeline.clone();
    if let Some(input) = input
        && let Some(next) = next_consumer(&moved, from, own(node))
    {
        repoint_in(&mut moved, next, BodyChange { from: own(node), to: input });
    }
    moved.order = Arc::new(order);
    if let Some(input) = input {
        let tip = chain_tip(&moved, chain_base(&moved, input, at), at);
        if tip != input {
            repoint_in(&mut moved, node, BodyChange { from: input, to: tip });
        }
        if let Some(next) = next_consumer(&moved, at, tip) {
            repoint_in(&mut moved, next, BodyChange { from: tip, to: own(node) });
        }
    }
    let mut trial = Document::clone(doc);
    *trial.fields_mut().timeline = moved;
    if !order_holds(&trial) {
        return Err(order_breaks(node));
    }
    Ok(Some(trial.view().timeline().clone()))
}

/// The own body of a node.
fn own(node: Id<Node>) -> BodyRef {
    BodyRef { node, slot: BodySlot::OWN }
}

/// The body a node carries on down its chain: the one body it reads, when it reads exactly one.
fn chain_input(node: &Node) -> Option<BodyRef> {
    match bodies_read(node).as_slice() {
        [one] => Some(*one),
        [] | [_, _, ..] => None,
    }
}

/// The first node standing below place `above` of the order that reads `body`.
fn next_consumer(timeline: &Timeline, above: usize, body: BodyRef) -> Option<Id<Node>> {
    timeline
        .order
        .iter()
        .skip(above.saturating_add(1))
        .copied()
        .find(|id| timeline.nodes.get(*id).is_some_and(|n| bodies_read(n).contains(&body)))
}

/// Makes the node `node` read another body.
fn repoint_in(timeline: &mut Timeline, node: Id<Node>, change: BodyChange) {
    if let Some(record) = timeline.nodes.map_mut().get_mut(&node) {
        repoint(record, change);
    }
}

/// The body of the chain of `input` that a node at place `at` can read: `input` itself when its maker stands above
/// `at`, else the body its maker read, and so on down the chain. The walk is bounded by the length of the timeline,
/// so a chain that loops in a damaged document cannot keep it going.
fn chain_base(timeline: &Timeline, input: BodyRef, at: usize) -> BodyRef {
    let mut base = input;
    for _ in 0..timeline.len() {
        if timeline.position(base.node).is_none_or(|maker| maker < at) {
            return base;
        }
        match timeline.node(base.node).and_then(chain_input) {
            Some(below) => base = below,
            None => return base,
        }
    }
    base
}

/// The last body of the chain from `base` among the nodes above place `at`: every node above that reads the body
/// carries the chain on with its own.
fn chain_tip(timeline: &Timeline, base: BodyRef, at: usize) -> BodyRef {
    let mut tip = base;
    for id in timeline.order.iter().take(at) {
        if timeline.nodes.get(*id).is_some_and(|n| bodies_read(n).contains(&tip)) {
            tip = own(*id);
        }
    }
    tip
}

/// Where the first node that reads `part` whole stands - a mirror of the part, a clone of it: a node whose
/// references hold the part itself ([`FeatureKind::refs`]).
fn first_reader_of(timeline: &Timeline, part: Id<ComponentRec>) -> Option<usize> {
    timeline.in_order().position(|node| node.part != part && node.kind.refs().holds(AnyId::Component(part)))
}

/// THE SKETCHES THE NODE `reader` READS THAT STAND BELOW IT, moved up to stand right before it in their order: a sketch
/// holds a place and makes no body, so it reads only what stood above it and moves past no body it hands on.
fn lift_sketches_read(doc: &mut Document, reader: Id<Node>) {
    let view = doc.view();
    let timeline = view.timeline();
    let Some(at) = timeline.position(reader) else { return };
    let index = DependencyIndex::of(view, NameLinks::IdsOnly);
    let below = timeline.order().get(at.saturating_add(1)..).unwrap_or_default();
    let lifted: Vec<Id<Node>> = below
        .iter()
        .copied()
        .filter(|id| {
            timeline.node(*id).is_some_and(|node| {
                matches!(node.kind, FeatureKind::Sketch(_))
                    && index.readers_of_node(node).into_iter().any(|read| reader_node(view, read) == Some(reader))
            })
        })
        .collect();
    if lifted.is_empty() {
        return;
    }
    let order = Arc::make_mut(&mut doc.fields_mut().timeline.order);
    for sketch in lifted {
        order.retain(|id| *id != sketch);
        let before = order.iter().position(|id| *id == reader).unwrap_or(order.len());
        order.insert(before, sketch);
    }
}

/// THE PLACE RIGHT PAST WHAT THE SKETCH `sketch` READS, at least `from`: past the lowest node holding the plane or the
/// body of its seat or a body it projects; its own records (the points of its frame) are no read. Reported behaviour:
/// a sketch on a face of a part mirrored into another, the face made after the mirror, was refused as standing before
/// what it reads.
fn past_its_reads(view: DocView<'_>, sketch: Id<SketchRec>, from: usize) -> usize {
    let Some(record) = view.sketch(sketch) else { return from };
    let mut refs = RefSet::new();
    record.refs(&mut refs);
    let own = crate::node_holding(view, AnyId::Sketch(sketch)).map(|node| node.id);
    let projected = record.projections.iter().map(|projection| match &projection.source {
        ProjectionSource::Edge { body, .. } | ProjectionSource::Face { body, .. } => body.node,
    });
    let timeline = view.timeline();
    refs.ids()
        .filter_map(|read| reader_node(view, read))
        .chain(projected)
        .filter(|node| Some(*node) != own)
        .filter_map(|node| timeline.position(node))
        .map(|at| at.saturating_add(1))
        .fold(from, usize::max)
}

/// Where a node is asked to go in: the document, the node, the place asked.
#[derive(Clone, Copy)]
struct PlaceAsked<'v> {
    view: DocView<'v>,
    node: &'v Node,
    asked: usize,
}

/// WHERE A NODE GOES IN: before every node that reads its part whole (its mirrored part, a clone of it), the reader
/// taking the part as all its nodes leave it - unless it reads, itself or through a sketch, what stands at or after
/// that reader, where it stands as asked; a sketch stands past what it reads besides, a sketch being no step of the
/// history that an order refuses. Reported behaviour: a part mirrored, then grown by a box, and the mirror stayed the
/// part as it was.
fn place_of(ask: PlaceAsked<'_>) -> usize {
    let PlaceAsked { view, node, asked } = ask;
    let timeline = view.timeline();
    let own_sketch = if let Some(AnyId::Sketch(sketch)) = held_by(&node.kind) { Some(sketch) } else { None };
    // what the node reads through a sketch counts as read by it, and a sketch's own reads count for itself
    let through = crate::record::sketches_read(view, node, crate::record::SketchReads::Any)
        .into_iter()
        .chain(own_sketch)
        .map(|sketch| past_its_reads(view, sketch, 0))
        .max();
    let reads_after = |reader: usize| {
        bodies_read(node).iter().any(|body| timeline.position(body.node).is_some_and(|place| place >= reader))
            || through.is_some_and(|past| past > reader)
    };
    let at =
        first_reader_of(timeline, node.part).filter(|reader| *reader < asked && !reads_after(*reader)).unwrap_or(asked);
    match own_sketch {
        Some(sketch) => past_its_reads(view, sketch, at),
        None => at,
    }
}

/// The node a reader stands for in the order: the node itself, the node holding the record (a datum, a sketch), or the
/// node of the sketch a record lies in.
fn reader_node(view: DocView<'_>, read: AnyId) -> Option<Id<Node>> {
    if let AnyId::Node(node) = read {
        return Some(node);
    }
    let held = |record: AnyId| crate::node_holding(view, record).map(|node| node.id);
    held(read).or_else(|| view.sketch_of(read).and_then(|sketch| held(AnyId::Sketch(sketch))))
}

fn order_breaks(node: Id<Node>) -> Refusal {
    Refusal::structure(StructureRefusal::OrderBreaksInputs, AnyId::Node(node))
}

/// Whether every node of the timeline stands after everything it reads: for each node, every record that reads the
/// node or the record it places belongs to a node further down (or to no node at all). The dependents come from one
/// [`DependencyIndex`] built for the whole check, so the check walks the document once, not once per node.
fn order_holds(doc: &Document) -> bool {
    let timeline = doc.view().timeline();
    let mut placer: BTreeMap<AnyId, Id<Node>> = BTreeMap::new();
    for node in timeline.in_order() {
        placer.insert(AnyId::Node(node.id), node.id);
        if let Some(record) = held_by(&node.kind) {
            placer.insert(record, node.id);
        }
    }
    let node_of = |user: AnyId| {
        placer
            .get(&user)
            .copied()
            .or_else(|| doc.view().sketch_of(user).and_then(|s| placer.get(&AnyId::Sketch(s)).copied()))
    };
    let index = DependencyIndex::of(doc.view(), NameLinks::IdsOnly);
    let place: BTreeMap<Id<Node>, usize> = timeline.order().iter().enumerate().map(|(at, id)| (*id, at)).collect();
    timeline.order().iter().enumerate().all(|(here, id)| {
        timeline.node(*id).is_none_or(|node| {
            index
                .readers_of_node(node)
                .into_iter()
                .filter_map(&node_of)
                .all(|user| place.get(&user).is_none_or(|there| *there >= here))
        })
    })
}

/// One part's bar moved.
struct PartMoved {
    part: Id<ComponentRec>,
    bar: RollbackBar,
}

/// Keeps `bar` as the bar of `part`: a bar at the end, or of a part that holds no node, is not kept.
fn keep_bar(timeline: &mut Timeline, part: Id<ComponentRec>, bar: RollbackBar) {
    if bar == RollbackBar::AtEnd || !timeline.in_order().any(|node| node.part == part) {
        timeline.bars.remove(&part);
    } else {
        timeline.bars.insert(part, bar);
    }
}

/// A node and where it stands in the order.
#[derive(Clone, Copy)]
struct NodeAt {
    node: Id<Node>,
    at: usize,
}

/// The bar of `part` once the node `left` is no node of it: a bar standing right below the node moves up to the node
/// of the part above it, to the start of the part when none is above; a part left with no node keeps no bar.
fn bar_lets_go(timeline: &mut Timeline, part: Id<ComponentRec>, left: NodeAt) {
    let bar = timeline.bar(part);
    if bar != RollbackBar::After(left.node) {
        keep_bar(timeline, part, bar);
        return;
    }
    let of_part = |id: &Id<Node>| timeline.node(*id).is_some_and(|node| node.part == part);
    let above = timeline.order.iter().take(left.at).rev().copied().find(of_part);
    keep_bar(timeline, part, above.map_or(RollbackBar::AtStart, RollbackBar::After));
}
