//! The one report of one rebuild run: what it built, what it could not, the references it carried onto another name
//! and how it ended. Every end (done, stopped, failed, unwound) gives one report; what the report tells the person is
//! the notice crate's rule, which reads it.

use std::time::Duration;

use qymcad_doc::{Id, NameId, Node, Refusal};

/// What one run did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RebuildReport {
    /// How many nodes it built.
    pub built: u32,
    /// How many of them took the bodies a file kept as landed, their operations not run
    /// ([`crate::Rebuilder::take_from_file`]).
    pub taken: u32,
    /// The nodes it could not build, each with its reason.
    pub failed: Vec<NodeFailure>,
    /// The references it carried onto another name.
    pub rebinds: Vec<Rebound>,
    /// How many of them were found by place, which the person is told about.
    pub found_by_place: u32,
    /// For every wave run in parcels, how many parcels it ran side by side, in the order of the waves. Empty when every
    /// wave ran on the document's session alone: a budget of one thread, or waves of one node.
    pub side_by_side: Vec<u32>,
    /// How it ended.
    pub ended: RebuildEnd,
    /// How long it took. Not part of what a run derives: two runs of one revision differ in it alone.
    pub spent: Duration,
}

/// A node a run could not build.
#[derive(Clone, Debug, PartialEq)]
pub struct NodeFailure {
    /// The node.
    pub node: Id<Node>,
    /// Why.
    pub refusal: Refusal,
}

/// A reference of a node carried onto another name by a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rebound {
    /// The node holding the reference.
    pub node: Id<Node>,
    /// The name the reference holds.
    pub was: NameId,
    /// The name it resolved to.
    pub now: NameId,
}

/// How a run ended.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum RebuildEnd {
    /// Every node it came to was derived.
    #[default]
    Done,
    /// It was stopped; the nodes it did not reach are built by the next run.
    Stopped,
    /// It could not run at all.
    Failed {
        /// Why.
        refusal: Refusal,
    },
    /// The job unwound; the kernel's state is unknown and the next run starts from nothing.
    Panicked,
}
