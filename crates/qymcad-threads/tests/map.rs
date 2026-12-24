//! The map gives its answers in the order of the items, the same on any budget, and an item that unwinds is a typed
//! failure of that item alone.

use std::time::Duration;

use qymcad_phrase::{MessageKey, Said, Tone};
use qymcad_threads::{
    Closed, Handed, ItemFailed, ServiceName, StartRefused, ThreadCount, ThreadPool, map_dealt, map_until,
};

/// How long a check waits for the workers at the end.
const PATIENCE: Duration = Duration::from_secs(20);

/// A work whose time depends on the item, so threads finish out of order.
fn uneven(value: u64) -> u64 {
    std::thread::sleep(Duration::from_micros((value * 37) % 400));
    value * value + 1
}

#[test]
fn answers_come_in_the_order_of_the_items_and_are_the_same_on_any_budget() {
    let items: Vec<u64> = (0..300).collect();
    let expected: Vec<u64> = items.iter().map(|value| value * value + 1).collect();
    for threads in [1, 2, 4, 7] {
        let pool = ThreadPool::start(ThreadCount::new(threads)).unwrap();
        let budget = pool.budget();
        for _ in 0..3 {
            let answers: Vec<u64> =
                budget.map(items.clone(), uneven).into_iter().map(|answer| answer.unwrap()).collect();
            assert_eq!(answers, expected, "on a budget of {threads}");
        }
        assert_eq!(pool.close(PATIENCE), Closed::AllJoined);
    }
}

#[test]
fn a_map_of_borrowed_items_reads_the_callers_data() {
    let pool = ThreadPool::start(ThreadCount::new(3)).unwrap();
    let budget = pool.budget();
    let words = [String::from("one"), String::from("three"), String::from("seven")];
    let answers = budget.map(words.iter().collect(), |word: &String| word.len());
    let lengths: Vec<usize> = answers.into_iter().map(|answer| answer.unwrap()).collect();
    assert_eq!(lengths, vec![3, 5, 5]);
    let none = budget.map(Vec::<u8>::new(), |value| value);
    assert!(none.is_empty(), "a map of no items answered {none:?}");
    assert_eq!(pool.close(PATIENCE), Closed::AllJoined);
}

#[test]
fn an_item_that_unwinds_is_a_panicked_failure_and_the_others_keep_their_answers() {
    let pool = ThreadPool::start(ThreadCount::new(3)).unwrap();
    let budget = pool.budget();
    let items: Vec<u32> = (0..10).collect();
    let answers = budget.map(items, |value| {
        assert!(value != 3 && value != 8, "an item that unwinds");
        value + 100
    });
    for (index, answer) in answers.iter().enumerate() {
        match index {
            3 | 8 => assert_eq!(*answer, Err(ItemFailed::Panicked { index })),
            _ => assert_eq!(*answer, Ok(u32::try_from(index).unwrap() + 100)),
        }
    }
    assert_eq!(budget.usage().held, 0, "a helper whose item unwound kept its permit");
    assert_eq!(pool.close(PATIENCE), Closed::AllJoined);
}

#[test]
fn every_failure_of_the_budget_has_its_key_and_is_an_error() {
    let failures: Vec<Box<dyn Said>> = vec![
        Box::new(StartRefused::NoThread { asked: ThreadCount::new(4) }),
        Box::new(StartRefused::NoService { name: ServiceName::new("resource-watcher") }),
        Box::new(ItemFailed::Panicked { index: 0 }),
        Box::new(ItemFailed::Unanswered { index: 2 }),
    ];
    let mut keys = Vec::new();
    for failure in &failures {
        let MessageKey::Builtin(key) = failure.phrase().key else { panic!("a built-in failure with a plugin key") };
        assert!(key.as_str().starts_with("threads-"), "{}", key.as_str());
        assert_eq!(failure.tone(), Tone::Error);
        keys.push(key.as_str());
    }
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), failures.len(), "two failures share a key");
}

#[test]
fn light_items_are_answered_in_their_order_whatever_the_budget_the_count_and_the_shortest_run() {
    for threads in [1, 3, 8] {
        let pool = ThreadPool::start(ThreadCount::new(threads)).unwrap();
        let budget = pool.budget();
        for count in [0_u64, 1, 15, 16, 31, 32, 33, 1000] {
            let items: Vec<u64> = (0..count).collect();
            let expected: Vec<u64> = items.iter().map(|value| value * value + 1).collect();
            for least in [0, 1, 16, 5000] {
                let answers = qymcad_threads::map_on(Some(&budget), &items, least, |value| value * value + 1);
                assert_eq!(answers, expected, "{count} items in runs of {least} on a budget of {threads}");
            }
        }
        assert_eq!(pool.close(PATIENCE), Closed::AllJoined);
    }
}

