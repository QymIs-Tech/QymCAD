//! The control panel of one running job: the stop the window writes and the job reads, the progress the job writes and
//! the window reads. One record for both sides, so the stop and the progress of a job never disagree about which job
//! they belong to.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use qymcad_kernel_port::Stop;

/// How far a job has got, in its own steps (nodes of a rebuild, solids of an import).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Advance {
    /// Steps done.
    pub done: u32,
    /// Steps in all; zero while the job does not know yet.
    pub total: u32,
}

/// Where a job writes how far it has got. Asked at least once per step of a long job.
pub trait Progress: Sync {
    /// The job is now this far.
    fn advanced(&self, at: Advance);
}

/// Whether a stop was asked of a job.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StopState {
    /// Nobody asked.
    NotAsked,
    /// A stop was asked; the job ends at its next step.
    Asked,
}

/// What a running job reads and writes: handed to [`crate::Job::run`]. The stop is the kernel port's, so the job hands
/// it to the kernel's doors as it is.
pub struct JobWatch<'a> {
    /// The stop to listen to between steps.
    pub stop: &'a dyn Stop,
    /// Where to write how far the job has got.
    pub progress: &'a dyn Progress,
}

/// The shared panel of one job.
pub(crate) struct Pulse {
    stop: AtomicBool,
    advance: Mutex<Advance>,
}

impl Pulse {
    /// A panel with no stop asked and no progress.
    pub(crate) fn new() -> Pulse {
        Pulse { stop: AtomicBool::new(false), advance: Mutex::new(Advance::default()) }
    }

    /// Ask the job to stop.
    pub(crate) fn ask_stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }

    /// Whether a stop was asked.
    pub(crate) fn stop_state(&self) -> StopState {
        if self.stop.load(Ordering::SeqCst) { StopState::Asked } else { StopState::NotAsked }
    }

    /// How far the job has got.
    pub(crate) fn advance(&self) -> Advance {
        *self.advance.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The watch a job reads this panel through.
    pub(crate) fn watch(&self) -> JobWatch<'_> {
        JobWatch { stop: self, progress: self }
    }
}

impl Stop for Pulse {
    fn asked(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }
}

impl Progress for Pulse {
    fn advanced(&self, at: Advance) {
        *self.advance.lock().unwrap_or_else(PoisonError::into_inner) = at;
    }
}
