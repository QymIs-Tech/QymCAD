//! THE scoped parallel map: every parallel work of the program maps its items through here. The one job owned here:
//! spread items over the free permits of the budget and give the answers back in the order of the items.

use std::cell::Cell;
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Mutex, PoisonError};
use std::thread::Builder;

use qymcad_math::work::{WorkDone, counted, done_here, took_over};

use crate::ThreadBudget;
use crate::permits::{Permit, Shared};

/// How many runs a thread is given of the light items of [`map_on`]: a run that happens to hold the
/// heavy items leaves the other threads runs to take meanwhile.
const LIGHT_RUNS: usize = 4;

/// The most light items a thread is given at a time by [`map_until`]: of tens of microseconds each, about a
/// millisecond, so no thread is waited for long at the end.
const LIGHT_RUN: usize = 32;

/// How the items of [`map_until`] are handed to the threads.
pub enum Handed<'a, In> {
    /// In short runs of neighbours: light items, tens of microseconds each.
    InRuns,
    /// One by one in their order: items each worth a thread start.
    OneByOne,
    /// One by one, the heaviest by this weight first, so none of them is begun when the others are done.
    Heaviest(&'a dyn Fn(&In) -> f64),
}

/// The places of items in the order they are handed out, and how many at a time.
struct Dealt {
    places: Vec<usize>,
    at_once: usize,
}

impl<In> Handed<'_, In> {
    /// The order `items` are handed out in.
    fn dealt(self, items: &[In]) -> Dealt {
        let places = 0..items.len();
        match self {
            Handed::InRuns => Dealt { places: places.collect(), at_once: LIGHT_RUN },
            Handed::OneByOne => Dealt { places: places.collect(), at_once: 1 },
            Handed::Heaviest(weight) => {
                let mut weighed: Vec<Numbered<f64>> =
                    items.iter().enumerate().map(|(index, item)| Numbered { index, item: weight(item) }).collect();
                weighed.sort_by(|one, other| other.item.total_cmp(&one.item));
                Dealt { places: weighed.into_iter().map(|one| one.index).collect(), at_once: 1 }
            }
        }
    }
}

/// An item of a map that has no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemFailed {
    /// The work of the item unwound. The other items keep their answers; the caller reports this one as failed
    /// instead of the whole work unwinding out of the program.
    Panicked {
        /// The place of the item in the list given.
        index: usize,
    },
    /// No thread took the item: every thread of the map ended before it. Not reached while the work of every item
    /// is caught; kept so a lost item is told and never read as an answer.
    Unanswered {
        /// The place of the item in the list given.
        index: usize,
    },
}

/// An item and its place in the list.
struct Numbered<In> {
    index: usize,
    item: In,
}

/// The answer of one item, while the map runs: `None` until a thread writes it.
type Answer<Out> = Option<Result<Out, ItemFailed>>;

/// What every thread of one map shares: the items not yet taken, the answers so far, and the work.
struct Lanes<In, Out, F> {
    queue: Mutex<VecDeque<Numbered<In>>>,
    answers: Mutex<Vec<Answer<Out>>>,
    work: F,
}

impl<In, Out, F> Lanes<In, Out, F>
where
    F: Fn(In) -> Out,
{
    /// Take items one by one until none is left, writing each answer at its place; once `stopped`, asked before each,
    /// says so, those left are let go for every thread.
    fn drain(&self, stopped: &dyn Fn() -> bool) {
        loop {
            if stopped() {
                self.queue.lock().unwrap_or_else(PoisonError::into_inner).clear();
                return;
            }
            let next = self.queue.lock().unwrap_or_else(PoisonError::into_inner).pop_front();
            let Some(numbered) = next else { return };
            let index = numbered.index;
            let item = numbered.item;
            let unwound = ItemFailed::Panicked { index };
            let answer = catch_unwind(AssertUnwindSafe(|| (self.work)(item))).map_err(|_| unwound);
            let mut answers = self.answers.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(slot) = answers.get_mut(index) {
                *slot = Some(answer);
            }
        }
    }
}

/// THE MAP OF MANY ITEMS ON THE THREADS THERE ARE: [`ThreadBudget::map`] over runs of `items`, [`LIGHT_RUNS`] a thread
/// and none shorter than `least`, so items far under the 20 us a thread start is worth are mapped too; the answers in
/// the order of the items. With no `threads`, and with fewer items than two runs hold, the calling thread works them
/// all. A run one of whose items unwound is worked again on the calling thread, where the item unwinds as it does
/// alone.
#[must_use]
pub fn map_on<In, Out, F>(threads: Option<&ThreadBudget>, items: &[In], least: usize, work: F) -> Vec<Out>
where
    In: Sync,
    Out: Send,
    F: Fn(&In) -> Out + Sync,
{
    let runs = threads.map_or(1, |threads| threads.threads().get()).saturating_mul(LIGHT_RUNS).max(1);
    let long = items.len().div_ceil(runs).max(least).max(1);
    let Some(threads) = threads.filter(|_| items.len() >= long.saturating_mul(2)) else {
        return items.iter().map(work).collect();
    };
    let worked = |run: &[In]| run.iter().map(&work).collect::<Vec<Out>>();
    let answers = threads.map(items.chunks(long).collect(), worked);
    let answers = answers.into_iter().zip(items.chunks(long));
    answers.flat_map(|(answer, run)| answer.unwrap_or_else(|_| worked(run))).collect()
}

