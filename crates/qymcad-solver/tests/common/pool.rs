//! The pools of threads the solves of a check run on: one pool per thread count, started at the first ask and kept to
//! the end of the run. Shared by the checks of the sketch, the assembly and the generated problems.

use std::sync::OnceLock;

use qymcad_threads::{ThreadBudget, ThreadCount, ThreadPool};

/// The most threads a check asks a solve to spread over.
const MOST_THREADS: usize = 8;

/// A pool kept for the whole run, and its budget.
struct Kept {
    _pool: ThreadPool,
    budget: ThreadBudget,
}

/// One pool per thread count a check asks for, started at the first ask and kept to the end of the run, so a request
/// can borrow its budget for `'static`.
static KEPT: [OnceLock<Kept>; MOST_THREADS + 1] = [const { OnceLock::new() }; MOST_THREADS + 1];

/// The budget of `threads` threads, at most [`MOST_THREADS`].
pub(crate) fn budget(threads: usize) -> &'static ThreadBudget {
    let kept = KEPT[threads].get_or_init(|| {
        let pool = ThreadPool::start(ThreadCount::new(threads)).unwrap();
        Kept { budget: pool.budget(), _pool: pool }
    });
    &kept.budget
}
