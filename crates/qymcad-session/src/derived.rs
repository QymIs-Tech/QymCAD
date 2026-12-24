//! The seat of the values the add-ons derive off the window's thread: the path of an operation laid for the view, the
//! run of a setup simulated ([`qymcad_ops::DerivedFacts::derived`]). The one job owned here: a value asked through the
//! facts is noted as wanted under its key, computed by a job of the one job runner the next tick starts - a frame
//! never computes it - and answered from what landed, kept as it is asked to be ([`Keeps`]).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use qymcad_jobs::{Job, JobEnd, JobId, JobKind, JobSpec, JobWatch, Stoppable};
use qymcad_ops::{Derive, DeriveAsk, DerivedAnswer, Keeps};
use qymcad_phrase::{Phrase, key};

use crate::output::JobOut;
use crate::seat::{Asked, JobOf, JobSeat, quiet_spec};

/// How long a value kept while it is asked ([`Keeps::WhileAsked`]) stands computed with nobody asking for it. A
/// request asks for it at every frame until it is carried out, so ten seconds outlast any frame between two askings.
const UNASKED: Duration = Duration::from_secs(10);

/// When a value kept while it is asked was asked last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LastAsked {
    /// Since the last tick, or its job still runs.
    Now,
    /// Not since the tick of this moment.
    Before(Instant),
}

/// The values asked, by their key.
#[derive(Default)]
pub(crate) struct DerivedSeat {
    seat: JobSeat<u128, Arc<dyn Derive>, DerivedAnswer>,
    /// The key asked last under each name of [`Keeps::Last`] and each name and subject of [`Keeps::LastOf`].
    last: BTreeMap<LastUnder, u128>,
    /// The keys asked kept for the document ([`Keeps::Document`]): a key asked so is never forgotten, though it was
    /// asked kept last under a name too - the path of a draft of a tool is the path at rest of its operation once
    /// applied, under one key.
    documents: BTreeSet<u128>,
    /// The keys kept while they are asked ([`Keeps::WhileAsked`]).
    while_asked: BTreeMap<u128, LastAsked>,
}

