//! The order of building of a timeline: where each node stands, and where each body stands by the node that makes it
//! and its slot. The one job owned here: from an order of nodes, the place of a node and of a body.

use std::collections::BTreeMap;

use crate::{Id, Node};

/// The order of building of a timeline, for its bodies.
#[derive(Clone, Debug, Default)]
pub struct BuildOrder {
    place: BTreeMap<Id<Node>, usize>,
}

/// Where a body stands in the order of building: the place of the node that makes it, then its slot. A body of a node
/// no longer in the timeline stands last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct BodyPlace {
    node: NodePlaceIn,
    slot: u32,
}

/// Where a node stands in the order of building; one no longer in the timeline after every other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum NodePlaceIn {
    /// At this place.
    At(usize),
    /// Not in the timeline.
    Gone,
}

impl BuildOrder {
    /// THE PLACE OF EACH NODE of `order`, from 0: the one map from a node to where it stands, for the timeline and for
    /// an order the rebuild builds in.
    #[must_use]
    pub fn of_nodes(order: &[Id<Node>]) -> BuildOrder {
        let mut place = BTreeMap::new();
        for at in 0..order.len() {
            if let Some(node) = order.get(at) {
                place.insert(*node, at);
            }
        }
        BuildOrder { place }
    }

    /// Where `node` stands, from 0; `None` for a node not in the order.
    #[must_use]
    pub fn at(&self, node: Id<Node>) -> Option<usize> {
        self.place.get(&node).copied()
    }

    /// Where `body` stands.
    #[must_use]
    pub fn of(&self, body: crate::BodyRef) -> BodyPlace {
        let node = self.place.get(&body.node).map_or(NodePlaceIn::Gone, |at| NodePlaceIn::At(*at));
        BodyPlace { node, slot: body.slot.index }
    }

    /// Whether `node` is in the timeline.
    #[must_use]
    pub fn holds(&self, node: Id<Node>) -> bool {
        self.place.contains_key(&node)
    }
}