#[test]
fn a_long_list_of_light_items_is_worked_on_more_than_the_calling_thread() {
    let pool = ThreadPool::start(ThreadCount::new(4)).unwrap();
    let items: Vec<u64> = (0..400).collect();
    let on = qymcad_threads::map_on(Some(&pool.budget()), &items, 1, |value| {
        let _done = uneven(*value);
        std::thread::current().id()
    });
    let threads: std::collections::HashSet<_> = on.into_iter().collect();
    assert!(threads.len() > 1, "every item was worked on one thread");
    assert_eq!(pool.close(PATIENCE), Closed::AllJoined);
}

/// Every way items are handed out, the heaviest by `weight`, by its name.
fn every_way(weight: &dyn Fn(&u64) -> f64) -> [Way<'_>; 3] {
    [
        Way { name: "in runs", handed: Handed::InRuns },
        Way { name: "one by one", handed: Handed::OneByOne },
        Way { name: "the heaviest first", handed: Handed::Heaviest(weight) },
    ]
}

/// A way items are handed out.
struct Way<'a> {
    name: &'static str,
    handed: Handed<'a, u64>,
}

#[test]
fn items_handed_out_in_any_way_are_answered_in_their_order_on_any_budget() {
    let weight = |value: &u64| f64::from(u32::try_from(value * 7 % 11).unwrap());
    for threads in [None, Some(1), Some(2), Some(5)] {
        let pool = threads.map(|threads| ThreadPool::start(ThreadCount::new(threads)).unwrap());
        let budget = pool.as_ref().map(ThreadPool::budget);
        for count in [0_u64, 1, 2, 31, 32, 33, 200] {
            let items: Vec<u64> = (0..count).collect();
            let expected: Vec<u64> = items.iter().map(|value| value * value + 1).collect();
            for Way { name, handed } in every_way(&weight) {
                let answers = map_dealt(budget.as_ref(), &items, handed, |value| uneven(*value));
                assert_eq!(answers, expected, "{count} items {name} on a budget of {threads:?}");
            }
        }
    }
}

#[test]
fn the_heaviest_items_are_begun_first() {
    let pool = ThreadPool::start(ThreadCount::new(1)).unwrap();
    let budget = pool.budget();
    let begun = std::sync::Mutex::new(Vec::new());
    let items = [3_u64, 9, 1, 7, 5];
    let weight = |value: &u64| f64::from(u32::try_from(*value).unwrap());
    let _answers = map_dealt(Some(&budget), &items, Handed::Heaviest(&weight), |value| {
        begun.lock().unwrap().push(*value);
        std::thread::sleep(Duration::from_millis(20));
    });
    // the caller and one helper take them two by two
    let begun = begun.into_inner().unwrap();
    assert!(begun[..2].contains(&9), "the heaviest was not among the first: {begun:?}");
    assert!(begun[3..].contains(&1), "the lightest was not among the last: {begun:?}");
}

#[test]
fn a_map_wanted_no_more_answers_nothing_and_leaves_items_unworked() {
    for threads in [None, Some(1), Some(4)] {
        let pool = threads.map(|threads| ThreadPool::start(ThreadCount::new(threads)).unwrap());
        let budget = pool.as_ref().map(ThreadPool::budget);
        let worked = std::sync::atomic::AtomicUsize::new(0);
        let asked = std::cell::Cell::new(0);
        let stopped = || {
            asked.set(asked.get() + 1);
            asked.get() > 3
        };
        let items: Vec<u64> = (0..2000).collect();
        let answer = map_until(budget.as_ref(), &items, Handed::OneByOne, &stopped, |_| {
            std::thread::sleep(Duration::from_micros(200));
            worked.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        });
        assert!(answer.is_none(), "a map given up answered on a budget of {threads:?}");
        let worked = worked.into_inner();
        assert!(worked < items.len() / 2, "{worked} items worked after the map was given up");
        let usage = budget.map(|budget| budget.usage().held);
        assert!(usage.unwrap_or(0) == 0, "a map given up kept {usage:?} permits");
    }
}
