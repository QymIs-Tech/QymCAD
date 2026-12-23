//! The copies of a pattern of components as bodies of their own. The one job owned here is "the body each copy of a
//! pattern stands for": every copy is a body of the pattern's node, its slot the copy's place among the copies, owned
//! by the copy's component, so the scene, the pick and the export read a copy as they read any body and place it where
//! the copy stands ([`crate::BodyDerived::placed_by`]).
//!
//! The body of a copy is the body the repeated part leaves, its mesh shared and its faces keeping their names, so a
//! face picked on a copy is the face of the part. An exact body is held in the session under the copy's key too, so an
//! export writes the copy's exact shape; a body of a bare mesh is shared as it is.

use std::sync::Arc;

use qymcad_doc::{AnyId, BodySlot, CompPatternRec, CopiesMade, Id, Node};
use qymcad_kernel_port::KernelSession;

use crate::again::Again;
use crate::pass::Pass;
use crate::{BodyDerived, BodyKey, NodeDerived, NodeOutcome, PieceMemo};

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
        let sources: Vec<BodyKey> = keys.into_iter().map(|key| self.stands_in(id, key)).collect();
        let mut outputs = Vec::new();
        // copies that are parts of their own build their bodies by their own features: the pattern only places them
        let clones: &[Id<qymcad_doc::ComponentRec>] = match record.made {
            CopiesMade::Clones => &record.copies,
            CopiesMade::Parts => &[],
        };
        let mut slot = 0_usize;
        for copy in clones {
            for source in &sources {
                let key = BodyKey { node: id, slot: BodySlot { index: qymcad_value::count32(slot) } };
                slot += 1;
                match self.stand_again(Again { from: *source, into: key }, kernel) {
                    Ok(body) => self.bodies.insert(key, BodyDerived { owner: *copy, ..body }),
                    Err(refusal) => {
                        self.fail(id, refusal, Vec::new());
                        return;
                    }
                };
                outputs.push(key);
            }
        }
        self.let_go(id, &outputs.iter().copied().collect(), kernel);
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
}
