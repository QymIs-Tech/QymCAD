//! The budget is never exceeded, however maps nest; jobs run on the pool and answer by their tickets; the kernel's
//! lease is granted only when nothing else computes; a closed pool drops what is queued.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use qymcad_threads::{Closed, Taken, ThreadBudget, ThreadCount, ThreadPool, Ticket, Whole};

/// How long a check waits for a worker before it calls the pool broken.
const PATIENCE: Duration = Duration::from_secs(20);

/// Counts the leaves computing at once and the most ever at once.
struct Busy {
    now: AtomicUsize,
    peak: AtomicUsize,
}

impl Busy {
    fn new() -> Busy {
        Busy { now: AtomicUsize::new(0), peak: AtomicUsize::new(0) }
    }

    /// One leaf of work: counted while it sleeps long enough for the others to overlap it.
    fn leaf(&self, value: usize) -> usize {
        let now = self.now.fetch_add(1, Ordering::SeqCst) + 1;
        self.peak.fetch_max(now, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(2));
        self.now.fetch_sub(1, Ordering::SeqCst);
        value * 2
    }
}

/// An outer map of six items, each an inner map of eight leaves.
fn nested(budget: &ThreadBudget, busy: &Busy) -> Vec<usize> {
    let outer: Vec<usize> = (0..6).collect();
    budget
        .map(outer, |row| {
            let inner: Vec<usize> = (0..8).map(|column| row * 8 + column).collect();
            budget.map(inner, |value| busy.leaf(value)).into_iter().map(|answer| answer.unwrap()).sum::<usize>()
        })
        .into_iter()
        .map(|answer| answer.unwrap())
        .collect()
}

