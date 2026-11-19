//! The lease of the whole budget: what the kernel holds while its own pool computes. The one job owned here: let the
//! kernel's parallel algorithms run only when nothing else of the program computes.

use std::sync::Arc;

use crate::ThreadBudget;
use crate::permits::Shared;

/// The answer of [`ThreadBudget::try_whole`].
pub enum Whole {
    /// Every free permit is held by the lease until it is dropped: the kernel may run its own pool, sized to
    /// [`ThreadBudget::occt_share`], for as long as the lease lives.
    Granted(WholeLease),
    /// Other work holds permits: the kernel runs this call on its calling thread alone.
    Busy,
}

/// The permits held for the kernel's own pool, given back when the lease is dropped.
pub struct WholeLease {
    shared: Arc<Shared>,
    held: usize,
}

impl Drop for WholeLease {
    fn drop(&mut self) {
        self.shared.give_back(self.held);
    }
}

impl ThreadBudget {
    /// The whole budget for the kernel's own pool, if it is free now; never waits. Granted when at most one permit is
    /// held - the one of the job calling the kernel - and then holds every other permit, so no worker starts a task
    /// and no map starts a helper while the kernel's threads compute. Two callers can never wait on each other for it.
    ///
    /// Granted as well, holding nothing more, while a [`ThreadBudget::map_lending`] runs: that map took every permit,
    /// its items' own and the rest lent to the kernel's pool, and the kernel calls of its items share that pool.
    #[must_use]
    pub fn try_whole(&self) -> Whole {
        let shared = self.shared_arc();
        let mut state = shared.lock();
        if state.lending > 0 {
            drop(state);
            return Whole::Granted(WholeLease { shared, held: 0 });
        }
        let threads = shared.threads().get();
        if state.free + 1 < threads {
            return Whole::Busy;
        }
        let held = state.free;
        state.free = 0;
        drop(state);
        Whole::Granted(WholeLease { shared, held })
    }
}
