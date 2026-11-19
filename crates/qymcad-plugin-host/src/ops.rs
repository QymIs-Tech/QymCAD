//! The write grant: a plugin changes the document only through the program's own doors. The one job owned here: a
//! `run` is one request through the edit door, one undo step; a `step` is one gesture of the session holding several
//! requests that land together, with a deadline, and refused with `moved` when the person changed the document while
//! it was open; a hook of a tool or of what a bench shows writes nothing.
//!
//! A step's requests are applied again, whole, on every submit (the gesture's update applies the whole request to the
//! revision the gesture began on), so a refused submit leaves the draft as it was before it, and an aborted step -
//! dropped, past its deadline, the plugin faulted, or still open when the call that opened it returns - leaves
//! nothing. A step lives within one call: the session's gesture is never left open with no plugin call running to
//! finish it.

use std::time::{Duration, Instant};

use qymcad_doc::{AnyId, DocRev, OpName, Refusal};
use qymcad_ops::{Batch, BatchStep, OpRequest, StepDoes};
use qymcad_phrase::{Arg, Phrase, key};
use wasmtime::component::Resource;

use crate::bindings::{wit, wit_ops, wit_req};
use crate::state::{Calling, PluginState};
use crate::view::ViewHandle;
use crate::wire::{RequestMiss, any_out, request_in, value_input_in, value_key_in};
use crate::{CallKind, GestureMove, Landed, RunAsk};

/// A step handed to a plugin: the number of the step it opened.
pub struct StepHandle {
    number: u64,
}

/// The step a plugin holds open.
pub(crate) struct OpenStep {
    /// Which of the plugin's steps it is.
    number: u64,
    /// What the plugin named it.
    name: Phrase,
    /// The requests landed so far, in order.
    requests: Vec<OpRequest>,
    /// The revision the head stands at as the step left it: the head before its first submit, its draft after.
    last: DocRev,
    /// When it was opened.
    opened: Instant,
    /// How long it may stay open.
    deadline: Duration,
    /// What the requests landed so far made and removed.
    landed: Landed,
}

impl OpenStep {
    /// Whether it ran past its deadline.
    fn expired(&self) -> bool {
        self.opened.elapsed() > self.deadline
    }
}

/// The name of a plugin's step on the Edit menu: `From <plugin>: <what the plugin said>`, so the person sees who
/// made it.
fn step_name(plugin: &str, said: Phrase) -> OpName {
    OpName::new(
        Phrase::new(key!("plugin-step-name"))
            .with("plugin", Arg::Text(plugin.to_owned()))
            .with("step", Arg::Phrase(Box::new(said))),
    )
}

/// The request of several landing together, as the gesture applies them again.
fn batch(requests: &[OpRequest]) -> OpRequest {
    match requests {
        [one] => one.clone(),
        many => OpRequest::Batch(Batch {
            steps: many
                .iter()
                .map(|request| BatchStep { at: None, does: StepDoes::Request(request.clone()) })
                .collect(),
        }),
    }
}

/// What landed, as the package writes it.
fn applied_out(landed: &Landed) -> wit_req::Applied {
    wit_req::Applied {
        made: landed.made.iter().map(|id| any_out(*id)).collect(),
        removed: landed.removed.iter().map(|id| any_out(*id)).collect(),
    }
}

impl Landed {
    /// What this landing made and removed past what `before` had.
    fn past(&self, before: &Landed) -> Landed {
        let new = |all: &[AnyId], had: &[AnyId]| all.iter().filter(|id| !had.contains(id)).copied().collect::<Vec<_>>();
        Landed { rev: self.rev, made: new(&self.made, &before.made), removed: new(&self.removed, &before.removed) }
    }
}

impl PluginState {
    /// A refusal of the host about the request as a whole.
    fn refused(&self, cause: wit::RefusalCause, key: qymcad_phrase::Key) -> wit::Refusal {
        self.scope().host_refusal(cause, &Phrase::new(key))
    }

    /// The program's request of a plugin's, or the refusal that says why there is none.
    fn translated(&self, request: &wit_req::OpRequest) -> Result<OpRequest, wit::Refusal> {
        request_in(request).map_err(|miss| match miss {
            RequestMiss::Bad => self.refused(wit::RefusalCause::Inputs, key!("plugin-request-unreadable")),
            RequestMiss::NotCarried => self.refused(wit::RefusalCause::Unsupported, key!("plugin-request-not-carried")),
        })
    }

