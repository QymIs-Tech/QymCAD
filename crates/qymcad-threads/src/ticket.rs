//! The answer of one call: written once by the thread that works it out, taken once by whoever asked. The one job
//! owned here is the ticket rule every asker of the program keeps: a call is awaited by its ticket, a ticket whose
//! asker stopped waiting is late and its answer still wanted, a ticket whose asker moved on is abandoned and its answer
//! dropped - before the work runs when it is still queued ([`Reply::abandoned`]), after it when it is running.
//!
//! The pool answers its tasks through it ([`crate::ThreadBudget::run`]); a caller with a worker of its own (a plugin's
//! worker) makes the two ends with [`call`] and keeps the same rule.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Where a task stands, as its ticket reads it.
#[derive(Debug)]
pub enum Taken<T> {
    /// Waiting for a worker, or running.
    Pending,
    /// It returned; this is its answer.
    Done(T),
    /// Its work unwound. Nothing it held is lost to the program: what it borrowed under a lock is released by the
    /// unwind, and the starter decides what the half-done work means.
    Panicked,
    /// It never ran, or ran and its reply was dropped unanswered: the pool closed while the task was queued, the
    /// worker it was queued to is gone.
    Dropped,
    /// The answer was taken by an earlier call.
    Gone,
}

/// What the slot holds.
enum Slot<T> {
    Pending,
    Done(T),
    Panicked,
    Dropped,
    Gone,
    /// The asker moved on: nothing it is answered with is wanted.
    Abandoned,
}

/// Whether the asker still waits for the answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lateness {
    /// It waits, or never waited with a bound.
    OnTime,
    /// A bounded wait ran out before the answer: the answer is still wanted, later.
    Late,
}

/// What a ticket and its reply share under the lock.
struct Held<T> {
    slot: Slot<T>,
    lateness: Lateness,
}

/// The slot shared by a ticket and its reply.
struct Shared<T> {
    held: Mutex<Held<T>>,
    ready: Condvar,
}

impl<T> Shared<T> {
    /// The lock. Nothing runs under it but a read or a write of the slot, so a poisoned lock holds a whole slot.
    fn lock(&self) -> MutexGuard<'_, Held<T>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The asker's end of a call: polled once per frame by its owner, waited for with a bound, or abandoned.
pub struct Ticket<T> {
    shared: Arc<Shared<T>>,
}

impl<T> Ticket<T> {
    /// The answer if there is one, without waiting. An answer is handed out once; later calls say [`Taken::Gone`].
    pub fn try_take(&mut self) -> Taken<T> {
        let mut held = self.shared.lock();
        take(&mut held.slot)
    }

    /// The answer, waiting for it at most `within`; [`Taken::Pending`] when the time ran out first, and the ticket is
    /// late from then on ([`Ticket::is_late`]): its answer is still wanted, and its reply knows it went late.
    pub fn wait(&mut self, within: Duration) -> Taken<T> {
        let until = Instant::now() + within;
        let mut held = self.shared.lock();
        while matches!(held.slot, Slot::Pending) {
            let left = until.saturating_duration_since(Instant::now());
            if left == Duration::ZERO {
                held.lateness = Lateness::Late;
                break;
            }
            let (woken, _) = self.shared.ready.wait_timeout(held, left).unwrap_or_else(PoisonError::into_inner);
            held = woken;
        }
        take(&mut held.slot)
    }

    /// Whether the answer is still to come.
    #[must_use]
    pub fn pending(&self) -> bool {
        matches!(self.shared.lock().slot, Slot::Pending)
    }

    /// Whether a bounded wait of this ticket ran out before its answer came: an asker that keeps one call awaited for
    /// a question asked every frame waits for a late call no more, so it pays its budget once, not once a frame.
    #[must_use]
    pub fn is_late(&self) -> bool {
        self.shared.lock().lateness == Lateness::Late
    }

    /// The asker moved on: the answer is stale. A call still queued is not run ([`Reply::abandoned`]); a call running
    /// answers into nothing ([`Delivered::Unwanted`]). Dropping a ticket without abandoning it lets the call go on.
    pub fn abandon(self) {
        let mut held = self.shared.lock();
        if !matches!(held.slot, Slot::Gone) {
            held.slot = Slot::Abandoned;
        }
    }
}

/// The answer out of the slot, the slot left [`Slot::Gone`] behind it.
fn take<T>(slot: &mut Slot<T>) -> Taken<T> {
    if matches!(*slot, Slot::Pending) {
        return Taken::Pending;
    }
    match std::mem::replace(slot, Slot::Gone) {
        Slot::Pending => Taken::Pending,
        Slot::Done(answer) => Taken::Done(answer),
        Slot::Panicked => Taken::Panicked,
        Slot::Dropped => Taken::Dropped,
        // A ticket abandoned is consumed; a slot taken stays taken.
        Slot::Gone | Slot::Abandoned => Taken::Gone,
    }
}

/// What a late answer does, when its asker stopped waiting before it came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IfLate {
    /// It stays in the slot for the asker's next look ([`Ticket::try_take`], [`Ticket::wait`]).
    Kept,
    /// It is handed back to the replier, who hands it on (as an event) and keeps nothing in the slot.
    HandedBack,
}

