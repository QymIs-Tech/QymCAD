//! The seat of the values the add-ons derive off the window's thread: the path of an operation laid for the view,
//! later its simulation ([`qymcad_ops::DerivedFacts::derived`]). The one job owned here: a value asked through the
//! facts is noted as wanted under its key, computed by a job of the one job runner the next tick starts - a frame
//! never computes it - and answered from what landed, kept by key for the life of the open document.

use std::sync::Arc;

use qymcad_jobs::{Job, JobEnd, JobId, JobKind, JobSpec, JobWatch, Presence, Stoppable};
use qymcad_ops::{Derive, DeriveAsk, DerivedAnswer};
use qymcad_phrase::{Phrase, key};

use crate::output::JobOut;
use crate::seat::{Asked, JobOf, JobSeat};

/// The values asked, by their key.
#[derive(Default)]
pub(crate) struct DerivedSeat {
    seat: JobSeat<u128, Arc<dyn Derive>, DerivedAnswer>,
}

/// A value landed, with the work its job did on its own thread, counted on the thread it lands on.
pub(crate) struct DerivedLanded {
    answer: DerivedAnswer,
    work: qymcad_math::work::WorkDone,
}

impl std::fmt::Debug for DerivedLanded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DerivedLanded")
    }
}

impl DerivedSeat {
    /// The answer for `ask`: what landed, or that it waits; a key never asked is noted as wanted, what computes it made
    /// then.
    pub(crate) fn answer(&mut self, ask: &DeriveAsk<'_>) -> DerivedAnswer {
        match self.seat.answer(ask.key, ask.make) {
            Asked::Landed(answer) => answer,
            Asked::Waiting => DerivedAnswer::Waiting,
        }
    }

    /// The values wanted and not started, each taken as running: what the tick starts. `start` hands back the id of the
    /// job it started.
    pub(crate) fn start_wanted(&mut self, start: &mut dyn FnMut(Box<dyn Job<JobOut>>) -> JobId) {
        self.seat.start_wanted(&mut |make| derive_job(Arc::clone(make)), start);
    }

    /// Whether a value waits to be started.
    pub(crate) fn wants_any(&self) -> bool {
        self.seat.wants_any()
    }

    /// A value landed as the job `id`; [`JobOf::Other`] when no value of the seat runs as that job.
    pub(crate) fn landed(&mut self, id: JobId, landed: DerivedLanded) -> JobOf {
        qymcad_math::work::took_over(landed.work);
        self.seat.settle(id, landed.answer)
    }

    /// The job `id` ended without an answer; [`JobOf::Other`] when no value of the seat runs as that job.
    pub(crate) fn ended(&mut self, id: JobId) -> JobOf {
        self.seat.settle(id, DerivedAnswer::Unfinished)
    }
}

/// The spec of a derivation: quiet, run to its end (a path is short beside a rebuild and is kept for the document).
pub(crate) fn derive_spec() -> JobSpec {
    JobSpec {
        kind: JobKind::Question,
        presence: Presence::Quiet,
        label: Phrase::new(key!("session-derive-running")),
        stoppable: Stoppable::No,
    }
}

/// The job computing `make`, counted as [`qymcad_math::work::WorkKind::Derived`] on the thread that computes it.
fn derive_job(make: Arc<dyn Derive>) -> Box<dyn Job<JobOut>> {
    Box::new(move |_watch: &JobWatch<'_>| {
        let qymcad_math::work::Counted { answer, work } = qymcad_math::work::counted(|| {
            qymcad_math::work::did(qymcad_math::work::WorkKind::Derived, 1);
            match make.derive() {
                Ok(value) => DerivedAnswer::Ready(value),
                Err(refused) => DerivedAnswer::Refused(refused),
            }
        });
        JobEnd::Finished(JobOut::Derived(DerivedLanded { answer, work }))
    })
}