/// What the key asked last is kept under: a name alone, or a name and a subject.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct LastUnder {
    name: &'static str,
    of: Option<u128>,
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
        self.keep(ask.key, ask.keeps);
        let asked = self.seat.answer(ask.key, ask.make);
        self.given(ask.key, ask.keeps, asked)
    }

    /// The answer of `key` asked before, kept from now on as `keeps` says; `None` for a key never asked, of which
    /// nothing is noted.
    pub(crate) fn known(&mut self, key: u128, keeps: Keeps) -> Option<DerivedAnswer> {
        let asked = self.seat.known(&key)?;
        self.keep(key, keeps);
        Some(self.given(key, keeps, asked))
    }

    /// `key` kept as `keeps` says: the one kept before it under the same name is forgotten, unless it is kept under
    /// another name or subject too - the stock a draft of a tool finds is the one its operation finds once applied.
    fn keep(&mut self, key: u128, keeps: Keeps) {
        let under = match keeps {
            Keeps::Last(name) => LastUnder { name, of: None },
            Keeps::LastOf(last) => LastUnder { name: last.name, of: Some(last.of) },
            Keeps::Document => {
                let _new = self.documents.insert(key);
                return;
            }
            Keeps::Once => return,
            Keeps::WhileAsked => {
                let _before = self.while_asked.insert(key, LastAsked::Now);
                return;
            }
        };
        let Some(was) = self.last.insert(under, key).filter(|was| *was != key) else { return };
        if !self.while_asked.contains_key(&was) && !self.is_held(was) {
            self.seat.forget(&was);
        }
    }

    /// Whether `key` is kept for the document, or as the last of a name.
    fn is_held(&self, key: u128) -> bool {
        self.documents.contains(&key) || self.last.values().any(|held| *held == key)
    }

    /// THE VALUES KEPT WHILE THEY ARE ASKED and computed, asked by nobody for [`UNASKED`] at the tick of `now`, let go.
    /// One whose job still runs is not: a person waiting for it may have a window that draws no frame meanwhile.
    pub(crate) fn let_go_unasked(&mut self, now: Instant) {
        let mut unasked = Vec::new();
        for (key, asked) in &mut self.while_asked {
            match (self.seat.known(key), *asked) {
                (Some(Asked::Waiting), _) => *asked = LastAsked::Now,
                (Some(Asked::Landed(_)), LastAsked::Now) => *asked = LastAsked::Before(now),
                (Some(Asked::Landed(_)), LastAsked::Before(since)) => {
                    if now.saturating_duration_since(since) >= UNASKED {
                        unasked.push(*key);
                    }
                }
                // let go as its job failed
                (None, _) => unasked.push(*key),
            }
        }
        for key in unasked {
            self.while_asked.remove(&key);
            if !self.is_held(key) {
                self.seat.forget(&key);
            }
        }
    }

    /// What `asked` of `key` is told as: a value kept once is let go as it is given.
    fn given(&mut self, key: u128, keeps: Keeps, asked: Asked<DerivedAnswer>) -> DerivedAnswer {
        match asked {
            Asked::Landed(answer) => {
                if keeps == Keeps::Once && matches!(answer, DerivedAnswer::Ready(_)) {
                    self.seat.forget(&key);
                }
                answer
            }
            Asked::Waiting => DerivedAnswer::Waiting,
        }
    }

    /// The values wanted and not started, each taken as running: what the tick starts. `start` hands back the id of the
    /// job it started.
    pub(crate) fn start_wanted(&mut self, start: &mut dyn FnMut(Box<dyn Job<JobOut>>) -> JobId) {
        self.seat.start_wanted(&mut |make| derive_job(Arc::clone(make)), start);
    }

    /// The jobs whose values were let go since this was asked last: what the tick stops.
    pub(crate) fn take_forgotten(&mut self) -> Vec<JobId> {
        self.seat.take_forgotten()
    }

    /// Whether a value waits to be started.
    pub(crate) fn wants_any(&self) -> bool {
        self.seat.wants_any()
    }

    /// A value landed as the job `id`; [`JobOf::Other`] when no value of the seat runs as that job.
    pub(crate) fn landed(&mut self, id: JobId, landed: DerivedLanded) -> JobOf {
        qymcad_math::work::handed_over(landed.work);
        self.seat.settle(id, landed.answer)
    }

    /// The job `id` ended without an answer; [`JobOf::Other`] when no value of the seat runs as that job.
    pub(crate) fn ended(&mut self, id: JobId) -> JobOf {
        self.seat.settle(id, DerivedAnswer::Unfinished)
    }

    /// The value of `key` let go where its job refused it or ended with nothing: asked again, it is computed anew.
    pub(crate) fn forget_failed(&mut self, key: u128) {
        self.seat.forget_lost(&key, |answer| match answer {
            DerivedAnswer::Refused(_) | DerivedAnswer::Unfinished => true,
            DerivedAnswer::Ready(_) | DerivedAnswer::Waiting => false,
        });
    }
}

/// The spec of a derivation: quiet, and stopped once its value is let go: what it computes knows no document, so an
/// edit made meanwhile asks another key and waits for nothing of this one, and nobody reads what this one gives.
pub(crate) fn derive_spec() -> JobSpec {
    quiet_spec(JobKind::Question, Phrase::new(key!("session-derive-running")), Stoppable::Yes)
}

/// The job computing `make`, counted as [`qymcad_math::work::WorkKind::Derived`] on the thread that computes it; one
/// let go before it started computes nothing.
fn derive_job(make: Arc<dyn Derive>) -> Box<dyn Job<JobOut>> {
    Box::new(move |watch: &JobWatch<'_>| {
        if watch.stop.asked() {
            return JobEnd::Stopped;
        }
        let qymcad_math::work::Counted { answer, work } = qymcad_math::work::counted(|| {
            qymcad_math::work::did(qymcad_math::work::WorkKind::Derived, 1);
            match make.derive(watch.stop) {
                Ok(value) => DerivedAnswer::Ready(value),
                Err(refused) => DerivedAnswer::Refused(refused),
            }
        });
        JobEnd::Finished(JobOut::Derived(DerivedLanded { answer, work }))
    })
}