/// Wait until every permit is given back.
fn settled(budget: &ThreadBudget) -> bool {
    let until = Instant::now() + PATIENCE;
    while Instant::now() < until {
        if budget.usage().held == 0 {
            return true;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    false
}

#[test]
fn nested_maps_inside_a_job_never_run_more_leaves_at_once_than_the_budget() {
    for threads in [1, 2, 3, 5] {
        let pool = ThreadPool::start(ThreadCount::new(threads)).unwrap();
        let budget = pool.budget();
        let busy = Arc::new(Busy::new());
        let inside = budget.clone();
        let counted = Arc::clone(&busy);
        let mut ticket = budget.run(move || nested(&inside, &counted));
        let Taken::Done(sums) = ticket.wait(PATIENCE) else { panic!("the job did not answer") };
        let expected: Vec<usize> = (0..6).map(|row| (0..8).map(|column| (row * 8 + column) * 2).sum()).collect();
        assert_eq!(sums, expected);
        let peak = busy.peak.load(Ordering::SeqCst);
        assert!(peak <= threads, "{peak} leaves at once on a budget of {threads}");
        if threads > 1 {
            assert!(peak > 1, "a budget of {threads} computed one leaf at a time");
        }
        assert!(settled(&budget), "permits were not given back after the job");
        assert_eq!(pool.close(PATIENCE), Closed::AllJoined);
    }
}

#[test]
fn nested_maps_called_from_outside_the_pool_add_at_most_the_calling_thread() {
    let threads = 3;
    let pool = ThreadPool::start(ThreadCount::new(threads)).unwrap();
    let budget = pool.budget();
    let busy = Busy::new();
    let sums = nested(&budget, &busy);
    assert_eq!(sums.len(), 6);
    let peak = busy.peak.load(Ordering::SeqCst);
    assert!(peak <= threads + 1, "{peak} leaves at once on a budget of {threads} plus the caller");
    assert!(settled(&budget));
    assert_eq!(pool.close(PATIENCE), Closed::AllJoined);
}

#[test]
fn a_job_answers_by_its_ticket_and_a_panicking_job_is_told_as_panicked() {
    let pool = ThreadPool::start(ThreadCount::new(2)).unwrap();
    let budget = pool.budget();
    let mut fine = budget.run(|| 7_u32);
    let mut broken = budget.run(|| -> u32 { panic!("a job that unwinds") });
    assert!(matches!(fine.wait(PATIENCE), Taken::Done(7)));
    assert!(matches!(fine.try_take(), Taken::Gone));
    assert!(matches!(broken.wait(PATIENCE), Taken::Panicked));
    assert!(settled(&budget));
    assert_eq!(pool.close(PATIENCE), Closed::AllJoined);
}

#[test]
fn a_closed_pool_drops_queued_tasks_and_refuses_new_ones() {
    let pool = ThreadPool::start(ThreadCount::ONE).unwrap();
    let budget = pool.budget();
    let (release, held) = mpsc::channel::<()>();
    let (started_tx, started) = mpsc::channel::<()>();
    let mut first = budget.run(move || {
        started_tx.send(()).unwrap();
        held.recv_timeout(PATIENCE).is_ok()
    });
    started.recv_timeout(PATIENCE).unwrap();
    let mut queued = budget.run(|| 1_u8);
    assert_eq!(budget.usage().queued, 1);
    let closed = pool.close(Duration::from_millis(50));
    assert_eq!(closed, Closed::Left { running: 1 });
    assert!(matches!(queued.try_take(), Taken::Dropped));
    let mut late = budget.run(|| 2_u8);
    assert!(matches!(late.try_take(), Taken::Dropped));
    release.send(()).unwrap();
    assert!(matches!(first.wait(PATIENCE), Taken::Done(true)));
}

/// A job holding its permit until it is released.
struct Blocked {
    release: mpsc::Sender<()>,
    ticket: Ticket<bool>,
}

/// A job that holds its permit until its sender releases it.
fn blocking_job(budget: &ThreadBudget) -> Blocked {
    let (release, held) = mpsc::channel::<()>();
    Blocked { release, ticket: budget.run(move || held.recv_timeout(PATIENCE).is_ok()) }
}

/// Wait until `count` permits are held.
fn held_at_least(budget: &ThreadBudget, count: usize) {
    let until = Instant::now() + PATIENCE;
    while budget.usage().held < count && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(budget.usage().held >= count, "the jobs did not start");
}

#[test]
fn the_kernel_lease_is_granted_only_while_at_most_one_permit_is_held() {
    let pool = ThreadPool::start(ThreadCount::new(3)).unwrap();
    let budget = pool.budget();
    let Whole::Granted(lease) = budget.try_whole() else { panic!("an idle budget refused the lease") };
    assert_eq!(budget.usage().held, 3);
    drop(lease);
    assert_eq!(budget.usage().held, 0);

    let mut one = blocking_job(&budget);
    held_at_least(&budget, 1);
    let Whole::Granted(lease) = budget.try_whole() else { panic!("the one job calling the kernel was refused") };
    drop(lease);

    let mut two = blocking_job(&budget);
    held_at_least(&budget, 2);
    assert!(matches!(budget.try_whole(), Whole::Busy), "two jobs computing, yet the lease was granted");
    one.release.send(()).unwrap();
    two.release.send(()).unwrap();
    assert!(matches!(one.ticket.wait(PATIENCE), Taken::Done(true)));
    assert!(matches!(two.ticket.wait(PATIENCE), Taken::Done(true)));
    assert!(settled(&budget));

    let Whole::Granted(lease) = budget.try_whole() else { panic!("an idle budget refused the lease") };
    let mut waiting = budget.run(|| 3_u8);
    std::thread::sleep(Duration::from_millis(30));
    assert!(waiting.pending(), "a task started while the kernel held the whole budget");
    drop(lease);
    assert!(matches!(waiting.wait(PATIENCE), Taken::Done(3)));
    assert_eq!(pool.close(PATIENCE), Closed::AllJoined);
}

/// Whether the kernel lease is granted to a call made now, given back at once.
fn kernel_granted(budget: &ThreadBudget) -> bool {
    matches!(budget.try_whole(), Whole::Granted(_))
}

/// THE ITEMS OF A WAVE CALL THE KERNEL ON ITS POOL: a map lending its rest grants the lease to every item, holds every
/// permit while it runs and gives them all back; a lending map beside other jobs computing lends nothing. Before the
/// lending map the parcels of a rebuild's wave ran on their own threads alone and the 16 permits of 19 they left free
/// stood idle.
#[test]
fn a_map_lending_its_rest_grants_the_kernel_lease_to_its_items() {
    let pool = ThreadPool::start(ThreadCount::new(4)).unwrap();
    let budget = pool.budget();
    let inside = budget.map_lending(vec![0_u8, 1], |_| (kernel_granted(&budget), budget.usage().held));
    for answer in inside {
        let (granted, held) = answer.unwrap();
        assert!(granted, "an item of a lending map was refused the kernel's pool");
        assert_eq!(held, 4, "a lending map left permits free for other work");
    }
    assert!(settled(&budget), "a lending map kept permits after it ended");
    assert!(kernel_granted(&budget), "the lease stayed lent after the map");

    // the map called from this thread, which holds no permit, as the window's thread calls: two jobs computing beside it
    let mut one = blocking_job(&budget);
    let mut two = blocking_job(&budget);
    held_at_least(&budget, 2);
    let beside = budget.map_lending(vec![0_u8, 1], |_| kernel_granted(&budget));
    assert!(
        beside.into_iter().all(|answer| !answer.unwrap()),
        "a lending map beside other jobs lent the kernel's pool"
    );
    one.release.send(()).unwrap();
    two.release.send(()).unwrap();
    assert!(matches!(one.ticket.wait(PATIENCE), Taken::Done(true)));
    assert!(matches!(two.ticket.wait(PATIENCE), Taken::Done(true)));
    assert!(settled(&budget));
    assert_eq!(pool.close(PATIENCE), Closed::AllJoined);
}

#[test]
fn a_thread_count_of_zero_is_one() {
    assert_eq!(ThreadCount::new(0), ThreadCount::ONE);
    assert_eq!(ThreadCount::new(4).get(), 4);
    assert!(ThreadCount::all_but_one().get() >= 1);
}

/// THE WHOLE BUDGET WAITED FOR: while two jobs compute, a lease asked with a patience is granted once one of them is
/// done within it, and refused when none is done before the patience runs out - a build that starts while a frame of
/// the view holds the permits waits that frame and runs on the kernel's pool, not on its own thread.
#[test]
fn the_kernel_lease_waited_for_is_granted_once_the_permits_come_back() {
    let pool = ThreadPool::start(ThreadCount::new(3)).unwrap();
    let budget = pool.budget();
    // the first job ends on its own a while after the lease is first asked for, the second when it is told
    let mut one = budget.run(|| {
        std::thread::sleep(Duration::from_millis(200));
        true
    });
    let mut two = blocking_job(&budget);
    held_at_least(&budget, 2);
    assert!(
        matches!(budget.whole_within(Duration::from_millis(30)), Whole::Busy),
        "two jobs computing all along, yet the lease waited for was granted"
    );
    let Whole::Granted(lease) = budget.whole_within(PATIENCE) else {
        panic!("a job done within the patience, yet the lease was refused")
    };
    drop(lease);
    two.release.send(()).unwrap();
    assert!(matches!(one.wait(PATIENCE), Taken::Done(true)));
    assert!(matches!(two.ticket.wait(PATIENCE), Taken::Done(true)));
    assert_eq!(pool.close(PATIENCE), Closed::AllJoined);
}
