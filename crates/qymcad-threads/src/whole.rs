//! The lease of the whole budget: what the kernel holds while its own pool computes. The one job owned here: let the
//! kernel's parallel algorithms run only when nothing else of the program computes.

use std::sync::Arc;
use std::time::{Duration, Instant};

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
    /// The whole budget for the kernel's own pool, if it is free now; never waits ([`ThreadBudget::whole_within`] with
    /// no patience). Granted when at most one permit is held - the one of the job calling the kernel - and then holds
    /// every other permit, so no worker starts a task and no map starts a helper while the kernel's threads compute.
    /// Two callers can never wait on each other for it.
    ///
    /// Granted as well, holding nothing more, while a [`ThreadBudget::map_lending`] runs: that map took every permit,
    /// its items' own and the rest lent to the kernel's pool, and the kernel calls of its items share that pool.
    #[must_use]
    pub fn try_whole(&self) -> Whole {
        self.whole_within(Duration::ZERO)
    }

    /// THE WHOLE BUDGET as [`ThreadBudget::try_whole`] grants it, waiting at most `patience` for the permits others hold
    /// to come back: a frame of the view holds them for some milliseconds, and a kernel build that started inside one
    /// runs on its one thread for its whole length - a rounding of 1 600 edges on one of 24 threads.
    #[must_use]
    pub fn whole_within(&self, patience: Duration) -> Whole {
        let until = Instant::now() + patience;
        let shared = self.shared_arc();
        let threads = shared.threads().get();
        let mut state = shared.lock();
        loop {
            if state.lending > 0 {
                drop(state);
                return Whole::Granted(WholeLease { shared: Arc::clone(&shared), held: 0 });
            }
            if state.free + 1 >= threads {
                let held = state.free;
                state.free = 0;
                drop(state);
                return Whole::Granted(WholeLease { shared: Arc::clone(&shared), held });
            }
            if Instant::now() >= until {
                return Whole::Busy;
            }
            state = shared.wait_until(state, until);
        }
    }
}
