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

use crate::record::{BodyChange, bodies_read, repoint};
use crate::records::{BodyRef, BodySlot, ComponentRec, FeatureKind, NodeState, RollbackBar};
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
        let id = node.id;
        let view = self.doc.view();
        let timeline = view.timeline();
        if timeline.nodes().contains(id) {
            return Err(IdTaken { raw: id.raw() }.into());
        }
        let before_bar = timeline.bar();
        let len = timeline.len();
        let asked = match place {
            NodePlace::AtBar => timeline.bar_position(),
            NodePlace::AtStart => 0,
            NodePlace::After(anchor) => {
                timeline.position(anchor).ok_or_else(|| Refusal::gone(AnyId::Node(anchor)))?.saturating_add(1)
            }
        };
        // a node of a part stands before every node that reads the part whole (its mirrored part, a clone of it), the
        // reader taking the part as all its nodes leave it - unless it reads a body made after that reader, where it
        // stands as asked. Reported behaviour: a part mirrored, then grown by a box, and the mirror stayed the part as
        // it was.
        let reads_after = |reader: usize| {
            bodies_read(&node).iter().any(|body| timeline.position(body.node).is_some_and(|place| place >= reader))
        };
        let at = first_reader_of(timeline, node.part)
            .filter(|reader| *reader < asked && !reads_after(*reader))
            .unwrap_or(asked);
        let bar = if at < asked {
            before_bar
        } else {
            match place {
                NodePlace::AtBar if before_bar == RollbackBar::AtEnd => before_bar,
                NodePlace::AtBar => RollbackBar::After(id),
                NodePlace::After(anchor) if before_bar == RollbackBar::After(anchor) => RollbackBar::After(id),
                NodePlace::AtStart | NodePlace::After(_) => before_bar,
            }
        };
        let saved = timeline.clone();
        let reads = bodies_read(&node);
        let timeline = self.timeline();
        Arc::make_mut(&mut timeline.order).insert(at, id);
        timeline.nodes.map_mut().insert(id, node);
        timeline.bar = bar;
        if at < len {
            for body in reads {
                if let Some(next) = next_consumer(timeline, at, body) {
                    repoint_in(timeline, next, BodyChange { from: body, to: own(id) });
                }
            }
            lift_sketches_read(self.doc, id);
            if !order_holds(self.doc) {
                *self.doc.fields_mut().timeline = saved;
                return Err(order_breaks(id));
            }
        }
        Ok(id)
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
    /// one part and pasted into another stays the sketch it was. Which component may hold it is the operation's to
    /// judge.
    ///
    /// # Errors
    ///
    /// [`StructureRefusal::Gone`] when there is no such node.
    pub fn set_part(&mut self, node: Id<Node>, part: Id<ComponentRec>) -> Result<(), Refusal> {
        self.node_mut(node)?.part = part;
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
    /// moves up to the node above. What read the node is not touched here: the delete operation decides, by one policy
    /// for every record, whether its dependents go along or stay and turn red, and hands the readers of a node it
    /// deletes alone the body the node stood on first ([`crate::Edit::hand_body_on`]).
    pub fn remove(&mut self, node: Id<Node>) -> Option<Node> {
        let at = self.doc.view().timeline().position(node)?;
        let timeline = self.timeline();
        Arc::make_mut(&mut timeline.order).remove(at);
        if timeline.bar == RollbackBar::After(node) {
            timeline.bar = at
                .checked_sub(1)
                .and_then(|above| timeline.order.get(above).copied())
                .map_or(RollbackBar::AtStart, RollbackBar::After);
        }
        timeline.nodes.map_mut().remove(&node)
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

    /// Moves the rollback bar.
    ///
    /// # Errors
    ///
    /// [`StructureRefusal::Gone`] when the bar is to stand after a node that does not exist.
    pub fn set_bar(&mut self, bar: RollbackBar) -> Result<(), Refusal> {
        if let RollbackBar::After(node) = bar
            && !self.doc.view().timeline().nodes().contains(node)
        {
            return Err(Refusal::gone(AnyId::Node(node)));
        }
        self.timeline().bar = bar;
        Ok(())
    }

    fn node_mut(&mut self, node: Id<Node>) -> Result<&mut Node, Refusal> {
        if !self.doc.view().timeline().nodes().contains(node) {
            return Err(Refusal::gone(AnyId::Node(node)));
        }
        self.timeline().nodes.map_mut().get_mut(&node).ok_or_else(|| Refusal::gone(AnyId::Node(node)))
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
        NodePlace::AtBar => match timeline.bar() {
            RollbackBar::AtStart => 0,
            RollbackBar::After(held) => order.iter().position(|n| *n == held).map_or(order.len(), |p| p + 1),
            RollbackBar::AtEnd => order.len(),
        },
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
