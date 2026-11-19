//! The runner: starts jobs on the budget (or in place), lands their results once per frame, stops them, and waits for
//! all of them at the end. The one job owned here: run anything off the window's thread.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::time::{Duration, Instant};

use qymcad_phrase::Phrase;
use qymcad_threads::{Taken, ThreadBudget, Ticket};

use crate::watch::Pulse;
use crate::{Advance, JobId, JobKind, JobSpec, JobWatch, Presence, StopState, Stoppable};

/// How a job ended by itself.
#[derive(Debug, PartialEq)]
pub enum JobEnd<T> {
    /// It finished with this output. A refusal of the work is a value of `T`: the owner's output type carries it.
    Finished(T),
    /// It heard its stop and ended without an output.
    Stopped,
}

/// One work done off the window's thread.
pub trait Job<T>: Send {
    /// Do the work, listening to `watch.stop` between steps and writing `watch.progress`.
    fn run(self: Box<Self>, watch: &JobWatch<'_>) -> JobEnd<T>;
}

impl<T, F> Job<T> for F
where
    F: for<'a> FnOnce(&JobWatch<'a>) -> JobEnd<T> + Send,
{
    fn run(self: Box<Self>, watch: &JobWatch<'_>) -> JobEnd<T> {
        (*self)(watch)
    }
}

/// A job that ended without an output.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Unfinished {
    /// It heard its stop.
    Stopped {
        /// Its kind.
        kind: JobKind,
    },
    /// Its work unwound. A kernel job's lock was released by the unwind; the owner treats the kernel state as unknown.
    Panicked {
        /// Its kind.
        kind: JobKind,
    },
    /// It never ran: the pool closed before a worker took it.
    NotRun {
        /// Its kind.
        kind: JobKind,
    },
}

/// What a landed job came to.
#[derive(Debug, PartialEq)]
pub enum JobDone<T> {
    /// It finished with an output.
    Finished {
        /// Its kind.
        kind: JobKind,
        /// The output.
        output: T,
    },
    /// It ended without one.
    Unfinished(Unfinished),
}

/// One landed job.
#[derive(Debug, PartialEq)]
pub struct Landed<T> {
    /// The id [`JobRunner::spawn`] gave.
    pub id: JobId,
    /// What it came to.
    pub done: JobDone<T>,
}

/// Where jobs run.
#[derive(Clone)]
pub enum RunMode {
    /// On the workers of the one thread budget: the live window.
    Threads {
        /// The budget.
        budget: ThreadBudget,
    },
    /// In place, when started: headless checks run the same job on their own thread and land it at the next poll.
    Inline,
}

/// A running job as the window shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct RunningView {
    /// Its id.
    pub id: JobId,
    /// Its kind.
    pub kind: JobKind,
    /// What its card or sign says.
    pub label: Phrase,
    /// How it shows.
    pub presence: Presence,
    /// Whether it may be stopped.
    pub stoppable: Stoppable,
    /// How far it has got.
    pub progress: Advance,
    /// Whether a stop was asked.
    pub stop: StopState,
    /// When it was started: a long job shows how long it has gone, so a wait does not look like a hang; the rebuild
    /// sign is not painted before it has run 300 ms.
    pub started: Instant,
}

/// Why a stop was not asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StopRefused {
    /// The job is all or nothing.
    NotStoppable {
        /// Its kind.
        kind: JobKind,
    },
    /// No job of that id is running: it landed already, or was never started here.
    NotRunning,
}

/// What [`JobRunner::wait_all`] does with jobs that may be stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ending {
    /// Ask every stoppable job to stop, then wait for every job: the end of the program.
    StopWhatMayStop,
    /// Wait for every job to finish its work.
    LetAllFinish,
}

/// What the end of the waiting found.
#[derive(Debug, PartialEq)]
pub struct WaitAll<T> {
    /// What landed while waiting, the owner still acts on it (a save that ended marks the document saved).
    pub landed: Vec<Landed<T>>,
    /// What was still running when the time ran out; empty when every job ended.
    pub left: Vec<RunningView>,
}

/// A job started and not yet landed.
struct RunningJob<T> {
    id: JobId,
    spec: JobSpec,
    pulse: Arc<Pulse>,
    started: Instant,
    ticket: Ticket<JobEnd<T>>,
}

impl<T> RunningJob<T> {
    fn view(&self) -> RunningView {
        RunningView {
            id: self.id,
            kind: self.spec.kind,
            label: self.spec.label.clone(),
            presence: self.spec.presence,
            stoppable: self.spec.stoppable,
            progress: self.pulse.advance(),
            stop: self.pulse.stop_state(),
            started: self.started,
        }
    }
}

/// THE job runner. Owned by the session; polled once per frame; no globals.
pub struct JobRunner<T> {
    mode: RunMode,
    next: JobId,
    running: Vec<RunningJob<T>>,
    ready: Vec<Landed<T>>,
}

