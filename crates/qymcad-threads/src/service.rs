//! THE door for a long-lived service thread: the resource watcher, the update check, the signal listener. The one job
//! owned here: start a named thread that waits on the world (a disk, the network, a signal) rather than computes, let
//! its owner ask it to stop, and join it.
//!
//! A service is outside the permits of the budget on purpose: it holds no permit while it waits, and a permit it held
//! for its whole life would take a thread from the rebuild for nothing. What it does when it wakes is small (a hash of a
//! few files, one parsed answer); work worth a thread goes through [`crate::ThreadBudget::map`] or
//! [`crate::ThreadBudget::run`].

use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{Builder, JoinHandle};
use std::time::{Duration, Instant};

use crate::StartRefused;

/// How long a service handle dropped without [`ServiceHandle::stop_and_join`] waits for its body. A body answers a
/// stop within its pace (the watcher looks once a second, the signal listener wakes at once when its source closes);
/// the wait is bounded so a body stuck in a system call cannot hang the end of the program.
const DROPPED_SERVICE_WAIT: Duration = Duration::from_secs(5);

/// The name of a service, given to its thread as `qymcad-<name>` so a debugger and a crash report tell the threads
/// apart. A fixed word of the program, never a person's text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ServiceName(&'static str);

impl ServiceName {
    /// The service called `name`: a short kebab-case word (`resource-watcher`).
    #[must_use]
    pub const fn new(name: &'static str) -> ServiceName {
        ServiceName(name)
    }

    /// The word.
    #[must_use]
    pub const fn get(self) -> &'static str {
        self.0
    }
}

/// Where a service stands, as its handle and its body read it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// The body runs and nobody asked it to stop.
    Running,
    /// The owner asked the body to stop; it has not returned yet.
    StopAsked,
    /// The body returned or unwound.
    Ended,
}

/// The stage of one service, shared by its handle and its thread.
struct Shared {
    stage: Mutex<Stage>,
    changed: Condvar,
}

impl Shared {
    /// The lock. Nothing runs under it but a field write, so a poisoned lock holds a whole stage.
    fn lock(&self) -> MutexGuard<'_, Stage> {
        self.stage.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Move to `stage` unless the body has already ended, and wake everyone waiting.
    fn set(&self, stage: Stage) {
        let mut now = self.lock();
        if *now != Stage::Ended {
            *now = stage;
        }
        drop(now);
        self.changed.notify_all();
    }
}

/// What a body is handed: the stop its owner may ask for. The body polls it between its waits, or waits on it.
pub struct ServiceStop {
    shared: Arc<Shared>,
}

/// How a pause of a body ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paused {
    /// The whole pause went by with no stop asked: the body does its next round.
    Elapsed,
    /// The owner asked the body to stop: it returns.
    StopAsked,
}

impl ServiceStop {
    /// Whether the owner asked the body to stop.
    #[must_use]
    pub fn asked(&self) -> bool {
        *self.shared.lock() != Stage::Running
    }

    /// Wait `pace`, waking at once when a stop is asked: the sleep of a body that does a round every `pace`.
    #[must_use]
    pub fn pause(&self, pace: Duration) -> Paused {
        let until = Instant::now() + pace;
        let mut stage = self.shared.lock();
        loop {
            if *stage != Stage::Running {
                return Paused::StopAsked;
            }
            let left = until.saturating_duration_since(Instant::now());
            if left == Duration::ZERO {
                return Paused::Elapsed;
            }
            let (woken, _) = self.shared.changed.wait_timeout(stage, left).unwrap_or_else(PoisonError::into_inner);
            stage = woken;
        }
    }
}

/// Marks the service ended when the body leaves, by a return or an unwind.
struct EndMark {
    shared: Arc<Shared>,
}

impl Drop for EndMark {
    fn drop(&mut self) {
        *self.shared.lock() = Stage::Ended;
        self.shared.changed.notify_all();
    }
}

