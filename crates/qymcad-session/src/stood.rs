//! THE CONTEXT A STEP STOOD IN: the component worked in when a step of the document was laid, and the one worked in
//! when undo took it back, so undo and redo put back the context that stood with the revision they bring back, as the
//! released step kept the context in the state it put again (`doc_touched_without_undo`: "a redo of New part is taken
//! from this baseline, and one left in the assembly put the part back with the window outside it"). Undo of a new part
//! entered as it was made works in the assembly again without a word, and redo enters the part again.
//!
//! The record is kept by the step's id for the life of the document and is not pruned, gone with the document: by the
//! sizes of its types on a 64-bit build, 8 bytes of its key and 48 of its two paths, and 8 more for each component a
//! path holds, besides the nodes of the map. A step with no record (one finished by the history itself, never laid
//! through the session) leaves the context to the trim of [`crate::session::context_kept`] after the move.

use crate::levels::LevelMove;
use qymcad_doc::{ScopeTag, StepId};
use qymcad_ops::ContextPath;

use crate::session::{Session, context_kept};

/// The contexts of one step: worked in when it was laid, and when undo took it back.
#[derive(Clone, Debug)]
pub(crate) struct Stood {
    before: ContextPath,
    after: Option<ContextPath>,
}

impl Session {
    /// The step on top of the history, when it was made in the document (not inside a sketch, where the context stays
    /// with the sketch open).
    pub(crate) fn document_step(&self) -> Option<StepId> {
        self.host.history.last_step().filter(|step| step.scope == ScopeTag::Document).map(|step| step.id)
    }

    /// A step just laid on top of the history: the context worked in now is the one it stood in.
    pub(crate) fn stood_laid(&mut self) {
        if let Some(step) = self.document_step() {
            let before = self.host.context.clone();
            self.host.stood.insert(step, Stood { before, after: None });
        }
    }

    /// Undo took `step` back: the context worked in is kept for its redo, and the one it stood in comes back, kept to
    /// what the revision shown holds.
    pub(crate) fn stood_undone(&mut self, step: StepId) {
        let Some(stood) = self.host.stood.get_mut(&step) else { return };
        stood.after = Some(self.host.context.clone());
        let back = stood.before.clone();
        let from = self.host.context.clone();
        self.host.context = context_kept(self.host.history.shown().view(), &back);
        crate::levels::levels_moved(&mut self.host.view, &LevelMove { from: &from, to: &self.host.context });
    }

    /// Redo brought the step on top back, from a context worked in `held`: that context is the one it stands in now,
    /// and the one worked in when it was taken back comes back.
    pub(crate) fn stood_redone(&mut self, held: ContextPath) {
        let Some(step) = self.document_step() else { return };
        let stood = self.host.stood.entry(step).or_insert(Stood { before: held.clone(), after: None });
        stood.before = held;
        if let Some(after) = stood.after.clone() {
            let from = self.host.context.clone();
            self.host.context = context_kept(self.host.history.shown().view(), &after);
            crate::levels::levels_moved(&mut self.host.view, &LevelMove { from: &from, to: &self.host.context });
        }
    }

    /// Take back forgot `step`: the context it stood in comes back, and its record goes.
    pub(crate) fn stood_forgotten(&mut self, step: StepId) {
        if let Some(stood) = self.host.stood.remove(&step) {
            let from = self.host.context.clone();
            self.host.context = context_kept(self.host.history.shown().view(), &stood.before);
            crate::levels::levels_moved(&mut self.host.view, &LevelMove { from: &from, to: &self.host.context });
        }
    }
}
