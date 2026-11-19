//! The number of threads the program may keep busy: one value, at least one, made from the settings.

use std::num::NonZeroUsize;

/// How many threads may compute for the program at once. Never zero: one keeps every work on its own thread of the
/// pool, which is what a person asking for one core means.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ThreadCount(NonZeroUsize);

impl ThreadCount {
    /// One thread.
    pub const ONE: ThreadCount = ThreadCount(NonZeroUsize::MIN);

    /// `threads` threads, at least one: a count of zero read from a settings file is taken as one, not refused, since
    /// the program cannot run on none.
    #[must_use]
    pub fn new(threads: usize) -> ThreadCount {
        ThreadCount(NonZeroUsize::new(threads).unwrap_or(NonZeroUsize::MIN))
    }

    /// Every core of the machine but one, so the machine stays usable while a heavy rebuild runs; one on a machine
    /// whose cores cannot be read or that has a single core. Measured on the reference documents: the scenario document
    /// rebuilds in 17.2 s on all cores against 20.3 s on one.
    #[must_use]
    pub fn all_but_one() -> ThreadCount {
        let cores = std::thread::available_parallelism().map_or(1, NonZeroUsize::get);
        ThreadCount::new(cores.saturating_sub(1))
    }

    /// The number.
    #[must_use]
    pub const fn get(self) -> usize {
        self.0.get()
    }
}
