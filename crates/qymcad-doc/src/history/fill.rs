//! What the rebuild of the head found written into the head without a step of its own. See [`History::fill`].

use super::{DocState, History, OpName, Refusal, RunBody, Scope, Settle, draft};

impl History {
    /// WRITES INTO THE HEAD WHAT ITS REBUILD FOUND, WITHOUT A STEP: the name a body gets when it is first built is
    /// known only once the rebuild has made it, and it belongs to the step that made the body. The head becomes a new
    /// revision holding the write; the step on top whose revision the head was carries the write, so redo brings it
    /// back and undo takes it back with the step. Nothing is written while a gesture is open (the write lands on the
    /// head the gesture finishes) or when the body writes nothing new: `None`. Else the new head.
    ///
    /// # Errors
    ///
    /// The [`Refusal`] of the body or of the settle: the head and the steps are then as they were.
    pub fn fill(
        &mut self,
        name: OpName,
        settle: &dyn Settle,
        body: &mut RunBody<'_, ()>,
    ) -> Result<Option<DocState>, Refusal> {
        if self.gesture.is_some() {
            return Ok(None);
        }
        let base = self.head.clone();
        let done = draft(&mut self.ids, &base, name, settle, body)?;
        let Some(state) = self.commit(&base, done.drafted, settle)? else { return Ok(None) };
        if let Some(step) = self.undo.back_mut().filter(|step| step.after.key == base.key) {
            step.after = state.clone();
        }
        // a sketch entered on the revision written into is entered on what it holds now: left untouched it makes no step
        if let Scope::Sketch(open) = &mut self.scope
            && open.entry.key == base.key
        {
            open.entry = state.clone();
        }
        self.head = state.clone();
        Ok(Some(state))
    }
}
