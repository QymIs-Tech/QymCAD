//! What each node of the timeline reads, and the turn the nodes are built in: the one graph the order of the timeline
//! is judged by, the file is checked by and the rebuild builds by. The one job owned here: from the records, which
//! node reads which, and in which turn every node comes after what it reads.

use std::collections::{BTreeMap, BTreeSet};

use super::listing::{Asked, each_record_of};
use crate::{AnyId, DocView, Id, Node, held_by};

/// THE NODE EVERY RECORD STANDS FOR in the timeline, looked up once for many questions: a node itself; the node holding
/// a sketch, a datum or a pattern of components ([`held_by`]); the node of the sketch an item of a sketch lies in.
pub struct RecordNodes<'v> {
    view: DocView<'v>,
    held: BTreeMap<AnyId, Id<Node>>,
}

impl<'v> RecordNodes<'v> {
    /// The nodes holding the records of `view`; of two nodes holding one record (a damaged document), the first in
    /// the order, as [`crate::node_holding`] finds it.
    #[must_use]
    pub fn of(view: DocView<'v>) -> RecordNodes<'v> {
        let mut held = BTreeMap::new();
        for node in view.timeline().in_order() {
            if let Some(record) = held_by(&node.kind) {
                held.entry(record).or_insert(node.id);
            }
        }
        RecordNodes { view, held }
    }

    /// THE NODE `id` STANDS FOR ([`node_of`]), looked up in the map built once.
    #[must_use]
    pub fn node_of(&self, id: AnyId) -> Option<Id<Node>> {
        stands_for(self.view, id, &|held| self.held.get(&held).copied())
    }
}

/// THE NODE A RECORD STANDS FOR in the timeline: a node itself; the node holding a sketch, a datum or a pattern of
/// components ([`held_by`]); the node of the sketch an item of a sketch lies in. `None` for a record no node stands for
/// (a parameter, a component, a joint) or one gone. One question at a time; [`RecordNodes`] answers many at once.
#[must_use]
pub fn node_of(view: DocView<'_>, id: AnyId) -> Option<Id<Node>> {
    stands_for(view, id, &|held| crate::node_holding(view, held).map(|node| node.id))
}

/// The node `id` stands for, the holder of a held record found by `holder` - the one rule of [`node_of`] and
/// [`RecordNodes::node_of`].
fn stands_for(view: DocView<'_>, id: AnyId, holder: &dyn Fn(AnyId) -> Option<Id<Node>>) -> Option<Id<Node>> {
    match id {
        AnyId::Node(node) => view.timeline().node(node).map(|_| node),
        AnyId::Sketch(_) | AnyId::Plane(_) | AnyId::Point(_) | AnyId::Axis(_) | AnyId::CompPattern(_) => holder(id),
        AnyId::SketchPoint(_)
        | AnyId::Entity(_)
        | AnyId::Constraint(_)
        | AnyId::Figure(_)
        | AnyId::Pattern(_)
        | AnyId::Text(_)
        | AnyId::Note(_)
        | AnyId::Projection(_)
        | AnyId::Offset(_)
        | AnyId::Contour(_) => view.sketch_of(id).and_then(|sketch| holder(AnyId::Sketch(sketch))),
        AnyId::Param(_)
        | AnyId::Component(_)
        | AnyId::Connector(_)
        | AnyId::Joint(_)
        | AnyId::Mate(_)
        | AnyId::Relation(_)
        | AnyId::ExternalRef(_)
        | AnyId::Source(_)
        | AnyId::FreeContour(_) => None,
    }
}

/// THE NODES EACH NODE READS BY REFERENCE: a record of a node (the node, the record it holds its place for, an item of
/// its sketch) naming a record of another node puts that node among what the first reads. One walk over the records:
/// what an item of a sketch names inside its own sketch is its own and is passed by; asked node by node through the
/// index of every dependent of every record, it takes 66 ms of each full rebuild of a sketch of 973 curves.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NodeReads {
    reads: BTreeMap<Id<Node>, BTreeSet<Id<Node>>>,
    /// The same reads turned round: the nodes reading each node.
    read_by: BTreeMap<Id<Node>, BTreeSet<Id<Node>>>,
}

