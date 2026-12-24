//! How independent parts of a problem are spread over the thread budget, and the one rule that keeps the answer the
//! same on any number of threads: every part is solved alone and the answers come back in the order of the parts.

use std::panic::{AssertUnwindSafe, catch_unwind};

use qymcad_threads::{ThreadBudget, map_counted};

/// Fewer parts than this a thread are solved on the calling thread: a thread costs more to start than a few hundred
/// small parts take to solve. Measured on sketches: a part of one rectangle solves in about 80 us, a thread starts in
/// about 20 us, and 256 parts a thread kept every thread busy for longer than its start.
const PARTS_FOR_A_THREAD: usize = 256;

/// `work(item)` for every item, the answers in the order of `items`, spread in chunks over [`map_counted`].
/// `None` stands for an item whose work unwound: the solvers are written not to, and should one do so anyway the other
/// items keep their answers and the caller reports that item as failed instead of the whole solve unwinding out of the
/// program.
pub(crate) fn each<W, R, F>(items: &[W], threads: &ThreadBudget, work: F) -> Vec<Option<R>>
where
    W: Sync,
    R: Send,
    F: Fn(&W) -> R + Sync,
{
    let guarded = |item: &W| catch_unwind(AssertUnwindSafe(|| work(item))).ok();
    let lanes = threads.threads().get().min(items.len() / PARTS_FOR_A_THREAD).max(1);
    if lanes == 1 {
        return items.iter().map(guarded).collect();
    }
    qymcad_math::work::did(qymcad_math::work::WorkKind::LaneSpread, lanes);
    map_counted(Some(threads), items, PARTS_FOR_A_THREAD, guarded)
}
