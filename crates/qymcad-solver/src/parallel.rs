//! How independent parts of a problem are spread over the thread budget, and the one rule that keeps the answer the
//! same on any number of threads: every part is solved alone and the answers come back in the order of the parts.

use std::panic::{AssertUnwindSafe, catch_unwind};

use qymcad_threads::ThreadBudget;

/// Fewer parts than this a thread are solved on the calling thread: a thread costs more to start than a few hundred
/// small parts take to solve. Measured on sketches: a part of one rectangle solves in about 80 us, a thread starts in
/// about 20 us, and 256 parts a thread kept every thread busy for longer than its start.
const PARTS_FOR_A_THREAD: usize = 256;

/// `work(item)` for every item, the answers in the order of `items`, spread in chunks over [`ThreadBudget::map`].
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
    let chunks: Vec<&[W]> = items.chunks(items.len().div_ceil(lanes)).collect();
    let sizes: Vec<usize> = chunks.iter().map(|chunk| chunk.len()).collect();
    let before = qymcad_math::work::done_here();
    let answered = threads
        .map(chunks, |chunk| qymcad_math::work::counted(|| chunk.iter().map(guarded).collect::<Vec<Option<R>>>()));
    // the map runs some lanes on this thread, already counted here: only the work of the other threads is taken over
    let all = answered.iter().flatten().fold(qymcad_math::work::WorkDone::default(), |sum, lane| sum.plus(lane.work));
    qymcad_math::work::took_over(all.since(qymcad_math::work::done_here().since(before)));
    answered
        .into_iter()
        .zip(sizes)
        // A chunk without an answer is a chunk whose every item failed: each still answers, as unwound.
        .flat_map(|(lane, size)| lane.map_or_else(|_| (0..size).map(|_| None).collect(), |lane| lane.answer))
        .collect()
}
