//! The one job runner of the program.
//!
//! Every work done off the window's thread is a [`Job`]: a rebuild, a load, a save, an autosave, an import, an export,
//! a trial of a command, a recognition preview, the raising of imported solids, an interference check, a question to
//! the kernel. A job is started by [`JobRunner::spawn`] with a [`JobSpec`] (its kind, whether it holds the window as a
//! barrier, its label, whether it may be stopped), runs with a [`JobWatch`] (the stop it listens to and the progress it
//! writes), and lands as a [`JobDone`] in [`JobRunner::landed`], which the owner polls once per frame. A job that
//! unwinds lands as [`Unfinished::Panicked`]; what it borrowed under a lock is released by the unwind.
//!
//! The runner owns no thread. In [`RunMode::Threads`] each job runs on a worker of the one thread budget
//! (`qymcad_threads::ThreadBudget`), and the parallel work inside a job maps through the same budget, so the program
//! never computes on more threads than the settings allow. In [`RunMode::Inline`] the same job runs in place when it
//! is started, which is what a headless check uses: one code path, two places to run it.
//!
//! The runner is generic over the output `T` of its jobs: the owner (the session) names one enum of every output it
//! knows, so this crate depends on no document, rebuild or file type.
//!
//! At the end of the program [`JobRunner::wait_all`] waits for every kind of job, stopping first the ones that may be
//! stopped, and hands back what landed while it waited, so a save that ends during the wait is not lost.
//!
//! No globals and no thread of its own: the runner is an owned value, and threads are started only by the budget.

mod runner;
mod said;
mod spec;
mod watch;

pub use runner::{
    Ending, Job, JobDone, JobEnd, JobRunner, Landed, RunMode, RunningView, StopRefused, Unfinished, WaitAll,
};
pub use spec::{JobId, JobKind, JobSpec, Presence, Stoppable};
pub use watch::{Advance, JobWatch, Progress, StopState};
