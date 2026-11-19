//! The projections laid after a rebuild: a projection made where nothing was derived, or one whose face gained edges,
//! holds edges no curve of it holds yet ([`qymcad_rebuild::SketchDerived::to_lay`]). Once the rebuild of the head
//! lands, each sketch with such edges gets them through [`SketchOp::LayProjections`], one undo step per sketch, run
//! through the edit door after the operation's own check (a refusal is nothing to lay).
//!
//! The lay runs once per head an edit made ([`crate::host::DocHost::lay_for`]), never for a revision undo or redo
//! brought back: the step undone would be laid again as a new step, and the redo it left behind would be lost. Nor
//! does it run for its own step, or while a gesture is open (a run would finish the gesture under the person's hand).

use qymcad_doc::{Id, SketchRec};
use qymcad_ops::{LayProjections, OpDoor, OpRequest, SketchOp};

use crate::session::Session;

impl Session {
    /// Lays the projections the derived data of the head found unlaid, when the head is one a lay may run for.
    pub(crate) fn lay_projections(&mut self) {
        let host = &self.host;
        let head = host.history.head();
        let for_head = host.lay_for == Some(head.rev) && host.derived.for_doc() == Some(head.rev);
        if !for_head || host.history.gesture().is_some() || self.opening() {
            return;
        }
        let sketches: Vec<Id<SketchRec>> = head
            .view()
            .sketches()
            .ids()
            .filter(|sketch| host.derived.sketch(*sketch).is_some_and(|derived| !derived.to_lay.is_empty()))
            .collect();
        for sketch in sketches {
            let request = OpRequest::Sketch(SketchOp::LayProjections(LayProjections { sketch }));
            if self.check(&request).is_some() {
                continue;
            }
            let _laid = self.run(&request);
        }
        // Each lay is a run of the edit door, which marks its own head as one a lay may run for. Cleared, so neither
        // the rebuild of the lays' own head nor another landing for this head lays again.
        self.host.lay_for = None;
    }
}
