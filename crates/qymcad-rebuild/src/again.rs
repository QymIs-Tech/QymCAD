//! The one job owned here is "a body that IS the body of another": an instance of a part of one body, a copy of a
//! pattern of components, a node switched off or refused that passes its source through. Its exact shape is held by the
//! session under a second key ([`KernelSession::hold_again`]) and its derived body shares the mesh, the lines, the
//! names, the kinds and the colours of its source: nothing is copied, checked or tessellated, whatever number of times
//! a part stands.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use qymcad_doc::{Id, Node};
use qymcad_kernel_port::{BodyBlob, BodyBlobs, BodyKey as KernelKey, HeldAgain, KernelSession, NamedAfter};

use crate::chain::pass_through;
use crate::ctx::kernel_refusal;
use crate::derived::ShapesNow;
use crate::pass::Pass;
use crate::{BodyDerived, BodyKey, NodeOutcome, RebuildRefusal, ShapeHeld};

/// A body to stand a second time.
#[derive(Clone, Copy)]
pub(crate) struct Again {
    /// The body it is.
    pub(crate) from: BodyKey,
    /// The key it stands under too.
    pub(crate) into: BodyKey,
}

impl Pass<'_> {
    /// THE BODY `again.from` STANDING UNDER `again.into` TOO, the source of node `again.into.node`: its exact shape
    /// held under both keys, everything derived of it but its boxes shared; owned and consumed as its source is until
    /// the caller says otherwise. A body with no exact shape in the session (a bare mesh, a shape left in the file)
    /// stands with none, as its source does.
    pub(crate) fn stand_again(
        &self,
        again: Again,
        kernel: &mut dyn KernelSession,
    ) -> Result<BodyDerived, qymcad_doc::Refusal> {
        let node = again.into.node;
        let body = self
            .bodies
            .get(&again.from)
            .ok_or_else(|| RebuildRefusal::InputNotBuilt { maker: again.from.node }.of_node(again.from.node))?;
        let shape = match body.shape {
            ShapeHeld::InKernel => {
                let held = HeldAgain {
                    body: again.into.kernel().map_err(|r| r.of_node(node))?,
                    of: again.from.kernel().map_err(|r| r.of_node(node))?,
                };
                kernel.hold_again(held).map_err(|refusal| kernel_refusal(refusal, node))?;
                ShapeHeld::InKernel
            }
            ShapeHeld::BlobOnly | ShapeHeld::None => ShapeHeld::None,
        };
        Ok(BodyDerived { shape, consumed_by: None, boxes: crate::derived::BoxMemo::default(), ..body.clone() })
    }

    /// THE BODY A NODE PASSES THROUGH: its first consumed body, built in this pass. `None` for a node that consumes no
    /// body or whose source is not built.
    pub(crate) fn passed_through(&self, id: Id<Node>) -> Option<BodyKey> {
        self.graph.chain.link_of(id).and_then(pass_through).filter(|source| self.bodies.contains_key(source))
    }

    /// NODE `node` STANDS WITH THE BODY `source` AS ITS ONE BODY ([`Pass::stand_again`]), settled as `outcome`.
    ///
    /// # Errors
    ///
    /// The refusal of the session; nothing is settled then.
    pub(crate) fn settle_as(
        &mut self,
        node: &Node,
        stands: StandsAs,
        kernel: &mut dyn KernelSession,
    ) -> Result<(), qymcad_doc::Refusal> {
        let own = BodyKey::own(node.id);
        let body = self.stand_again(Again { from: stands.source, into: own }, kernel)?;
        // the names it carries are alive again: a node of its own that was switched off had them give way to others
        let live = crate::land::live_names(&body.built);
        Arc::make_mut(&mut self.names)
            .land(&NamedAfter::default(), &live)
            .map_err(|clash| RebuildRefusal::NameClash(clash).of_node(node.id))?;
        let pieces = crate::build::whole_piece(&body.built);
        self.bodies.insert(own, BodyDerived { owner: node.part, ..body });
        self.let_go(node.id, &BTreeSet::from([own]), kernel);
        self.settle(node.id, stands.outcome, stands.found);
        if let Some(settled) = self.nodes.get_mut(&node.id) {
            settled.outputs = vec![own];
            settled.pieces = pieces;
        }
        Ok(())
    }

    /// The bodies node `id` had after its last run and has no more, let go of by the session and by the pass; `outputs`
    /// are the ones it has now.
    pub(crate) fn let_go(&mut self, id: Id<Node>, outputs: &BTreeSet<BodyKey>, kernel: &mut dyn KernelSession) {
        let had: Vec<BodyKey> = self.memo.node(id).map(|n| n.outputs.clone()).unwrap_or_default();
        for gone in had.into_iter().filter(|k| !outputs.contains(k)) {
            if let Ok(key) = gone.kernel() {
                kernel.drop_body(key);
            }
            self.bodies.remove(&gone);
        }
    }
}

/// The body a node stands as, and how it is settled.
pub(crate) struct StandsAs {
    /// The body it is.
    pub(crate) source: BodyKey,
    /// The state of the node.
    pub(crate) outcome: NodeOutcome,
    /// The names its references were carried onto.
    pub(crate) found: Vec<crate::Found>,
}

/// A body to load from its blob before a run; no blob where none is kept of it.
#[derive(Clone, Debug)]
pub(crate) struct Load {
    /// The body.
    pub(crate) body: BodyKey,
    /// Its blob.
    pub(crate) blob: Option<BodyBlob>,
}

impl Load {
    /// `body` with its blob of `blobs`.
    pub(crate) fn of(body: BodyKey, blobs: &BTreeMap<KernelKey, BodyBlob>) -> Load {
        Load { body, blob: body.kernel().ok().and_then(|key| blobs.get(&key).cloned()) }
    }
}

/// THE BLOBS OF `loads` LOADED INTO THE SESSION, each on its own so one damaged blob does not keep the others out; a
/// body with no blob, or whose blob does not load, holds no shape and has its node built again. A shape shared by
/// several bodies is read once and held again for the rest.
pub(crate) fn load(kernel: &mut dyn KernelSession, loads: impl IntoIterator<Item = Load>) -> ShapesNow {
    let mut shapes = ShapesNow::default();
    // the body each shape read is held under, by the bytes the blobs share
    let mut read: HashMap<*const u8, KernelKey> = HashMap::new();
    for Load { body, blob } in loads {
        let held = blob.is_some_and(|blob| {
            let (into, bytes) = (blob.body, blob.shape.bytes().as_ptr());
            if let Some(of) = read.get(&bytes) {
                return kernel.hold_again(HeldAgain { body: into, of: *of }).is_ok();
            }
            let loaded = kernel.load_bodies(&BodyBlobs { blobs: vec![blob] }).is_ok();
            if loaded {
                read.insert(bytes, into);
            }
            loaded
        });
        let _new = if held { &mut shapes.held } else { &mut shapes.lost }.insert(body);
    }
    shapes
}
