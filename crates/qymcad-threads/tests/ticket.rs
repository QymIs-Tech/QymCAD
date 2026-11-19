//! The ticket rule, as a table over how an asker leaves a call and how the answer comes: on time, late (kept for the
//! next look or handed back), abandoned before the work runs or while it runs, or never answered; and the lane over
//! every input asked after another, with the numbers of the calls rising.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use qymcad_threads::{
    Asked, CallNumber, Delivered, Heard, IfLate, InLane, Lane, Numbers, Taken, ThreadCount, ThreadPool, call, heard,
};

/// How the asker leaves the call before the answer comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asker {
    /// It waits for it.
    Waits,
    /// Its bounded wait runs out first.
    GoesLate,
    /// It moves on.
    Abandons,
}

/// How the answer comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    /// Delivered, a late one kept.
    Kept,
    /// Delivered, a late one handed back.
    HandedBack,
    /// Never: the reply is dropped.
    Never,
}

/// What the asker and the replier see.
#[derive(Debug, PartialEq, Eq)]
struct Seen {
    /// How the replier read the call before answering: `abandoned`, `late` or `awaited`.
    replier: &'static str,
    /// What became of the answer, as its replier hears it (`None` when never delivered).
    delivered: Option<&'static str>,
    /// What the asker reads afterwards (`None` when it abandoned and reads nothing).
    taken: Option<&'static str>,
}

fn delivered_name(delivered: &Delivered<u32>) -> &'static str {
    match delivered {
        Delivered::OnTime => "on time",
        Delivered::KeptLate => "kept late",
        Delivered::HandedBack(7) => "handed back",
        Delivered::HandedBack(_) => "handed back another",
        Delivered::Unwanted => "unwanted",
    }
}

fn taken_name(taken: &Taken<u32>) -> &'static str {
    match taken {
        Taken::Pending => "pending",
        Taken::Done(7) => "done",
        Taken::Done(_) => "done another",
        Taken::Panicked => "panicked",
        Taken::Dropped => "dropped",
        Taken::Gone => "gone",
    }
}

fn run(asker: Asker, answer: Answer) -> Seen {
    let made = call::<u32>();
    let mut ticket = made.ticket;
    let reply = made.reply;
    let mut kept = None;
    match asker {
        Asker::Waits => kept = Some(ticket),
        Asker::GoesLate => {
            assert!(matches!(ticket.wait(Duration::from_millis(1)), Taken::Pending), "nothing answered yet");
            assert!(ticket.is_late(), "a wait that ran out leaves the ticket late");
            kept = Some(ticket);
        }
        Asker::Abandons => ticket.abandon(),
    }
    let replier = if reply.abandoned() {
        "abandoned"
    } else if reply.went_late() {
        "late"
    } else {
        "awaited"
    };
    let delivered = match answer {
        Answer::Kept => Some(delivered_name(&reply.deliver(7, IfLate::Kept))),
        Answer::HandedBack => Some(delivered_name(&reply.deliver(7, IfLate::HandedBack))),
        Answer::Never => {
            drop(reply);
            None
        }
    };
    let taken = kept.map(|mut ticket| taken_name(&ticket.try_take()));
    Seen { replier, delivered, taken }
}

#[test]
fn every_way_an_asker_leaves_a_call_meets_every_way_its_answer_comes() {
    let seen = |replier, delivered, taken| Seen { replier, delivered, taken };
    let table = [
        (Asker::Waits, Answer::Kept, seen("awaited", Some("on time"), Some("done"))),
        (Asker::Waits, Answer::HandedBack, seen("awaited", Some("on time"), Some("done"))),
        (Asker::Waits, Answer::Never, seen("awaited", None, Some("dropped"))),
        (Asker::GoesLate, Answer::Kept, seen("late", Some("kept late"), Some("done"))),
        (Asker::GoesLate, Answer::HandedBack, seen("late", Some("handed back"), Some("gone"))),
        (Asker::GoesLate, Answer::Never, seen("late", None, Some("dropped"))),
        (Asker::Abandons, Answer::Kept, seen("abandoned", Some("unwanted"), None)),
        (Asker::Abandons, Answer::HandedBack, seen("abandoned", Some("unwanted"), None)),
        (Asker::Abandons, Answer::Never, seen("abandoned", None, None)),
    ];
    let mut failures = Vec::new();
    for (asker, answer, expected) in table {
        let got = run(asker, answer);
        if got != expected {
            failures.push(format!("{asker:?} x {answer:?}: {got:?}, expected {expected:?}"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn a_task_of_the_pool_abandoned_while_queued_is_never_run_and_the_others_are() {
    let pool = ThreadPool::start(ThreadCount::new(1)).expect("the pool starts");
    let budget = pool.budget();
    let ran = Arc::new(AtomicUsize::new(0));
    // The one worker is held by a first task while the next are queued; every second one is abandoned.
    let (release, waits) = std::sync::mpsc::channel::<()>();
    let mut first = budget.run(move || waits.recv().is_ok());
    let mut kept = Vec::new();
    for at in 0..6 {
        let counted = Arc::clone(&ran);
        let ticket = budget.run(move || counted.fetch_add(1, Ordering::SeqCst));
        if at % 2 == 0 { ticket.abandon() } else { kept.push(ticket) }
    }
    release.send(()).expect("the first task waits");
    assert!(matches!(first.wait(Duration::from_secs(20)), Taken::Done(true)), "the first task ran");
    for ticket in &mut kept {
        assert!(matches!(ticket.wait(Duration::from_secs(20)), Taken::Done(_)), "a kept task ran");
    }
    let _closed = pool.close(Duration::from_secs(20));
    assert_eq!(ran.load(Ordering::SeqCst), kept.len(), "only the tasks still wanted ran");
}

#[test]
fn a_lane_waits_for_the_call_of_the_same_input_and_drops_the_call_of_another() {
    let numbers = Numbers::new();
    let lane: Lane<&str, CallNumber> = Lane::new();
    assert!(matches!(lane.take_same(&"a"), InLane::Empty), "an empty lane awaits nothing");
    let first = numbers.next();
    assert!(lane.keep(Asked { input: "a", held: first }).is_none(), "an empty lane keeps the call");
    match lane.take_same(&"a") {
        InLane::Same(asked) => {
            assert_eq!(asked.held, first, "the same input finds its call");
            assert!(lane.keep(asked).is_none(), "the call is kept again");
        }
        InLane::Other(_) | InLane::Empty => panic!("the call of the same input is awaited"),
    }
    match lane.take_same(&"b") {
        InLane::Other(stale) => assert_eq!(stale.held, first, "another input hands the stale call back"),
        InLane::Same(_) | InLane::Empty => panic!("the call of another input is stale"),
    }
    let second = numbers.next();
    let third = numbers.next();
    assert!(first < second && second < third, "the numbers rise");
    assert!(lane.keep(Asked { input: "b", held: third }).is_none(), "the newer call takes the lane");
    let pushed_out = lane.keep(Asked { input: "a", held: second });
    assert_eq!(pushed_out.map(|asked| asked.held), Some(second), "a late call does not push out a newer one");
    for (awaited, answer, expected) in
        [(Some(third), third, Heard::Awaited), (Some(third), second, Heard::Stale), (None, third, Heard::Stale)]
    {
        assert_eq!(heard(awaited.as_ref(), &answer), expected, "{awaited:?} hears {answer:?}");
    }
}
