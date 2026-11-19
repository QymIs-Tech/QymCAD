//! Changing the document through `doc-ops`, the document-write grant. The one job owned here: a step of several
//! requests that lands whole or not at all.
//!
//! Every change goes through the program's one edit door, as a person's click does: the operation's own check, its
//! write, the commit. A step is one undo step, named by the plugin's phrase inside the host's `From <plugin>: ...`.
//! Calling any function here imports `doc-ops`; a plugin that never does cannot change the document.

use crate::View;
use crate::wit::qymcad::plugin::doc_ops as door;
use crate::wit::qymcad::plugin::requests::{Applied, OpRequest};
use crate::wit::qymcad::plugin::types::{Phrase, Refusal, ValueInput, ValueKey};

pub use door::{Step, StepDone};

/// Why `request` may not run against the head as it stands, or `None` when it may: the check a field asks on every
/// keystroke and Apply asks before writing.
#[must_use]
pub fn check(request: &OpRequest) -> Option<Refusal> {
    door::check(request)
}

/// Why `input` may not be the value under `key`, or `None` when it may.
#[must_use]
pub fn check_value(key: ValueKey, input: &ValueInput) -> Option<Refusal> {
    door::check_value(key, input)
}

/// Runs one request as one undo step named `name`.
///
/// # Errors
///
/// The refusal of the request's check or of the commit; nothing is written.
pub fn run(name: &Phrase, request: &OpRequest) -> Result<StepDone, Refusal> {
    door::run(name, request)
}

/// The requests `fill` submits, landed together as one undo step named `name`: each submit lands in the step's
/// draft and answers the ids it made for the next ([`Submit::submit`]); the step is finished when `fill` returns
/// `Ok`. When `fill` returns a refusal, the step is dropped unfinished and nothing of it reaches the document.
///
/// # Errors
///
/// The refusal of `begin` (another step of the plugin is open), the first refusal `fill` returns, or the refusal of
/// the commit (its audit; the person changed the document meanwhile: cause `moved`; the step outlived its deadline:
/// cause `gone`).
pub fn in_one_step(name: &Phrase, fill: impl FnOnce(&Submit) -> Result<(), Refusal>) -> Result<StepDone, Refusal> {
    let submit = Submit { step: door::begin(name)? };
    fill(&submit)?;
    Step::finish(submit.step)
}

/// An open step, lent to the closure of [`in_one_step`]: it can land requests and read the draft, never finish or
/// keep the step.
pub struct Submit {
    step: Step,
}

impl Submit {
    /// Lands one request in the draft and answers what it made and removed.
    ///
    /// # Errors
    ///
    /// The request's refusal; the draft is as it was before the call.
    pub fn submit(&self, request: &OpRequest) -> Result<Applied, Refusal> {
        self.step.submit(request)
    }

    /// The draft as it stands, for reading what the earlier submits made.
    #[must_use]
    pub fn view(&self) -> View {
        self.step.view()
    }
}
