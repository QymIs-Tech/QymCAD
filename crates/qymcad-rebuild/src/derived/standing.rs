//! WHERE A PIECE A NODE READS STANDS NOW: the record of a piece gone and the body of a rebuild it was found in, kept
//! with the node's derived data so a node kept from memory, the cache and a tool reopened on the node read it alike.
//! The finding itself is the pass's ([`crate::pass::Pass`]).

use qymcad_doc::{Id, Node};

use super::{Derived, NodeDerived};
use crate::BodyKey;

impl NodeDerived {
    /// The body the node reads as `asked` stands in: the body a piece gone was found in ([`Standing`]), or `asked`.
    #[must_use]
    pub fn stands_in(&self, asked: BodyKey) -> BodyKey {
        stands_in(&self.standing, asked)
    }
}

/// A PIECE A NODE READS THAT IS GONE, AND WHERE IT STANDS NOW: the piece `N/k` (k > 0) a rounding was picked on, no
/// longer built, its faces and edges carried on in a body another node made - a sketch put on another face moved the
/// extrusion past the post, and the square the post's body held apart is now a piece of the extrusion's. The node is
/// built on `body`; the record keeps `asked`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Standing {
    /// The body the record names.
    pub asked: BodyKey,
    /// The body of this rebuild that holds the most of what the node names on it.
    pub body: BodyKey,
}

/// The body `asked` stands in by `standing`, the pieces gone one node reads: the body found for it, or `asked`. The one
/// reading of a [`Standing`] list, for the derived data of a node and for a pass that builds it.
pub(crate) fn stands_in(standing: &[Standing], asked: BodyKey) -> BodyKey {
    standing.iter().find(|one| one.asked == asked).map_or(asked, |one| one.body)
}

impl Derived {
    /// Where the pieces gone `node` reads stood when it was last built; none for a node not derived. What a
    /// translation outside a pass reads them by - a tool reopened on the node, the values it reads, a projection.
    pub(crate) fn standing(&self, node: Id<Node>) -> &[Standing] {
        self.node(node).map_or(&[], |derived| derived.standing.as_slice())
    }
}