/// [`map_on`] WITH ITS WORK COUNTED WHERE IT WAS ASKED ([`qymcad_math::work`]): what the helpers counted on threads of
/// their own is taken over by the calling thread, what it worked itself is counted once - so the count of a work is
/// the same on any number of threads.
#[must_use]
pub fn map_counted<In, Out, F>(threads: Option<&ThreadBudget>, items: &[In], least: usize, work: F) -> Vec<Out>
where
    In: Sync,
    Out: Send,
    F: Fn(&In) -> Out + Sync,
{
    let lanes = threads.map_or(1, |threads| threads.threads().get());
    let long = items.len().div_ceil(lanes.saturating_mul(LIGHT_RUNS).max(1)).max(least).max(1);
    if lanes == 1 || items.len() <= long {
        return items.iter().map(work).collect();
    }
    let runs: Vec<&[In]> = items.chunks(long).collect();
    let worked = map_dealt(threads, &runs, Handed::OneByOne, |run| run.iter().map(&work).collect::<Vec<Out>>());
    worked.into_iter().flatten().collect()
}

/// THE MAP OF `items` THAT MAY BE LET GO: handed out as `handed` says, the answers in the order of the items whatever
/// thread worked which, the work counted where it was asked as [`map_counted`] counts it. `None` once `stopped`, asked
/// on the calling thread before each item it works itself, or each short run of them, says the answer is wanted no
/// more: the others finish the items in hand and take none. No thread is waited for between batches: rows of a relief
/// asked in batches of 600 leave the threads idle for a quarter of the time at their ends. An item that unwound is
/// worked again on the calling thread, where it unwinds as it does alone.
#[must_use]
pub fn map_until<In, Out, F>(
    threads: Option<&ThreadBudget>,
    items: &[In],
    handed: Handed<'_, In>,
    stopped: &dyn Fn() -> bool,
    work: F,
) -> Option<Vec<Out>>
where
    In: Sync,
    Out: Send,
    F: Fn(&In) -> Out + Sync,
{
    let Some(threads) = threads.filter(|_| items.len() > 1) else {
        return items.iter().map(|item| if stopped() { None } else { Some(work(item)) }).collect();
    };
    let Dealt { places, at_once } = handed.dealt(items);
    let run = |places: &[usize]| {
        counted(|| places.iter().filter_map(|place| items.get(*place)).map(&work).collect::<Vec<Out>>())
    };
    let runs: Vec<&[usize]> = places.chunks(at_once).collect();
    let before = done_here();
    let taken = threads.shared().try_take(runs.len() - 1);
    let given_up = Cell::new(false);
    let asked = || {
        given_up.set(given_up.get() || stopped());
        given_up.get()
    };
    let worked = threads.spread(runs.clone(), run, Hands { helpers: taken, stopped: &asked });
    // given up with the last items in hand of the others, it is given up all the same
    if given_up.get() {
        return None;
    }
    let mut answers: Vec<Option<Out>> = items.iter().map(|_| None).collect();
    let mut all = WorkDone::default();
    for (places, answer) in runs.into_iter().zip(worked) {
        let done = match answer {
            Ok(done) => done,
            Err(ItemFailed::Panicked { .. }) => run(places),
            Err(ItemFailed::Unanswered { .. }) => return None,
        };
        all = all.plus(done.work);
        for (place, answer) in places.iter().zip(done.answer) {
            if let Some(slot) = answers.get_mut(*place) {
                *slot = Some(answer);
            }
        }
    }
    took_over(all.since(done_here().since(before)));
    answers.into_iter().collect()
}

/// [`map_until`] of answers wanted whatever happens: all of them, in the order of the items.
#[must_use]
pub fn map_dealt<In, Out, F>(threads: Option<&ThreadBudget>, items: &[In], handed: Handed<'_, In>, work: F) -> Vec<Out>
where
    In: Sync,
    Out: Send,
    F: Fn(&In) -> Out + Sync,
{
    map_until(threads, items, handed, &|| false, &work).unwrap_or_else(|| items.iter().map(&work).collect())
}

/// The threads a map runs on beside its caller, and what the caller asks between its items.
#[derive(Clone, Copy)]
struct Hands<'a> {
    /// The helpers, a permit taken for each.
    helpers: usize,
    /// Whether the answers are wanted no more.
    stopped: &'a dyn Fn() -> bool,
}

