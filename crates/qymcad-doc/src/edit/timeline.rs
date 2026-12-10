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

mod past;

pub use past::NamedRead;
use past::{Reads, lowest_operation, moved_past, past_reads_asked};

use super::{Arc, Document, Id, IdTaken, Mark, Node, Refusal};

use crate::document::{among_operations, bar_place};
use crate::record::{BodyChange, bodies_read, repoint};
use crate::records::{
    BarAt, BasePlane, BodyRef, BodySlot, ComponentRec, FeatureKind, NodeState, PartBar, RollbackBar, SketchPlane,
    SketchRec,
};
use crate::{AnyId, DocView, Name, NodeReads, StructureRefusal, Timeline};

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
    /// bar left where it stood, unless it reads a body made after the reader. A sketch the node reads stands where it
    /// stands, out of the history, and is built after what it reads; the node is refused only when it reads, itself or
    /// through a sketch, an operation that would stand after it.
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

    /// Writes the bodies of `node` the person deleted ([`Node::dropped`]), in the order of their slots. Which of
    /// them may go is the operation's to judge.
    ///
    /// # Errors
    ///
    /// [`StructureRefusal::Gone`] when there is no such node.
    pub fn set_dropped(&mut self, node: Id<Node>, mut dropped: Vec<BodySlot>) -> Result<(), Refusal> {
        dropped.sort();
        dropped.dedup();
        self.node_mut(node)?.dropped = dropped;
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
        handed_on(timeline, Handed { node, at, reads: vec![body] });
        Ok(())
    }

    /// Moves a node to `to`. The bar names a node, so it stays on the node it named. A node that carries one body on
    /// leaves its chain at the old place and joins the chain at the new one (see the module documentation). Every
    /// datum of its part then goes past what it reads ([`TimelineEdit::past_its_reads`]), its reads by name `named`
    /// as the derived data found them before the move: a datum is no step of the history and stands on what it reads
    /// wherever that goes.
    ///
    /// # Errors
    ///
    /// The refusals of [`check_reorder`]; the order is left as it was.
    pub fn reorder(&mut self, node: Id<Node>, to: NodePlace, named: &[NamedRead]) -> Result<(), Refusal> {
        if let Some(moved) = reordered(self.doc, Reordered { node, to, named })? {
            *self.timeline() = moved;
        }
        Ok(())
    }

    /// THE OPERATIONS BUILT ON THE SKETCH OR DATUM `held` MOVED PAST WHAT IT READS NOW: a sketch put on a face or a
    /// datum plane made further down, or projecting a body made there, stands where it stands, out of the history; the
    /// operations built on it - what reads it or a node built on it, the next link of a chain on its body too, and a
    /// node of another part reading its part whole (a mirror, a clone) - take their place past that maker, keeping
    /// their order. A datum goes along with them: one on a face of its own part reads the body of the part as it stands
    /// at its place. A rollback bar standing right past the maker follows them, so what was built stays built. Nothing
    /// moves when the order holds, or the record is no sketch or datum.
    ///
    /// # Errors
    ///
    /// [`StructureRefusal::Gone`] when the record holds no node; [`StructureRefusal::OrderBreaksInputs`] when what it
    /// reads is built on it, so no order holds; [`StructureRefusal::PastTheBar`] when a node built on it would go past
    /// the bar of its part: it would read an operation the bar puts aside.
    ///
    /// `named` are the reads by a topological name of the document - a datum standing on a face, an edge or a vertex
    /// of the body of its part - as the derived data finds them: the document alone holds the names, not their makers.
    /// They count as reads by id do for what moves and what is built on it; the place of a sketch or a datum is never
    /// judged.
    pub fn past_its_reads(&mut self, held: AnyId, named: &[NamedRead]) -> Result<(), Refusal> {
        if let Some(moved) = past_of(self.doc, held, named)? {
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
/// copy of the document and the order of building checked, so an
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
        dropped: Vec::new(),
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

/// Whether `anchor` stands at the bar of `part`: past it with only sketches and datums between the bar and it, which
/// the bar never stands on ([`among_operations`]). A node put in right after it is put in at the bar: a sketch fixed
/// on a plane of its own at the bar, then extruded after that plane, builds there.
fn at_the_bar(timeline: &Timeline, part: Id<ComponentRec>, anchor: Id<Node>) -> bool {
    let Some(at) = timeline.position(anchor) else { return false };
    let bar = timeline.bar_position(part);
    at >= bar && timeline.order().get(bar..=at).unwrap_or_default().iter().all(|id| timeline.out_of_history(*id))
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
    let bar = if at == asked { bar_past_put(timeline, PutAt { node: id, part, place }) } else { before_bar };
    let saved = timeline.clone();
    let reads = bodies_read(&node);
    let timeline = doc.fields_mut().timeline;
    Arc::make_mut(&mut timeline.order).insert(at, id);
    timeline.nodes.map_mut().insert(id, node);
    keep_bar(timeline, part, bar);
    if at < len {
        handed_on(timeline, Handed { node: id, at, reads });
        if !order_holds(doc) {
            *doc.fields_mut().timeline = saved;
            return Err(order_breaks(id));
        }
    }
    Ok(id)
}

/// A node put in at a place asked, of a part.
#[derive(Clone, Copy)]
struct PutAt {
    node: Id<Node>,
    part: Id<ComponentRec>,
    place: NodePlace,
}

/// WHERE THE BAR OF THE PART STANDS ONCE `put.node` IS PUT IN WHERE ASKED: past it when it goes in at the bar - at the
/// bar asked, right after the node the bar stands after, or right after a sketch or a datum standing at the bar
/// ([`at_the_bar`]) - so it is built; where it stood otherwise, and at the end where the bar stands at the end.
fn bar_past_put(timeline: &Timeline, put: PutAt) -> RollbackBar {
    let PutAt { node, part, place } = put;
    let before = timeline.bar(part);
    match place {
        NodePlace::AtBar if before == RollbackBar::AtEnd => before,
        NodePlace::AtBar => RollbackBar::After(node),
        NodePlace::After(anchor) if before == RollbackBar::After(anchor) => RollbackBar::After(node),
        NodePlace::After(anchor) if at_the_bar(timeline, part, anchor) => RollbackBar::After(node),
        NodePlace::AtStart | NodePlace::After(_) => before,
    }
}

/// A node put in at `at` and the bodies it reads.
struct Handed {
    node: Id<Node>,
    at: usize,
    reads: Vec<BodyRef>,
}

/// THE BODIES A NODE PUT IN READS HANDED ON THROUGH IT: the next node below that took each of them takes the node's own
/// body instead, so the chain of its part runs through it.
fn handed_on(timeline: &mut Timeline, handed: Handed) {
    let Handed { node, at, reads } = handed;
    for body in reads {
        if let Some(next) = next_consumer(timeline, at, body) {
            repoint_in(timeline, next, BodyChange { from: body, to: own(node) });
        }
    }
}

/// Whether `node` may move to `to`, with the refusal [`TimelineEdit::reorder`] would answer: the move tried on a copy
/// of the timeline, chains and all, and the order of building checked on it, so an operation answers before Enter what
/// Apply would answer.
///
/// # Errors
///
/// [`StructureRefusal::Gone`] when the node or the node to put it after does not exist;
/// [`StructureRefusal::OrderBreaksInputs`] when the new order puts a node before something it reads.
pub fn check_reorder(view: &DocView<'_>, node: Id<Node>, to: NodePlace, named: &[NamedRead]) -> Result<(), Refusal> {
    reordered(view.doc(), Reordered { node, to, named }).map(drop)
}

/// A move of a node asked, and the reads by name of the document before it ([`TimelineEdit::reorder`]).
#[derive(Clone, Copy)]
struct Reordered<'n> {
    node: Id<Node>,
    to: NodePlace,
    named: &'n [NamedRead],
}

/// THE TIMELINE OF `doc` WITH THE SKETCH OR DATUM `held` PAST WHAT IT READS NOW, or `None` when nothing moves: a
/// sketch stands where it stands, and only when an operation built on it would read what is made after it do the
/// operations move; a datum goes past what it reads - one on a face of its own part reads the body of the part as it
/// stands at its place ([`crate::DatumBody::OfPart`]). The one move of [`TimelineEdit::past_its_reads`] and of the
/// datums a move of an operation carries ([`TimelineEdit::reorder`]).
fn past_of(doc: &Document, held: AnyId, named: &[NamedRead]) -> Result<Option<Timeline>, Refusal> {
    let view = doc.view();
    let graph = NodeReads::of(view, &crate::RecordNodes::of(view));
    let holds = order_verdict(view, &graph).holds();
    if crate::DatumRec::of(held).is_none() && holds {
        return Ok(None);
    }
    let reads = Reads { held, named, graph: &graph };
    let node = crate::node_holding(view, held).map(|node| node.id).ok_or_else(|| Refusal::gone(held))?;
    let Some(asked) = past_reads_asked(view, reads)? else {
        return if holds { Ok(None) } else { Err(order_breaks(node)) };
    };
    moved_past(doc, &asked).map(Some)
}

/// The timeline of `doc` with `node` moved to `to`, or why the move is refused; `None` when the move changes nothing.
/// The move worked out ([`moved_to`]) and judged ([`judged`]).
fn reordered(doc: &Document, asked: Reordered<'_>) -> Result<Option<Timeline>, Refusal> {
    let Reordered { node, to, named } = asked;
    let Some(moved) = moved_to(doc, node, to)? else { return Ok(None) };
    let mut trial = Document::clone(doc);
    *trial.fields_mut().timeline = judged(doc, moved, node)?;
    // every datum of the part goes past what it reads, in the order they stand; a sketch stands where it stands
    let Some(part) = trial.view().node(node).map(|moved| moved.part) else { return Ok(None) };
    let datums: Vec<AnyId> = trial
        .view()
        .timeline()
        .in_order()
        .filter(|held| held.part == part)
        .filter_map(|held| crate::DatumRec::held_by(&held.kind).map(crate::DatumRec::id))
        .collect();
    for datum in datums {
        if let Some(followed) = past_of(&trial, datum, named).map_err(|refusal| at_move(refusal, node))? {
            *trial.fields_mut().timeline = followed;
        }
    }
    Ok(Some(trial.view().timeline().clone()))
}

/// A refusal of a datum following a move said at the node moved: what its move would break.
fn at_move(refusal: Refusal, node: Id<Node>) -> Refusal {
    if refusal.cause == crate::RefusalCode::Structure(StructureRefusal::OrderBreaksInputs) {
        order_breaks(node)
    } else if refusal.cause == crate::RefusalCode::Structure(StructureRefusal::PastTheBar) {
        past_the_bar(node)
    } else {
        refusal
    }
}

/// THE ORDER OF `moved` JUDGED on `doc`: the timeline when every node stands after what it reads, else the refusal of a
/// move of `node`. The one place a move is judged, for the check and for the write.
fn judged(doc: &Document, moved: Timeline, node: Id<Node>) -> Result<Timeline, Refusal> {
    let mut trial = Document::clone(doc);
    *trial.fields_mut().timeline = moved;
    if order_holds(&trial) { Ok(trial.view().timeline().clone()) } else { Err(order_breaks(node)) }
}

/// Whether the node `node` is built for the rollback bar: held by the timeline and not put aside by it
/// ([`Timeline::put_aside`]) - a sketch and a datum past the bar stand built.
fn built(view: DocView<'_>, node: Id<Node>) -> bool {
    let timeline = view.timeline();
    timeline.node(node).is_some() && !timeline.put_aside(node)
}

/// The timeline of `doc` with `node` moved to `to`, its chains joined again, the order of building not judged; `None`
/// when the move changes nothing. The one place a move is worked out.
fn moved_to(doc: &Document, node: Id<Node>, to: NodePlace) -> Result<Option<Timeline>, Refusal> {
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
    match input {
        Some(input) => rejoined(&mut moved, ChainMove { node, input, from, at, order }),
        None => moved.order = Arc::new(order),
    }
    Ok(Some(moved))
}

/// A node that carries one body on, moved in the order: the body it reads, where it stood, where it stands now, and the
/// order with it moved.
struct ChainMove {
    node: Id<Node>,
    input: BodyRef,
    from: usize,
    at: usize,
    order: Vec<Id<Node>>,
}

/// The chains of `moved` joined again round a node moved ([`ChainMove`]): the node below its old place reads what the
/// node read, the node reads the last body of the chain above its new place, and the next node of that chain reads its
/// body. The order of `moved` becomes the order of the move.
fn rejoined(moved: &mut Timeline, change: ChainMove) {
    let ChainMove { node, input, from, at, order } = change;
    if let Some(next) = next_consumer(moved, from, own(node)) {
        repoint_in(moved, next, BodyChange { from: own(node), to: input });
    }
    moved.order = Arc::new(order);
    let tip = chain_tip(moved, chain_base(moved, input, at), at);
    if tip != input {
        repoint_in(moved, node, BodyChange { from: input, to: tip });
    }
    if let Some(next) = next_consumer(moved, at, tip) {
        repoint_in(moved, next, BodyChange { from: tip, to: own(node) });
    }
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

/// Where the first node that reads `part` whole stands ([`reads_part_whole`]).
fn first_reader_of(view: DocView<'_>, part: Id<ComponentRec>) -> Option<usize> {
    view.timeline().in_order().position(|node| reads_part_whole(view, node, part))
}

/// WHETHER THE NODE `node` OF ANOTHER PART READS `part` WHOLE, taking the part as all its nodes leave it: a mirror of
/// it or a clone of it - its references hold the part itself ([`FeatureKind::refs`]) - or a pattern of components
/// whose source the part is, its copies the part repeated. THE one rule of it, for where a node of the part goes in and
/// for what moves with a sketch or a datum. Reported behaviour: a part patterned as clones, then grown, and the copies
/// stayed the part as it was.
pub(super) fn reads_part_whole(view: DocView<'_>, node: &Node, part: Id<ComponentRec>) -> bool {
    if node.part == part {
        return false;
    }
    let patterned = if let FeatureKind::CompPattern(pattern) = node.kind {
        view.comp_pattern(pattern).is_some_and(|pattern| pattern.source == part)
    } else {
        false
    };
    patterned || node.kind.refs().holds(AnyId::Component(part))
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
/// that reader, where it stands as asked; a sketch or a datum stands where it is asked, being no step of the history
/// that an order refuses. Reported behaviour: a part mirrored, then grown by a box, and the mirror stayed the
/// part as it was.
fn place_of(ask: PlaceAsked<'_>) -> usize {
    let PlaceAsked { view, node, asked } = ask;
    if node.kind.code().out_of_history() {
        return asked;
    }
    let timeline = view.timeline();
    // what the node reads through a sketch counts as read by it
    let sketches = crate::record::sketches_read(view, &node.kind, crate::record::SketchReads::Any);
    let graph = (!sketches.is_empty()).then(|| NodeReads::of(view, &crate::RecordNodes::of(view)));
    let through = graph.as_ref().and_then(|graph| {
        sketches
            .into_iter()
            .filter_map(|sketch| lowest_operation(view, Reads { held: AnyId::Sketch(sketch), named: &[], graph }))
            .filter_map(|lowest| timeline.position(lowest))
            .map(|at| at.saturating_add(1))
            .max()
    });
    let reads_after = |reader: usize| {
        bodies_read(node).iter().any(|body| timeline.position(body.node).is_some_and(|place| place >= reader))
            || through.is_some_and(|past| past > reader)
    };
    first_reader_of(view, node.part).filter(|reader| *reader < asked && !reads_after(*reader)).unwrap_or(asked)
}

fn order_breaks(node: Id<Node>) -> Refusal {
    Refusal::structure(StructureRefusal::OrderBreaksInputs, AnyId::Node(node))
}

/// The refusal of a move that would take an operation built on a sketch or a datum past the rollback bar of its part.
fn past_the_bar(node: Id<Node>) -> Refusal {
    Refusal::structure(StructureRefusal::PastTheBar, AnyId::Node(node))
}

/// THE LOWEST OPERATION THE SKETCH OR DATUM `held` READS, by id or by name (`named`, the reads by a topological name
/// the derived data finds), through the sketches and datums it reads to the operations behind them, a datum on a body
/// counted at its own place; `None` when it reads no operation - a sketch on a datum plane offset from a base plane.
/// What an operation put in at a place asks of a sketch it reads - whether the sketch reads what stands below that
/// place. Reported behaviour: a sketch on a datum plane below the bar was reseated on a plane of its own, the plane
/// always built.
#[must_use]
pub fn read_last(view: DocView<'_>, held: AnyId, named: &[NamedRead]) -> Option<Id<Node>> {
    let graph = NodeReads::of(view, &crate::RecordNodes::of(view));
    lowest_operation(view, Reads { held, named, graph: &graph })
}

/// Whether the order of the timeline of `doc` can be built ([`order_verdict`]).
fn order_holds(doc: &Document) -> bool {
    let view = doc.view();
    order_verdict(view, &NodeReads::of(view, &crate::RecordNodes::of(view))).holds()
}

/// An operation standing before an operation it reads, itself or through the sketches and datums it reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LateRead {
    /// The operation that reads.
    pub(crate) reader: Id<Node>,
    /// The operation it reads, standing after it.
    pub(crate) read: Id<Node>,
}

/// Why the order of a timeline cannot be built, if it cannot: the reads standing late, and the nodes reading round.
pub(crate) struct OrderVerdict {
    /// Each operation standing before an operation it reads.
    pub(crate) late: Vec<LateRead>,
    /// The nodes reading one another round ([`crate::BuildTurn::round`]).
    pub(crate) round: Vec<Id<Node>>,
}

impl OrderVerdict {
    /// Whether the order can be built: no read late, no round.
    fn holds(&self) -> bool {
        self.late.is_empty() && self.round.is_empty()
    }
}

/// THE ONE JUDGE OF AN ORDER, for an edit and for a file opened: every operation stands after every operation it reads -
/// itself, or through the sketches and datums it reads, which stand out of the history wherever they are - and nothing
/// reads itself round, through any node ([`NodeReads::turn`]). A sketch or a datum is built after what it reads wherever
/// it stands, so its own place is judged by nothing but a round. What each node reads is the one graph the rebuild
/// builds by ([`NodeReads`]), `reads`, built once by the caller for `view`.
pub(crate) fn order_verdict(view: DocView<'_>, reads: &NodeReads) -> OrderVerdict {
    let timeline = view.timeline();
    let round = reads.turn(timeline.order()).round;
    let place = timeline.build_order();
    let mut late = Vec::new();
    let by_name = |_: Id<Node>| Vec::new();
    for reader in timeline.order().iter().copied().filter(|id| !timeline.out_of_history(*id)) {
        let Some(here) = place.at(reader) else { continue };
        for id in
            past::operations_reached(timeline, past::Reached { reads, by_name: &by_name, from: reader }).operations
        {
            if place.at(id).is_some_and(|there| there > here) {
                late.push(LateRead { reader, read: id });
            }
        }
    }
    OrderVerdict { late, round }
}

/// One part's bar moved.
struct PartMoved {
    part: Id<ComponentRec>,
    bar: RollbackBar,
}

/// Keeps `bar` as the bar of `part`, stood among the operations ([`among_operations`]): a bar at the end, or of a part
/// that holds no node, is not kept. THE one writer of the bars of a timeline.
fn keep_bar(timeline: &mut Timeline, part: Id<ComponentRec>, bar: RollbackBar) {
    let bar = among_operations(&timeline.order, |id| timeline.nodes.get(id), PartBar { part, bar });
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
