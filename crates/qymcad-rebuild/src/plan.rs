//! The plan of a rebuild: which nodes a revision needs built against the previous derived data, in which waves, and
//! how heavy that is. The one job owned here is "say what a run will do before it runs": the quiet sign or the loud
//! card of the window, and the check that a run builds no node outside its plan, read it.

use std::collections::BTreeSet;

use qymcad_doc::{DocState, DocView, Id, Node, SketchDigests};
use qymcad_kernel_port::GeomQuality;
use qymcad_ops::{ChangeFeature, Cost, FeatureOp, Operation};

use crate::Derived;
use crate::graph::{BlobRule, Graph};

/// What a run will build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RebuildPlan {
    /// The nodes it builds, in the order of building.
    pub nodes: Vec<Id<Node>>,
    /// The same nodes in waves: every node of a wave reads only nodes of earlier waves or nodes not rebuilt.
    pub waves: Vec<Wave>,
    /// How many nodes the timeline holds.
    pub total: u32,
    /// Heavy when any node it builds is heavy by its own operation's cost.
    pub cost: Cost,
}

/// One wave of a run: nodes that read nothing of each other, built side by side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wave {
    /// The nodes, in the order of building.
    pub nodes: Vec<Id<Node>>,
}

/// THE PLAN of the revision `state` against `memo` at the mesh `quality`: the nodes whose recipe key differs from the
/// one `memo` was built with, those `memo` did not finish, and the makers of every body such a node reads that the
/// kernel does not hold.
#[must_use]
pub fn plan(state: &DocState, memo: &Derived, quality: GeomQuality) -> RebuildPlan {
    let graph = Graph::of(state, memo, quality, &SketchDigests::default());
    plan_of(&graph, memo, state.view())
}

/// THE PLAN of `state` against `memo` as the pass will build it: a body only in a blob loaded from it, so its maker is
/// no work, as [`plan_of`] finds it on the memo the pass loads first. What a rebuild says it builds when it starts.
/// `sketches` are the digests the plan before left, caught up with `state` here: the thread of the window plans at
/// every frame of a drag, and reads of a sketch what the frame wrote.
pub(crate) fn plan_as_loaded(
    state: &DocState,
    memo: &Derived,
    quality: GeomQuality,
    sketches: &mut SketchDigests,
) -> RebuildPlan {
    sketches.catch_up(state.view());
    let graph = Graph::of(state, memo, quality, sketches);
    plan_by(&graph, state.view(), &graph.work_with(memo, BlobRule::Load))
}

/// The plan from a graph already made, so the pass and the plan agree by construction.
pub(crate) fn plan_of(graph: &Graph, memo: &Derived, view: DocView<'_>) -> RebuildPlan {
    plan_by(graph, view, &graph.work(memo))
}

/// The plan of `work` in `graph`.
fn plan_by(graph: &Graph, view: DocView<'_>, work: &BTreeSet<Id<Node>>) -> RebuildPlan {
    let waves: Vec<Wave> = graph.waves(work).into_iter().map(|nodes| Wave { nodes }).collect();
    let nodes: Vec<Id<Node>> = graph.order.iter().copied().filter(|id| work.contains(id)).collect();
    let cost = if nodes.iter().any(|id| node_cost(view, *id) == Cost::Heavy) { Cost::Heavy } else { Cost::Light };
    RebuildPlan { nodes, waves, total: qymcad_value::count32(graph.order.len()), cost }
}

/// The cost of a node's rebuild: the cost its own operation declares.
fn node_cost(view: DocView<'_>, id: Id<Node>) -> Cost {
    match view.node(id) {
        Some(node) => FeatureOp::Change(Box::new(ChangeFeature { node: id, spec: node.kind.clone() })).cost(),
        None => Cost::Light,
    }
}