impl ThreadBudget {
    /// `work(item)` for every item, the answers in the order of `items`, whatever thread computed each.
    ///
    /// The calling thread works on the items itself, and as many helpers as there are free permits (one less than
    /// the items at most) work beside it, each holding its permit until the map ends. No permit is waited for: with
    /// none free, every item runs on the calling thread, so a map nested in an item of another map, or in a job
    /// holding the last permit, runs inline and never deadlocks. The answer of an item depends only on the item and
    /// `work`, so the result is the same on any number of threads.
    ///
    /// An item should be worth a thread start (about 20 us measured): light items are batched by the caller into
    /// chunks and the chunks mapped.
    #[must_use]
    pub fn map<In, Out, F>(&self, items: Vec<In>, work: F) -> Vec<Result<Out, ItemFailed>>
    where
        In: Send,
        Out: Send,
        F: Fn(In) -> Out + Sync,
    {
        let count = items.len();
        if count == 0 {
            return Vec::new();
        }
        let taken = self.shared().try_take(count - 1);
        self.spread(items, work, Hands { helpers: taken, stopped: &|| false })
    }

    /// [`ThreadBudget::map`] for items that call the kernel: when no permit is held but the caller's own, the map takes
    /// every permit - helpers for its items as a map takes them, and the rest lent to the kernel's own pool for as long
    /// as the map runs - and the kernel calls of its items run their parallel algorithms on that pool
    /// ([`ThreadBudget::try_whole`] grants them). With other work holding permits it is a plain map.
    ///
    /// The kernel's pool is shared by every call of the items (OCCT's launchers lock its threads one by one), so the
    /// busiest the program runs is the budget plus the items working at once less one: each item's own thread works in
    /// a parallel pass beside the pool's threads. Measured on the filter of the examples (three parcels a wave on 19
    /// threads, a load of 31-39 beside): a full rebuild 3.0-4.0 s of work against 7.1-8.8 s with the parcels on their
    /// own threads alone, the released program 3.4-4.4 s.
    #[must_use]
    pub fn map_lending<In, Out, F>(&self, items: Vec<In>, work: F) -> Vec<Result<Out, ItemFailed>>
    where
        In: Send,
        Out: Send,
        F: Fn(In) -> Out + Sync,
    {
        let count = items.len();
        if count == 0 {
            return Vec::new();
        }
        let shared = self.shared();
        let Some(lent) = shared.try_lend(count - 1) else { return self.map(items, work) };
        let loan = Loan { shared, rest: lent.rest };
        let answers = self.spread(items, work, Hands { helpers: lent.helpers, stopped: &|| false });
        drop(loan);
        answers
    }

    /// The items on the calling thread and on the helpers of `hands`, each helper holding one of the permits taken; the
    /// answers in the order of the items, none for those let go.
    fn spread<In, Out, F>(&self, items: Vec<In>, work: F, hands: Hands<'_>) -> Vec<Result<Out, ItemFailed>>
    where
        In: Send,
        Out: Send,
        F: Fn(In) -> Out + Sync,
    {
        let Hands { helpers: taken, stopped } = hands;
        let count = items.len();
        let lanes = Lanes {
            queue: Mutex::new(items.into_iter().enumerate().map(|(index, item)| Numbered { index, item }).collect()),
            answers: Mutex::new((0..count).map(|_| None).collect()),
            work,
        };
        let shared = self.shared();
        std::thread::scope(|scope| {
            let mut started = 0;
            for helper in 0..taken {
                let lanes = &lanes;
                let spawned = Builder::new()
                    .stack_size(crate::THREAD_STACK)
                    .name(format!("qymcad-helper-{helper}"))
                    .spawn_scoped(scope, move || {
                        let _permit = Permit { shared };
                        lanes.drain(&|| false);
                    });
                if spawned.is_ok() {
                    started += 1;
                }
            }
            // Permits taken for helpers the system did not start go back at once.
            shared.give_back(taken - started);
            lanes.drain(stopped);
        });
        answers_in_order(lanes.answers.into_inner().unwrap_or_else(PoisonError::into_inner))
    }
}

/// The rest of a [`ThreadBudget::map_lending`] lent to the kernel's pool, given back when the map ends, by a return or
/// an unwind.
struct Loan<'a> {
    shared: &'a Shared,
    rest: usize,
}

impl Drop for Loan<'_> {
    fn drop(&mut self) {
        self.shared.end_loan(self.rest);
    }
}

/// Every place answered: a place nobody wrote is [`ItemFailed::Unanswered`].
fn answers_in_order<Out>(answers: Vec<Answer<Out>>) -> Vec<Result<Out, ItemFailed>> {
    answers
        .into_iter()
        .enumerate()
        .map(|(index, answer)| answer.unwrap_or(Err(ItemFailed::Unanswered { index })))
        .collect()
}
