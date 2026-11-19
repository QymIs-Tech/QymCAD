//! The permits of the budget and the queue of tasks, under one lock, so a worker sees a task and a free permit at the
//! same moment. The one job owned here: who may compute now.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::ThreadCount;

/// A task of a worker: it writes its own answer into its ticket, so the pool needs to know nothing of its type.
pub(crate) type Task = Box<dyn FnOnce() + Send + 'static>;

/// Whether the pool still takes tasks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Open {
    /// Tasks are taken.
    Yes,
    /// The pool is closing: queued tasks are dropped and every worker leaves after its task in hand.
    Closing,
}

/// What the lock holds.
pub(crate) struct State {
    /// Tasks waiting for a worker and a permit, the oldest first.
    pub(crate) tasks: VecDeque<Task>,
    /// Permits nobody holds.
    pub(crate) free: usize,
    /// Workers still running their loop.
    pub(crate) alive: usize,
    /// Whether tasks are taken.
    pub(crate) open: Open,
    /// Maps running now that lent the permits their items left free to the kernel's own pool
    /// ([`crate::ThreadBudget::map_lending`]).
    pub(crate) lending: usize,
}

/// The state shared by the pool, its handles and its workers.
pub(crate) struct Shared {
    state: Mutex<State>,
    changed: Condvar,
    threads: ThreadCount,
}

impl Shared {
    /// A budget of `threads` permits, all free, with no task and no worker yet.
    pub(crate) fn new(threads: ThreadCount) -> Shared {
        Shared {
            state: Mutex::new(State {
                tasks: VecDeque::new(),
                free: threads.get(),
                alive: 0,
                open: Open::Yes,
                lending: 0,
            }),
            changed: Condvar::new(),
            threads,
        }
    }

    /// The budget.
    pub(crate) fn threads(&self) -> ThreadCount {
        self.threads
    }

    /// The lock. A task never runs under it, so a poisoned lock only means a panic between two plain field writes, and
    /// the state is taken as it is.
    pub(crate) fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Wake everyone who waits on a change: a task queued, a permit freed, a worker gone, the pool closing.
    pub(crate) fn wake(&self) {
        self.changed.notify_all();
    }

    /// Wait for a change, holding the lock again on return.
    pub(crate) fn wait<'a>(&self, guard: MutexGuard<'a, State>) -> MutexGuard<'a, State> {
        self.changed.wait(guard).unwrap_or_else(PoisonError::into_inner)
    }

    /// Wait for a change until `until` at the latest, holding the lock again on return.
    pub(crate) fn wait_until<'a>(&self, guard: MutexGuard<'a, State>, until: Instant) -> MutexGuard<'a, State> {
        let left = until.saturating_duration_since(Instant::now());
        if left == Duration::ZERO {
            return guard;
        }
        let (woken, _) = self.changed.wait_timeout(guard, left).unwrap_or_else(PoisonError::into_inner);
        woken
    }

    /// Take up to `wanted` permits that are free now, never waiting: the number taken.
    pub(crate) fn try_take(&self, wanted: usize) -> usize {
        let mut state = self.lock();
        let taken = wanted.min(state.free);
        state.free -= taken;
        taken
    }

    /// Every free permit, if no other is held but the caller's own: `wanted` at most for helpers, and the rest lent to
    /// the kernel's own pool when there is a rest. Never waits; `None` when other work holds permits.
    pub(crate) fn try_lend(&self, wanted: usize) -> Option<Lent> {
        let mut state = self.lock();
        if state.free + 1 < self.threads.get() {
            return None;
        }
        let helpers = wanted.min(state.free);
        let rest = state.free - helpers;
        state.free = 0;
        if rest > 0 {
            state.lending += 1;
        }
        Some(Lent { helpers, rest })
    }

    /// The end of a loan: its rest given back and the kernel's pool no longer lent by it.
    pub(crate) fn end_loan(&self, rest: usize) {
        if rest == 0 {
            return;
        }
        let mut state = self.lock();
        state.lending = state.lending.saturating_sub(1);
        drop(state);
        self.give_back(rest);
    }

    /// Give `count` permits back.
    pub(crate) fn give_back(&self, count: usize) {
        if count == 0 {
            return;
        }
        let mut state = self.lock();
        state.free = (state.free + count).min(self.threads.get());
        drop(state);
        self.wake();
    }
}

/// The permits [`Shared::try_lend`] took: the helpers of a map, and the rest lent to the kernel's pool (zero when the
/// items took every free permit, and then nothing is lent).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lent {
    /// For the helpers of the map, each given back when its helper ends.
    pub(crate) helpers: usize,
    /// Lent to the kernel's own pool, given back when the map ends.
    pub(crate) rest: usize,
}

/// One permit held by a scoped helper of a map, given back when the helper ends, by a return or an unwind.
pub(crate) struct Permit<'a> {
    pub(crate) shared: &'a Shared,
}

impl Drop for Permit<'_> {
    fn drop(&mut self) {
        self.shared.give_back(1);
    }
}
