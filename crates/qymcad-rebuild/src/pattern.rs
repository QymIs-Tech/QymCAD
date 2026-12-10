//! The copies of a pattern of components as bodies of their own. The one job owned here is "the body each copy of a
//! pattern stands for": every copy is a body of the pattern's node, its slot the copy's place among the copies, owned
//! by the copy's component, so the scene, the pick and the export read a copy as they read any body and place it where
//! the copy stands ([`crate::BodyDerived::placed_by`]).
//!
//! The body of a copy is the body the repeated part leaves, its mesh shared and its faces keeping their names, so a
//! face picked on a copy is the face of the part. An exact body is copied in the session under the copy's key, so an
//! export writes the copy's exact shape; a body of a bare mesh is shared as it is.

use std::sync::Arc;

use qymcad_doc::{AnyId, BodySlot, CompPatternRec, CopiesMade, Id, Node};
use qymcad_kernel_port::{
    BodyOperation, ImageNames, Intent, KernelSession, MoveAsk, NameBook, NameLookup, NeverStop, RoleRecipe,
    RoleSources, Work,
};
use qymcad_math::Placement;

use crate::ctx::kernel_refusal;
use crate::pass::Pass;
use crate::{BodyDerived, BodyKey, NodeDerived, NodeOutcome, PieceMemo, ShapeHeld};

impl Pass<'_> {
    /// Derives the copies of the pattern `pattern` held by `node`: one body per copy, or the node red with the reason a
    /// copy could not be made. A pattern of a part with no body yet makes nothing and stands.
    pub(crate) fn pattern_copies(&mut self, node: &Node, pattern: Id<CompPatternRec>, kernel: &mut dyn KernelSession) {
        let id = node.id;
        let Some(record) = self.view().comp_pattern(pattern) else {
            self.fail(id, crate::ctx::gone(AnyId::CompPattern(pattern)), Vec::new());
            return;
        };
        // every body of the part repeated, each copy holding one of each: a copy of a part of several bodies is all of
        // them, slot `place * bodies + k`
        let names = Arc::clone(&self.names);
        let read = self.ctx(&names, id).other_bodies(id);
        let keys = match read {
            Ok(keys) => keys,
            Err(refusal) => {
                self.fail(id, refusal, Vec::new());
                return;
            }
        };
        // a pattern of a part with no body yet makes nothing and stands
        if keys.is_empty() {
            self.settle(id, NodeOutcome::Built, Vec::new());
            return;
        }
        let sources: Vec<Copied> = keys
            .into_iter()
            .filter_map(|key| self.bodies.get(&self.stands_in(id, key)).cloned().map(|body| Copied { key, body }))
            .collect();
        let mut outputs = Vec::new();
        // copies that are parts of their own build their bodies by their own features: the pattern only places them
        let clones: &[Id<qymcad_doc::ComponentRec>] = match record.made {
            CopiesMade::Clones => &record.copies,
            CopiesMade::Parts => &[],
        };
        let mut slot = 0_usize;
        for copy in clones {
            for Copied { key: source, body } in &sources {
                let key = BodyKey { node: id, slot: BodySlot { index: qymcad_value::count32(slot) } };
                slot += 1;
                let shape = match body.shape {
                    ShapeHeld::InKernel => match self.copy_in_kernel(id, CopyOf { from: *source, into: key }, kernel) {
                        Ok(()) => ShapeHeld::InKernel,
                        Err(refusal) => {
                            self.fail(id, refusal, Vec::new());
                            return;
                        }
                    },
                    ShapeHeld::BlobOnly | ShapeHeld::None => ShapeHeld::None,
                };
                self.bodies.insert(key, BodyDerived { owner: *copy, consumed_by: None, shape, ..body.clone() });
                outputs.push(key);
            }
        }
        let had: Vec<BodyKey> = self.memo.node(id).map(|n| n.outputs.clone()).unwrap_or_default();
        for gone in had.into_iter().filter(|k| !outputs.contains(k)) {
            if let Ok(key) = gone.kernel() {
                kernel.drop_body(key);
            }
            self.bodies.remove(&gone);
        }
        self.report.built = self.report.built.saturating_add(1);
        let recipe = self.recipe(id);
        self.nodes.insert(
            id,
            NodeDerived {
                recipe,
                outcome: NodeOutcome::Built,
                notes: Vec::new(),
                outputs,
                resolved: Vec::new(),
                pieces: PieceMemo::default(),
                standing: Vec::new(),
            },
        );
    }

    /// Copies the exact shape of `copy.from` under `copy.into` in the session, its faces keeping their names.
    fn copy_in_kernel(
        &mut self,
        node: Id<Node>,
        copy: CopyOf,
        kernel: &mut dyn KernelSession,
    ) -> Result<(), qymcad_doc::Refusal> {
        let target = copy.into.kernel().map_err(|r| r.of_node(node))?;
        let source = copy.from.kernel().map_err(|r| r.of_node(node))?;
        let lookup: Arc<dyn NameLookup> = self.names.clone();
        let copy = BodyOperation {
            body: target,
            source: Some(source),
            work: Work::Move(MoveAsk {
                by: Placement::IDENTITY,
                names: qymcad_kernel_port::MovedNames::Kept,
                with: Vec::new(),
            }),
            roles: RoleRecipe {
                node: node.key(),
                book: NameBook::new(lookup),
                sources: RoleSources::Image { names: ImageNames::Source },
            },
            intent: Intent::Places,
        };
        let landed = kernel.apply(&copy, &NeverStop).map_err(|refusal| kernel_refusal(refusal, node))?;
        let live = crate::land::live_names(&landed.built);
        Arc::make_mut(&mut self.names)
            .land(&landed.names, &live)
            .map_err(|clash| crate::RebuildRefusal::NameClash(clash).of_node(node))?;
        Ok(())
    }
}

/// A body copied, and the key of its copy.
#[derive(Clone, Copy)]
struct CopyOf {
    from: BodyKey,
    into: BodyKey,
}

/// A body of the derived data under its key.
struct Copied {
    key: BodyKey,
    body: BodyDerived,
}
