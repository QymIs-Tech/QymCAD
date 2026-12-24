//! The one shape of a seat of answers a job of the next tick computes: asked by key from a frame, started by the tick,
//! settled when its job lands or ends, kept by key for the life of the open document or until it is forgotten. The one
//! job owned here: the state of each answer of such a seat - the drawings of copies and the values the add-ons derive
//! keep theirs in it.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_jobs::{Job, JobId, JobKind, JobSpec, Presence, Stoppable};
use qymcad_phrase::Phrase;

use crate::output::JobOut;

/// Whose a job that ended is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum JobOf {
    /// A job of the seat: its answer is settled.
    Seat,
    /// No answer of the seat runs as it.
    Other,
}

/// THE SPEC OF A QUIET JOB, `label` its words: a job of a seat, stopped once nobody waits for its answer, or a write or
/// a removal on the disk, which may not be stopped.
pub(crate) fn quiet_spec(kind: JobKind, label: Phrase, stoppable: Stoppable) -> JobSpec {
    JobSpec { kind, presence: Presence::Quiet, label, stoppable }
}

/// Where one answer stands.
enum Stand<W, A> {
    /// Asked, waiting for the next tick to start it: what its job is made of.
    Wanted(W),
    /// Running as this job.
    Running(JobId),
    /// Running as this job and forgotten: what it gives is dropped when it lands.
    Forgotten(JobId),
    /// Landed.
    Answered(A),
}

/// What a seat answers a frame of one key.
pub(crate) enum Asked<A> {
    /// Landed: the answer.
    Landed(A),
    /// Asked; computed by a job of the next tick, or running now.
    Waiting,
}

/// THE ANSWERS OF A SEAT by their key `K`: each wanted with what its job is made of `W`, then running, then answered
/// `A`.
pub(crate) struct JobSeat<K, W, A> {
    asked: BTreeMap<K, Stand<W, A>>,
    /// The jobs told to stop and not ended yet: what one gives is dropped when it lands.
    stopped: BTreeSet<JobId>,
}

impl<K, W, A> Default for JobSeat<K, W, A> {
    fn default() -> Self {
        JobSeat { asked: BTreeMap::new(), stopped: BTreeSet::new() }
    }
}

impl<K: Ord, W, A: Clone> JobSeat<K, W, A> {
    /// The answer of `key`: what landed, or that it waits; a key never asked is noted as wanted, its job made of what
    /// `want` gives - called only then.
    pub(crate) fn answer(&mut self, key: K, want: impl FnOnce() -> W) -> Asked<A> {
        if let Some(asked) = self.known(&key) {
            return asked;
        }
        self.asked.insert(key, Stand::Wanted(want()));
        Asked::Waiting
    }

    /// The answer of `key` asked before: what landed, or that it waits; `None` for a key never asked, or forgotten.
    pub(crate) fn known(&mut self, key: &K) -> Option<Asked<A>> {
        let stand = self.asked.get_mut(key)?;
        Some(match stand {
            Stand::Answered(answer) => Asked::Landed(answer.clone()),
            Stand::Wanted(_) | Stand::Running(_) => Asked::Waiting,
            // asked again before its job ended: its answer is wanted after all
            Stand::Forgotten(id) => {
                *stand = Stand::Running(*id);
                Asked::Waiting
            }
        })
    }

    /// The answer of `key` forgotten: dropped now, or when its job ends.
    pub(crate) fn forget(&mut self, key: &K) {
        match self.asked.remove_entry(key) {
            Some((key, Stand::Running(id) | Stand::Forgotten(id))) => {
                self.asked.insert(key, Stand::Forgotten(id));
            }
            Some((_, Stand::Wanted(_) | Stand::Answered(_))) | None => {}
        }
    }

    /// The answer of `key` let go where it is one `lost` tells: the next ask starts a job anew.
    pub(crate) fn forget_lost(&mut self, key: &K, lost: impl FnOnce(&A) -> bool) {
        if matches!(self.asked.get(key), Some(Stand::Answered(answer)) if lost(answer)) {
            self.asked.remove(key);
        }
    }

    /// THE JOBS WHOSE ANSWERS WERE FORGOTTEN and not asked again since, for the tick to stop: a key asked after this
    /// is computed anew by a job of its own, whatever the one stopped still gives.
    pub(crate) fn take_forgotten(&mut self) -> Vec<JobId> {
        let mut forgotten = Vec::new();
        self.asked.retain(|_, state| {
            let Stand::Forgotten(id) = state else { return true };
            forgotten.push(*id);
            false
        });
        self.stopped.extend(&forgotten);
        forgotten
    }

    /// The answers wanted and not started, each made a job by `job` and taken as running: what the tick starts.
    /// `start` hands back the id of the job it started.
    pub(crate) fn start_wanted(
        &mut self,
        job: &mut dyn FnMut(&W) -> Box<dyn Job<JobOut>>,
        start: &mut dyn FnMut(Box<dyn Job<JobOut>>) -> JobId,
    ) {
        for state in self.asked.values_mut() {
            let Stand::Wanted(made) = state else { continue };
            *state = Stand::Running(start(job(made)));
        }
    }

    /// Whether an answer waits to be started.
    pub(crate) fn wants_any(&self) -> bool {
        self.asked.values().any(|state| matches!(state, Stand::Wanted(_)))
    }

    /// The answer running as `id` settled as `answer`; [`JobOf::Other`] when no answer of the seat runs as that job.
    pub(crate) fn settle(&mut self, id: JobId, answer: A) -> JobOf {
        if self.stopped.remove(&id) {
            return JobOf::Seat;
        }
        let before = self.asked.len();
        self.asked.retain(|_, state| !matches!(state, Stand::Forgotten(running) if *running == id));
        if self.asked.len() < before {
            return JobOf::Seat;
        }
        let found = self.asked.values_mut().find(|state| matches!(state, Stand::Running(running) if *running == id));
        match found {
            Some(state) => {
                *state = Stand::Answered(answer);
                JobOf::Seat
            }
            None => JobOf::Other,
        }
    }
}