impl NodeReads {
    /// What every node of `view` reads by reference, the nodes of its records looked up in `holders`.
    #[must_use]
    pub fn of(view: DocView<'_>, holders: &RecordNodes<'_>) -> NodeReads {
        let mut reads: BTreeMap<Id<Node>, BTreeSet<Id<Node>>> = BTreeMap::new();
        // of the items of a sketch only a projection names a record outside its sketch: the body it follows
        let projections: BTreeSet<u64> =
            view.sketches().iter().flat_map(|sketch| sketch.projections.ids()).map(Id::raw).collect();
        each_record_of(view, Asked::Items(&projections), &mut |entry| {
            // an item of a sketch belongs to the node of its sketch, and what it names inside its own sketch is its own
            let home = entry.sketch().and_then(|sketch| view.sketch(sketch));
            let user = match home {
                Some(sketch) => holders.held.get(&AnyId::Sketch(sketch.id)).copied(),
                None => holders.node_of(entry.id()),
            };
            let Some(user) = user else { return };
            for target in entry.refs().ids() {
                if home.is_some_and(|sketch| sketch.holds_item(target)) {
                    continue;
                }
                if let Some(read) = holders.node_of(target)
                    && read != user
                {
                    reads.entry(user).or_default().insert(read);
                }
            }
        });
        let mut read_by: BTreeMap<Id<Node>, BTreeSet<Id<Node>>> = BTreeMap::new();
        for reader in reads.keys() {
            for read in reads.get(reader).into_iter().flatten() {
                read_by.entry(*read).or_default().insert(*reader);
            }
        }
        NodeReads { reads, read_by }
    }

    /// The nodes `node` reads.
    pub fn of_node(&self, node: Id<Node>) -> impl Iterator<Item = Id<Node>> + '_ {
        self.reads.get(&node).into_iter().flatten().copied()
    }

    /// The nodes reading `node`.
    pub fn readers_of(&self, node: Id<Node>) -> impl Iterator<Item = Id<Node>> + '_ {
        self.read_by.get(&node).into_iter().flatten().copied()
    }

    /// A read besides those the records name (the body a node works on, handed down the chain of its part), which the
    /// rebuild adds.
    pub fn add(&mut self, read: Read) {
        let Read { reader, read } = read;
        if reader != read {
            self.reads.entry(reader).or_default().insert(read);
            self.read_by.entry(read).or_default().insert(reader);
        }
    }

    /// THE TURN THE NODES OF `order` ARE BUILT IN: every node after every node it reads, the place in `order` deciding
    /// between nodes free at once - so an order whose every node stands after what it reads is its own turn, and a
    /// sketch or a datum, out of the history, is built after what it reads wherever it stands. Nodes reading one
    /// another round are not in the turn: they are [`BuildTurn::round`], in the order's order.
    #[must_use]
    pub fn turn(&self, order: &[Id<Node>]) -> BuildTurn {
        let place = crate::BuildOrder::of_nodes(order);
        let mut waiting: BTreeMap<Id<Node>, usize> = BTreeMap::new();
        let mut readers: BTreeMap<Id<Node>, Vec<Id<Node>>> = BTreeMap::new();
        for id in order {
            let inputs: Vec<Id<Node>> = self.of_node(*id).filter(|input| place.holds(*input)).collect();
            waiting.insert(*id, inputs.len());
            for input in inputs {
                readers.entry(input).or_default().push(*id);
            }
        }
        // the nodes free to build, by their place in the order
        let mut free: BTreeMap<usize, Id<Node>> = BTreeMap::new();
        for id in order {
            if let Some(at) = place.at(*id).filter(|_| waiting.get(id) == Some(&0)) {
                free.insert(at, *id);
            }
        }
        let mut turn: Vec<Id<Node>> = Vec::with_capacity(order.len());
        while let Some(first) = free.pop_first() {
            let id = first.1;
            turn.push(id);
            for reader in readers.get(&id).into_iter().flatten() {
                if let Some(left) = waiting.get_mut(reader) {
                    *left = left.saturating_sub(1);
                    if *left == 0
                        && let Some(at) = place.at(*reader)
                    {
                        free.insert(at, *reader);
                    }
                }
            }
        }
        let built: BTreeSet<Id<Node>> = turn.iter().copied().collect();
        let round = order.iter().copied().filter(|id| !built.contains(id)).collect();
        BuildTurn { turn, round }
    }
}

/// One node reading another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Read {
    /// The node that reads.
    pub reader: Id<Node>,
    /// The node it reads.
    pub read: Id<Node>,
}

/// The turn the nodes are built in, and those reading one another round ([`NodeReads::turn`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildTurn {
    /// Every node not in a round, each after what it reads.
    pub turn: Vec<Id<Node>>,
    /// The nodes reading one another round, which no turn builds, in the order's order.
    pub round: Vec<Id<Node>>,
}
