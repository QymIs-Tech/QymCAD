//! The door tools ask without holding the session ([`OpDoor`]): the check of a request against the head it is laid on,
//! with the real derived facts and the trials of the desk, and its preview.
//!
//! The check is the request's own [`qymcad_ops::Operation::refusal`] with the context, the facts and the trials the
//! edit door hands the same request, so a field turns red for exactly what Enter would refuse. A preview of a node is
//! the kernel's trial of it, waiting for the person to stop typing and kept per request
//! ([`crate::probe::DEBOUNCE`]); a gesture shows its pending revision; anything else draws its inputs only.

use std::sync::Arc;

use qymcad_doc::Refusal;
use qymcad_math::work::{WorkKind, did};
use qymcad_ops::{CheckCtx, FeatureOp, OpDoor, OpRequest, Operation, Preview, RefusedPreview, StepDoes, TrialAnswer};

use crate::facts::Facts;
use crate::probe::{Asking, Previewed, Probe, TrialAsk, TrialStands};
use crate::session::Session;

/// Whether the preview of a request is a kernel trial: the requests that make or change a node building a body.
fn tried_by_kernel(request: &OpRequest) -> bool {
    match request {
        OpRequest::Feature(FeatureOp::Create(_) | FeatureOp::Change(_)) => true,
        OpRequest::Feature(
            FeatureOp::NewDatum(_)
            | FeatureOp::ChangeDatum(_)
            | FeatureOp::DatumWhereItStands(_)
            | FeatureOp::MoveBody(_)
            | FeatureOp::PieceToPart(_)
            | FeatureOp::DeleteBody(_)
            | FeatureOp::AcceptFoundByPlace(_)
            | FeatureOp::SetBodyLook(_),
        )
        | OpRequest::Doc(_)
        | OpRequest::Value(_)
        | OpRequest::Sketch(_)
        | OpRequest::Timeline(_)
        | OpRequest::Assembly(_)
        | OpRequest::Land(_)
        | OpRequest::Paste(_) => false,
        OpRequest::Named(named) => tried_by_kernel(&named.request),
        OpRequest::Batch(batch) => batch.steps.iter().any(|step| match &step.does {
            StepDoes::Request(request) => tried_by_kernel(request),
            StepDoes::MadeValue(_) | StepDoes::OnMade(_) | StepDoes::OnMadeBody(_) => false,
        }),
    }
}

impl OpDoor for Session {
    /// The check of a request against the head, the revision it is laid on: an Apply and every step of a gesture lay
    /// it over the head, never over the pending revision of a gesture, which holds the draft itself (a size tried while
    /// typed, checked against the revision holding it, was refused as held already).
    fn check(&self, request: &OpRequest) -> Option<Refusal> {
        did(WorkKind::RequestChecked, 1);
        let host = &self.host;
        let state = host.history.head();
        let facts = Facts::new(Arc::clone(&host.derived), state.clone());
        let probe = Probe {
            desk: &host.trials,
            at: host.stamp(),
            now: self.clock,
            asking: Asking::Remember,
            threads: &self.threads,
            settle: &self.settle,
        };
        request.refusal(&CheckCtx { view: state.view(), context: &host.context, facts: &facts, probe: &probe })
    }

    /// A PREVIEW ASKED AGAIN WHILE ITS TRIAL RUNS IS NOT CHECKED AGAIN: the window asks for it every frame until the
    /// kernel answers, and nothing the check read has changed since it passed - the request, the revisions, the
    /// component worked in. Checked every frame, the request of an extrusion walked every record of the drawing under
    /// it three times a frame.
    fn preview(&self, request: &OpRequest) -> Preview {
        let host = &self.host;
        let asked = || Previewed { request: request.clone(), at: host.stamp(), context: host.context.clone() };
        if host.history.gesture().is_none() && host.trials.stands(&asked, self.clock) == TrialStands::Coming {
            return Preview::Pending;
        }
        if let Some(refusal) = self.check(request) {
            // a refusal the check read from the remembered trial of the kernel keeps the ghost that trial drew: the
            // answer of the preview is the only way the ghost reaches the tool
            // the cause alone is compared: the check places a refusal of the whole node at the node, the trial
            // leaves it whole
            let ask = TrialAsk::of_request(host.history.head().view(), request);
            let done = tried_by_kernel(request)
                .then(|| host.trials.look(&ask, host.stamp(), self.clock, Asking::Only))
                .flatten()
                .filter(|done| matches!(&done.answer, TrialAnswer::Refused(tried) if tried.cause == refusal.cause));
            let ghost = done.as_ref().and_then(|done| done.ghost.clone());
            let legs = done.and_then(|done| done.legs);
            return Preview::Refused(Box::new(RefusedPreview { refusal, ghost, legs }));
        }
        if host.history.gesture().is_some() {
            return Preview::Shown;
        }
        if !tried_by_kernel(request) {
            return Preview::Nothing;
        }
        let ask = TrialAsk::of_request(host.history.head().view(), request);
        match host.trials.look(&ask, host.stamp(), self.clock, Asking::Remember) {
            None => {
                host.trials.passed(asked(), ask);
                Preview::Pending
            }
            Some(done) => match done.answer {
                TrialAnswer::Fits => done.outcome.map_or(Preview::Nothing, Preview::Body),
                TrialAnswer::Refused(refusal) => {
                    Preview::Refused(Box::new(RefusedPreview { refusal, ghost: done.ghost, legs: done.legs }))
                }
                TrialAnswer::Busy | TrialAnswer::NotReady => Preview::Pending,
            },
        }
    }
}