impl<T: Send + 'static> JobRunner<T> {
    /// A runner with nothing running.
    #[must_use]
    pub fn new(mode: RunMode) -> JobRunner<T> {
        JobRunner { mode, next: JobId::FIRST, running: Vec::new(), ready: Vec::new() }
    }

    /// Run the jobs started from now on in `mode`: the budget of the program changed (its pool was started again with
    /// another size, or started at all). A job running keeps the thread it has and lands as before.
    pub fn run_on(&mut self, mode: RunMode) {
        self.mode = mode;
    }

    /// Where the jobs started from now on run.
    #[must_use]
    pub fn mode(&self) -> &RunMode {
        &self.mode
    }

    /// Start `job`. On threads it is queued on the budget and lands by [`JobRunner::landed`]; inline it runs now, and
    /// lands at the next poll. Its unwind is caught either way.
    pub fn spawn(&mut self, spec: JobSpec, job: Box<dyn Job<T>>) -> JobId {
        let id = self.next;
        self.next = id.next();
        let pulse = Arc::new(Pulse::new());
        match &self.mode {
            RunMode::Threads { budget } => {
                let panel = Arc::clone(&pulse);
                let ticket = budget.run(move || job.run(&panel.watch()));
                self.running.push(RunningJob { id, spec, pulse, started: Instant::now(), ticket });
            }
            RunMode::Inline => {
                let kind = spec.kind;
                let done = match catch_unwind(AssertUnwindSafe(|| job.run(&pulse.watch()))) {
                    Ok(end) => done_of(kind, end),
                    Err(_) => JobDone::Unfinished(Unfinished::Panicked { kind }),
                };
                self.ready.push(Landed { id, done });
            }
        }
        id
    }

    /// Every job that ended since the last poll, in the order they were started. Called once per frame.
    pub fn landed(&mut self) -> Vec<Landed<T>> {
        let mut out = std::mem::take(&mut self.ready);
        let mut still = Vec::with_capacity(self.running.len());
        for mut job in std::mem::take(&mut self.running) {
            match land(&mut job) {
                Some(done) => out.push(Landed { id: job.id, done }),
                None => still.push(job),
            }
        }
        self.running = still;
        out
    }

    /// Ask the job `id` to stop; it ends at its next step and lands as stopped (or with its output, when it finished
    /// first).
    ///
    /// # Errors
    ///
    /// [`StopRefused::NotStoppable`] for an all-or-nothing job; [`StopRefused::NotRunning`] for an id not running.
    pub fn stop(&mut self, id: JobId) -> Result<(), StopRefused> {
        let job = self.running.iter().find(|job| job.id == id).ok_or(StopRefused::NotRunning)?;
        match job.spec.stoppable {
            Stoppable::Yes => {
                job.pulse.ask_stop();
                Ok(())
            }
            Stoppable::No => Err(StopRefused::NotStoppable { kind: job.spec.kind }),
        }
    }

    /// The jobs running now, in the order they were started.
    #[must_use]
    pub fn running(&self) -> Vec<RunningView> {
        self.running.iter().map(RunningJob::view).collect()
    }

    /// THE END OF THE JOB `id`, waited for at most `within` on its ticket, taken out of the runner: `None` when it still
    /// runs then, or when no job of that id is running or landed here. Where there is no later frame to poll at - the end
    /// of the program, a check standing in for the frames. The other jobs are left to land at the next poll.
    pub fn wait(&mut self, id: JobId, within: Duration) -> Option<JobDone<T>> {
        if let Some(at) = self.ready.iter().position(|landed| landed.id == id) {
            return Some(self.ready.remove(at).done);
        }
        let at = self.running.iter().position(|job| job.id == id)?;
        let job = &mut self.running[at];
        let done = settle(job.spec.kind, job.ticket.wait(within))?;
        self.running.remove(at);
        Some(done)
    }

    /// Wait for every job of every kind, at most `within` in all; by `ending`, stoppable ones are asked to stop first.
    /// Called at the end of the program before the pool closes, so no thread is left inside the kernel.
    pub fn wait_all(&mut self, within: Duration, ending: Ending) -> WaitAll<T> {
        if ending == Ending::StopWhatMayStop {
            for job in self.running.iter().filter(|job| job.spec.stoppable == Stoppable::Yes) {
                job.pulse.ask_stop();
            }
        }
        let until = Instant::now() + within;
        let mut landed = std::mem::take(&mut self.ready);
        let mut still = Vec::new();
        for mut job in std::mem::take(&mut self.running) {
            let left = until.saturating_duration_since(Instant::now());
            match settle(job.spec.kind, job.ticket.wait(left)) {
                Some(done) => landed.push(Landed { id: job.id, done }),
                None => still.push(job),
            }
        }
        self.running = still;
        WaitAll { landed, left: self.running() }
    }
}

/// The landed result of a running job, if it ended.
fn land<T>(job: &mut RunningJob<T>) -> Option<JobDone<T>> {
    settle(job.spec.kind, job.ticket.try_take())
}

/// What a ticket's answer means for a job of `kind`: `None` while it runs.
fn settle<T>(kind: JobKind, taken: Taken<JobEnd<T>>) -> Option<JobDone<T>> {
    match taken {
        Taken::Pending => None,
        Taken::Done(end) => Some(done_of(kind, end)),
        Taken::Panicked => Some(JobDone::Unfinished(Unfinished::Panicked { kind })),
        // A ticket answered and taken is never polled again: the job leaves the running list as it lands.
        Taken::Dropped | Taken::Gone => Some(JobDone::Unfinished(Unfinished::NotRun { kind })),
    }
}

/// A job's own end as a landed result.
fn done_of<T>(kind: JobKind, end: JobEnd<T>) -> JobDone<T> {
    match end {
        JobEnd::Finished(output) => JobDone::Finished { kind, output },
        JobEnd::Stopped => JobDone::Unfinished(Unfinished::Stopped { kind }),
    }
}