/// How the end of a service went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceEnd {
    /// The body returned and its thread was joined.
    Joined,
    /// The body unwound; its thread was joined.
    Unwound,
    /// The time ran out with the body still running; the thread is left to end on its own.
    Left,
}

/// The owner's end of a service: asks its stop and joins its thread. Dropped, it asks the stop and waits a bounded
/// time, so a service never outlives its owner by more than that.
pub struct ServiceHandle {
    name: ServiceName,
    shared: Arc<Shared>,
    thread: Option<JoinHandle<Ended>>,
}

/// What the thread of a service returns to its join.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ended {
    Returned,
    Unwound,
}

/// Start the service `name` running `body` on a thread of its own.
///
/// This and the [`crate::ThreadPool`] are the only two ways a thread starts in the program: the pool's workers and
/// its scoped helpers compute under the permits of the budget; a service waits on the world, holding none. The body
/// polls [`ServiceStop::asked`] or sleeps by [`ServiceStop::pause`] and returns when a stop is asked; a body blocked
/// in a call of its own (a signal source, a network read) is woken by its owner closing that source before the stop.
/// An unwind of the body is caught and told by [`ServiceHandle::stop_and_join`] as [`ServiceEnd::Unwound`].
///
/// # Errors
///
/// [`StartRefused::NoService`] when the system refuses the thread.
pub fn service<F>(name: ServiceName, body: F) -> Result<ServiceHandle, StartRefused>
where
    F: FnOnce(&ServiceStop) + Send + 'static,
{
    let shared = Arc::new(Shared { stage: Mutex::new(Stage::Running), changed: Condvar::new() });
    let mine = Arc::clone(&shared);
    let thread = Builder::new()
        .stack_size(crate::THREAD_STACK)
        .name(format!("qymcad-{}", name.get()))
        .spawn(move || {
            let _mark = EndMark { shared: Arc::clone(&mine) };
            let stop = ServiceStop { shared: mine };
            match catch_unwind(AssertUnwindSafe(|| body(&stop))) {
                Ok(()) => Ended::Returned,
                Err(_) => Ended::Unwound,
            }
        })
        .map_err(|_| StartRefused::NoService { name })?;
    Ok(ServiceHandle { name, shared, thread: Some(thread) })
}

impl ServiceHandle {
    /// The name the service was started with.
    #[must_use]
    pub fn name(&self) -> ServiceName {
        self.name
    }

    /// Whether the body has returned or unwound, without waiting.
    #[must_use]
    pub fn ended(&self) -> bool {
        *self.shared.lock() == Stage::Ended
    }

    /// Ask the body to stop and wait for it at most `within`; join its thread when it ended in time.
    #[must_use]
    pub fn stop_and_join(mut self, within: Duration) -> ServiceEnd {
        self.finish(within)
    }

    fn finish(&mut self, within: Duration) -> ServiceEnd {
        self.shared.set(Stage::StopAsked);
        let until = Instant::now() + within;
        let mut stage = self.shared.lock();
        while *stage != Stage::Ended {
            let left = until.saturating_duration_since(Instant::now());
            if left == Duration::ZERO {
                break;
            }
            let (woken, _) = self.shared.changed.wait_timeout(stage, left).unwrap_or_else(PoisonError::into_inner);
            stage = woken;
        }
        let ended = *stage == Stage::Ended;
        drop(stage);
        let Some(thread) = self.thread.take() else { return ServiceEnd::Joined };
        if !ended {
            return ServiceEnd::Left;
        }
        match thread.join() {
            Ok(Ended::Returned) => ServiceEnd::Joined,
            // The body's unwind is caught inside the thread; a join that fails anyway unwound in the end mark.
            Ok(Ended::Unwound) | Err(_) => ServiceEnd::Unwound,
        }
    }
}

impl Drop for ServiceHandle {
    fn drop(&mut self) {
        if self.thread.is_some() {
            let _end = self.finish(DROPPED_SERVICE_WAIT);
        }
    }
}

impl fmt::Debug for ServiceHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServiceHandle").field("name", &self.name).finish_non_exhaustive()
    }
}