/// What became of an answer delivered.
#[derive(Debug)]
pub enum Delivered<T> {
    /// The asker was waiting; it has the answer.
    OnTime,
    /// The asker had stopped waiting; the answer waits for its next look.
    KeptLate,
    /// The asker had stopped waiting; the answer is the replier's to hand on.
    HandedBack(T),
    /// The asker had moved on; the answer is dropped.
    Unwanted,
}

/// The writing end of a call, moved to the thread that works it out. Dropped without an answer (the task was dropped
/// from the queue of a closing pool, a worker went away), it answers [`Taken::Dropped`], so no ticket waits for ever.
pub struct Reply<T> {
    shared: Option<Arc<Shared<T>>>,
}

impl<T> Reply<T> {
    /// Whether the asker moved on: a call not run yet is then not run at all.
    #[must_use]
    pub fn abandoned(&self) -> bool {
        self.shared.as_ref().is_none_or(|shared| matches!(shared.lock().slot, Slot::Abandoned))
    }

    /// Whether the asker's bounded wait ran out before the answer: the call went late. It stays late once it went,
    /// whatever comes after, so whoever counted it late can count it settled.
    #[must_use]
    pub fn went_late(&self) -> bool {
        self.shared.as_ref().is_some_and(|shared| shared.lock().lateness == Lateness::Late)
    }

    /// Writes the answer. Awaited, it wakes the asker; late, it is kept or handed back as `if_late` says; abandoned,
    /// it is dropped.
    pub fn deliver(mut self, value: T, if_late: IfLate) -> Delivered<T> {
        let Some(shared) = self.shared.take() else { return Delivered::Unwanted };
        let mut held = shared.lock();
        let delivered = match (&held.slot, held.lateness, if_late) {
            (Slot::Pending, Lateness::OnTime, _) => {
                held.slot = Slot::Done(value);
                Delivered::OnTime
            }
            (Slot::Pending, Lateness::Late, IfLate::Kept) => {
                held.slot = Slot::Done(value);
                Delivered::KeptLate
            }
            (Slot::Pending, Lateness::Late, IfLate::HandedBack) => {
                held.slot = Slot::Gone;
                Delivered::HandedBack(value)
            }
            (Slot::Abandoned | Slot::Done(_) | Slot::Panicked | Slot::Dropped | Slot::Gone, _, _) => {
                Delivered::Unwanted
            }
        };
        drop(held);
        shared.ready.notify_all();
        delivered
    }

    /// Writes how a task of the pool ended: what it returned, or that it unwound.
    pub(crate) fn answer(mut self, outcome: Outcome<T>) {
        let Some(shared) = self.shared.take() else { return };
        let mut held = shared.lock();
        if matches!(held.slot, Slot::Pending) {
            held.slot = match outcome {
                Outcome::Returned(value) => Slot::Done(value),
                Outcome::Unwound => Slot::Panicked,
            };
        }
        drop(held);
        shared.ready.notify_all();
    }
}

impl<T> Drop for Reply<T> {
    fn drop(&mut self) {
        let Some(shared) = self.shared.take() else { return };
        let mut held = shared.lock();
        if matches!(held.slot, Slot::Pending) {
            held.slot = Slot::Dropped;
        }
        drop(held);
        shared.ready.notify_all();
    }
}

/// How a task ended.
pub(crate) enum Outcome<T> {
    /// It returned this.
    Returned(T),
    /// It unwound.
    Unwound,
}

/// A ticket and the reply that answers it.
pub struct Call<T> {
    /// The asker's end.
    pub ticket: Ticket<T>,
    /// The end that answers.
    pub reply: Reply<T>,
}

/// A new call, pending and awaited, with its two ends: for a caller whose work runs on a worker of its own, not on the
/// pool, and keeps the same ticket rule.
#[must_use]
pub fn call<T>() -> Call<T> {
    let held = Held { slot: Slot::Pending, lateness: Lateness::OnTime };
    let shared = Arc::new(Shared { held: Mutex::new(held), ready: Condvar::new() });
    Call { ticket: Ticket { shared: Arc::clone(&shared) }, reply: Reply { shared: Some(shared) } }
}