    /// Why the call running may not write, when it may not: a hook writes nothing.
    fn may_not_write(&self) -> Option<wit::Refusal> {
        match self.calling {
            Calling::Running(CallKind::Hook) => {
                Some(self.refused(wit::RefusalCause::NotGranted, key!("plugin-write-in-hook")))
            }
            Calling::Running(CallKind::Action) | Calling::Start(_) | Calling::Idle => None,
        }
    }

    /// The step a handle names, when it is the one open.
    fn step_of(&self, handle: &Resource<StepHandle>) -> wasmtime::Result<Option<u64>> {
        let number = self.table.get(handle)?.number;
        Ok(self.step.as_ref().filter(|open| open.number == number).map(|open| open.number))
    }

    /// Why the open step may not go on: past its deadline, or the head moved under it. The step is cancelled then.
    fn stale(&mut self) -> Option<wit::Refusal> {
        let open = self.step.as_ref()?;
        let refusal = if open.expired() {
            self.refused(wit::RefusalCause::Gone, key!("plugin-step-expired"))
        } else if self.doors.docs.head().rev() != open.last {
            self.refused(wit::RefusalCause::Moved, key!("plugin-step-moved"))
        } else {
            return None;
        };
        self.abort_step();
        Some(refusal)
    }

    /// Drops the open step, leaving nothing of it in the document: on a drop of its handle, a deadline passed, the
    /// head moved, the plugin faulted, or the call that opened it returned.
    pub(crate) fn abort_step(&mut self) {
        if let Some(open) = self.step.take()
            && !open.requests.is_empty()
        {
            // A cancel of a gesture the person already ended answers nothing: the session holds none then.
            let _ = self.doors.docs.gesture(GestureMove::Cancel);
        }
    }

    fn refusal_out(&self, refusal: &Refusal) -> wit::Refusal {
        self.scope().refusal_out(refusal)
    }
}

impl wit_ops::Host for PluginState {
    fn check(&mut self, request: wit_req::OpRequest) -> wasmtime::Result<Option<wit::Refusal>> {
        Ok(match self.translated(&request) {
            Ok(request) => self.doors.docs.check(&request).map(|refusal| self.refusal_out(&refusal)),
            Err(refusal) => Some(refusal),
        })
    }

    fn check_value(&mut self, key: wit::ValueKey, input: wit::ValueInput) -> wasmtime::Result<Option<wit::Refusal>> {
        let Some(key) = value_key_in(&key) else {
            return Ok(Some(self.refused(wit::RefusalCause::Unsupported, key!("plugin-request-not-carried"))));
        };
        Ok(match value_input_in(&input) {
            Ok(input) => self.doors.docs.check_value(&key, &input).map(|refusal| self.refusal_out(&refusal)),
            Err(error) => Some(self.refusal_out(&qymcad_doc::ValueRefusal::Expr(error).at(key))),
        })
    }

    fn run(
        &mut self,
        name: wit::Phrase,
        request: wit_req::OpRequest,
    ) -> wasmtime::Result<Result<wit_ops::StepDone, wit::Refusal>> {
        if let Some(refusal) = self.may_not_write() {
            return Ok(Err(refusal));
        }
        if self.step.is_some() {
            return Ok(Err(self.refused(wit::RefusalCause::Structure, key!("plugin-step-open"))));
        }
        let request = match self.translated(&request) {
            Ok(request) => request,
            Err(refusal) => return Ok(Err(refusal)),
        };
        let Some(said) = self.scope().phrase(&name) else {
            return Ok(Err(self.refused(wit::RefusalCause::Inputs, key!("plugin-step-name-unreadable"))));
        };
        let ask = RunAsk { name: step_name(&self.plugin().0, said), request };
        Ok(match self.doors.docs.run(ask) {
            Ok(landed) => Ok(wit_ops::StepDone { revision: landed.rev.number(), applied: applied_out(&landed) }),
            Err(refusal) => Err(self.refusal_out(&refusal)),
        })
    }

