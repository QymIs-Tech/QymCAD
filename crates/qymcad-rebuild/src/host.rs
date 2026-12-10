//! The per-document lock on the kernel session. The one job owned here is "who may use the kernel now": a job takes the
//! session for the length of its work ([`KernelHost::with`]); a question from the window never waits for it
//! ([`KernelHost::ask_if_free`]) and gets [`AskAnswer::Busy`] while a job holds it, so the window never blocks on a
//! rebuild. A trial of a tool's preview does not wait either ([`KernelHost::trial_if_free`]): it is asked again once
//! the person pauses, and a trial queued behind a rebuild of seconds would only show a preview of a revision gone. A
//! job that unwinds releases the lock by the guard's drop; the session it leaves is still usable, and the scheduler
//! starts the next run from nothing.

use std::sync::{Arc, Mutex, PoisonError, TryLockError};

use qymcad_kernel_port::{
    Answer, BodyBlobs, BodyKey, BodyOperation, GeomQuality, KernelRefusal, KernelSession, Question, Stop, TrialOutcome,
};

/// The kernel session of one document behind its lock. Cloning it clones the handle, not the session.
#[derive(Clone)]
pub struct KernelHost {
    session: Arc<Mutex<Box<dyn KernelSession>>>,
    /// The quality the session was opened with, read once: a plan asks it without taking the lock.
    quality: GeomQuality,
}

/// What a question asked without waiting got.
#[derive(Clone, Debug)]
pub enum AskAnswer {
    /// The kernel's answer.
    Answer(Answer),
    /// A job holds the session; ask again on a later frame.
    Busy,
    /// The exact shape of a body the question reads is not in the session yet: the document was opened from its
    /// bundle and the shape is loaded from its blob (or its node built again) by the next run of the scheduler
    /// ([`crate::Rebuilder::want`]); ask again once that run lands.
    NotReady,
    /// The kernel refused the question.
    Refused(KernelRefusal),
}

/// What a trial asked without waiting got.
#[derive(Clone, Debug)]
pub enum TrialTry {
    /// The kernel tried the operation: what it would land, or why it refuses.
    Tried(Result<TrialOutcome, KernelRefusal>),
    /// A job holds the session; try again on a later pause.
    Busy,
}

/// What a save of the shapes of bodies asked without waiting got.
#[derive(Clone, Debug)]
pub enum SaveTry {
    /// The kernel saved them: their blobs, or why it could not.
    Saved(Result<BodyBlobs, KernelRefusal>),
    /// A job holds the session - a run that does not hear its stop among them; the shapes are left out.
    Busy,
}

impl KernelHost {
    /// The lock over `session`, the one session of a document.
    #[must_use]
    pub fn new(session: Box<dyn KernelSession>) -> KernelHost {
        let quality = session.quality();
        KernelHost { session: Arc::new(Mutex::new(session)), quality }
    }

    /// How fine the display meshes of the session are.
    #[must_use]
    pub fn quality(&self) -> GeomQuality {
        self.quality
    }

    /// Runs `work` holding the session: for jobs only, which run off the window's thread.
    pub fn with<T>(&self, work: impl FnOnce(&mut dyn KernelSession) -> T) -> T {
        let mut guard = self.session.lock().unwrap_or_else(PoisonError::into_inner);
        work(guard.as_mut())
    }

    /// THE KERNEL SESSION WORKED ON BY `work` WHEN NO JOB HOLDS IT, without waiting: the one door of the trials, the
    /// saves and the questions that never wait on a kernel step.
    fn if_free<T>(&self, work: impl FnOnce(&mut dyn KernelSession) -> T) -> Free<T> {
        let mut guard = match self.session.try_lock() {
            Ok(guard) => guard,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return Free::Busy,
        };
        Free::Done(work(guard.as_mut()))
    }

    /// Tries `op` on copies when no job holds the session, without waiting: nothing lands in the session.
    #[must_use]
    pub fn trial_if_free(&self, op: &BodyOperation, stop: &dyn Stop) -> TrialTry {
        match self.if_free(|session| session.trial(op, stop)) {
            Free::Done(tried) => TrialTry::Tried(tried),
            Free::Busy => TrialTry::Busy,
        }
    }

    /// Saves the shapes of `bodies` when no job holds the session, without waiting: a save never waits on the kernel,
    /// so a kernel step that does not hear the stop of a cancelled run (a rounding the kernel works on without end)
    /// does not hold the file back. Reported behaviour: after a hung rebuild was cancelled, the project never saved.
    #[must_use]
    pub fn save_bodies_if_free(&self, bodies: &[BodyKey]) -> SaveTry {
        match self.if_free(|session| session.save_bodies(bodies)) {
            Free::Done(saved) => SaveTry::Saved(saved),
            Free::Busy => SaveTry::Busy,
        }
    }

    /// Asks `question` when no job holds the session, without waiting.
    #[must_use]
    pub fn ask_if_free(&self, question: &Question) -> AskAnswer {
        match self.if_free(|session| session.ask(question)) {
            Free::Done(Ok(answer)) => AskAnswer::Answer(answer),
            Free::Done(Err(refusal)) => AskAnswer::Refused(refusal),
            Free::Busy => AskAnswer::Busy,
        }
    }
}

impl core::fmt::Debug for KernelHost {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("KernelHost").finish_non_exhaustive()
    }
}

/// What a work asked of the kernel session while it may be held gives ([`KernelHost::if_free`]).
enum Free<T> {
    /// The session was free and the work done.
    Done(T),
    /// A job holds the session.
    Busy,
}