    fn begin(&mut self, name: wit::Phrase) -> wasmtime::Result<Result<Resource<StepHandle>, wit::Refusal>> {
        if let Some(refusal) = self.may_not_write() {
            return Ok(Err(refusal));
        }
        if self.stale().is_none() && self.step.is_some() {
            return Ok(Err(self.refused(wit::RefusalCause::Structure, key!("plugin-step-open"))));
        }
        let Some(said) = self.scope().phrase(&name) else {
            return Ok(Err(self.refused(wit::RefusalCause::Inputs, key!("plugin-step-name-unreadable"))));
        };
        let number = self.next_step();
        let head = self.doors.docs.head().rev();
        self.step = Some(OpenStep {
            number,
            name: said,
            requests: Vec::new(),
            last: head,
            opened: Instant::now(),
            deadline: self.deadlines.action,
            landed: Landed { rev: head, made: Vec::new(), removed: Vec::new() },
        });
        Ok(Ok(self.table.push(StepHandle { number })?))
    }
}

impl wit_ops::HostStep for PluginState {
    fn submit(
        &mut self,
        handle: Resource<StepHandle>,
        request: wit_req::OpRequest,
    ) -> wasmtime::Result<Result<wit_req::Applied, wit::Refusal>> {
        if let Some(refusal) = self.may_not_write() {
            return Ok(Err(refusal));
        }
        if self.step_of(&handle)?.is_none() {
            return Ok(Err(self.refused(wit::RefusalCause::Gone, key!("plugin-step-gone"))));
        }
        if let Some(refusal) = self.stale() {
            return Ok(Err(refusal));
        }
        let request = match self.translated(&request) {
            Ok(request) => request,
            Err(refusal) => return Ok(Err(refusal)),
        };
        let plugin = self.plugin().0.clone();
        let Some(open) = self.step.as_mut() else {
            return Ok(Err(self.refused(wit::RefusalCause::Gone, key!("plugin-step-gone"))));
        };
        let first = open.requests.is_empty();
        open.requests.push(request);
        let moved = if first {
            GestureMove::Begin(RunAsk { name: step_name(&plugin, open.name.clone()), request: batch(&open.requests) })
        } else {
            GestureMove::Update(batch(&open.requests))
        };
        let answer = self.doors.docs.gesture(moved);
        let Some(open) = self.step.as_mut() else {
            return Ok(Err(self.refused(wit::RefusalCause::Gone, key!("plugin-step-gone"))));
        };
        Ok(match answer {
            Ok(landed) => {
                let new = landed.past(&open.landed);
                open.last = landed.rev;
                open.landed = landed;
                Ok(applied_out(&new))
            }
            Err(refusal) => {
                open.requests.pop();
                if first {
                    // The gesture began and its first request was refused: nothing of it is held.
                    let _ = self.doors.docs.gesture(GestureMove::Cancel);
                }
                Err(self.refusal_out(&refusal))
            }
        })
    }

    fn view(&mut self, handle: Resource<StepHandle>) -> wasmtime::Result<Resource<ViewHandle>> {
        self.table.get(&handle)?;
        let view = ViewHandle::new(self.doors.docs.head(), self.doors.docs.context());
        Ok(self.table.push(view)?)
    }

    fn finish(&mut self, handle: Resource<StepHandle>) -> wasmtime::Result<Result<wit_ops::StepDone, wit::Refusal>> {
        let open = self.step_of(&handle)?;
        self.table.delete(handle)?;
        if let Some(refusal) = self.may_not_write() {
            return Ok(Err(refusal));
        }
        if open.is_none() {
            return Ok(Err(self.refused(wit::RefusalCause::Gone, key!("plugin-step-gone"))));
        }
        if let Some(refusal) = self.stale() {
            return Ok(Err(refusal));
        }
        let Some(open) = self.step.take() else {
            return Ok(Err(self.refused(wit::RefusalCause::Gone, key!("plugin-step-gone"))));
        };
        if open.requests.is_empty() {
            return Ok(Ok(wit_ops::StepDone { revision: open.last.number(), applied: applied_out(&open.landed) }));
        }
        Ok(match self.doors.docs.gesture(GestureMove::Finish) {
            Ok(landed) => Ok(wit_ops::StepDone { revision: landed.rev.number(), applied: applied_out(&open.landed) }),
            Err(refusal) => Err(self.refusal_out(&refusal)),
        })
    }

    fn drop(&mut self, handle: Resource<StepHandle>) -> wasmtime::Result<()> {
        if self.step_of(&handle)?.is_some() {
            self.abort_step();
        }
        self.table.delete(handle)?;
        Ok(())
    }
}
