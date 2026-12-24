//! THE VALUES DERIVED AND HOW LONG THEY ARE KEPT: one kept for the document is computed once and answers ever after;
//! one kept until another of its name - or of its name and subject - is asked is let go then, also while its job still
//! runs, and computed again when it is asked again; the job of one let go is told to stop, and one not started yet
//! computes nothing.

use std::any::Any;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use qymcad_kernel_port::Stop;
use qymcad_ops::{Derive, DeriveAsk, DerivedAnswer, DerivedFacts, Keeps, LastOf};
use qymcad_phrase::{Phrase, key};

use crate::bench::{Bench, Jobs};

/// How many times the values of a bench were computed.
#[derive(Default)]
struct Told {
    times: AtomicUsize,
}

impl Derive for Counted {
    fn derive(&self, _stop: &dyn Stop) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        self.told.times.fetch_add(1, Ordering::SeqCst);
        Ok(Arc::new(self.key))
    }
}

/// What computes the value of a key: the key itself.
struct Counted {
    key: u128,
    told: Arc<Told>,
}

/// The value of `key` asked to be kept as `keeps`, what computes it counted by `told`.
fn asked(bench: &Bench, key: u128, keeps: Keeps, told: &Arc<Told>) -> DerivedAnswer {
    let make = || -> Arc<dyn Derive> { Arc::new(Counted { key, told: Arc::clone(told) }) };
    let read = bench.session.read();
    read.facts().derived(&DeriveAsk { key, make: &make, keeps })
}

/// The value of `key` computed and read; who holds it from then on is the seat alone.
fn landed(bench: &mut Bench, key: u128, keeps: Keeps, told: &Arc<Told>) -> Weak<dyn Any + Send + Sync> {
    let _waiting = asked(bench, key, keeps, told);
    bench.settle();
    match asked(bench, key, keeps, told) {
        DerivedAnswer::Ready(value) => {
            assert_eq!(value.downcast_ref::<u128>(), Some(&key), "another value answers");
            Arc::downgrade(&value)
        }
        DerivedAnswer::Waiting | DerivedAnswer::Refused(_) | DerivedAnswer::Unfinished => panic!("{key} did not land"),
    }
}

#[test]
fn a_value_is_kept_for_the_document_or_until_another_of_its_name_is_asked() {
    let mut bench = Bench::new("derived-kept");
    let told = Arc::new(Told::default());
    let path = landed(&mut bench, 1, Keeps::Document, &told);
    let first = landed(&mut bench, 2, Keeps::Last("run"), &told);
    let other = landed(&mut bench, 3, Keeps::Last("other"), &told);
    assert!(first.upgrade().is_some(), "a value of another name lets it go");
    let second = landed(&mut bench, 4, Keeps::Last("run"), &told);
    assert!(first.upgrade().is_none(), "the value before it is still held");
    for (name, held) in [("the path", &path), ("the other", &other), ("the second", &second)] {
        assert!(held.upgrade().is_some(), "{name} is let go");
    }
    assert_eq!(told.times.load(Ordering::SeqCst), 4, "a value is computed more than once");
    let _again = landed(&mut bench, 2, Keeps::Last("run"), &told);
    assert_eq!(told.times.load(Ordering::SeqCst), 5, "a value let go is not computed again");
}

#[test]
fn a_value_kept_for_its_subject_lets_go_only_the_one_before_of_that_subject() {
    let mut bench = Bench::new("derived-kept-of");
    let told = Arc::new(Told::default());
    let of = |subject: u128| Keeps::LastOf(LastOf { name: "rest", of: subject });
    let one = landed(&mut bench, 1, of(7), &told);
    let other = landed(&mut bench, 2, of(8), &told);
    let alone = landed(&mut bench, 3, Keeps::Last("rest"), &told);
    assert!(one.upgrade().is_some(), "a value of another subject, or of its name alone, lets it go");
    let again = landed(&mut bench, 4, of(7), &told);
    assert!(one.upgrade().is_none(), "the value before it of the same subject is still held");
    for held in [&other, &alone, &again] {
        assert!(held.upgrade().is_some(), "a value of another subject is let go");
    }
    assert_eq!(told.times.load(Ordering::SeqCst), 4, "a value is computed more than once");
}

/// A VALUE KEPT WHILE IT IS ASKED stands however many others are asked beside it, for as long as somebody asks; asked
/// by nobody for longer than ten seconds it is let go, and one asked for the document too stands on.
#[test]
fn a_value_kept_while_it_is_asked_is_let_go_once_nobody_asks_for_it() {
    let mut bench = Bench::new("derived-while-asked");
    let told = Arc::new(Told::default());
    let one = landed(&mut bench, 1, Keeps::WhileAsked, &told);
    let other = landed(&mut bench, 2, Keeps::WhileAsked, &told);
    let path = landed(&mut bench, 3, Keeps::WhileAsked, &told);
    let _kept = asked(&bench, 3, Keeps::Document, &told);
    let start = Instant::now();
    for seconds in 0..40 {
        let _tick = bench.session.tick(start + Duration::from_secs(seconds));
        let answer = asked(&bench, 1, Keeps::WhileAsked, &told);
        assert!(matches!(answer, DerivedAnswer::Ready(_)), "{seconds} s: a value asked every second is let go");
        assert!(seconds > 5 || other.upgrade().is_some(), "{seconds} s: a value is let go at once");
    }
    assert!(other.upgrade().is_none(), "a value nobody asked for in 40 s is still held");
    assert!(path.upgrade().is_some(), "a value kept for the document is let go");
    for seconds in 40..60 {
        let _tick = bench.session.tick(start + Duration::from_secs(seconds));
    }
    assert!(one.upgrade().is_none(), "a value nobody asks for any more is still held");
    assert_eq!(told.times.load(Ordering::SeqCst), 3, "a value is computed more than once");
}

#[test]
fn a_value_let_go_while_its_job_runs_is_dropped_as_it_lands_and_answers_when_asked_again_before() {
    for back in [1_u128, 2] {
        let mut bench = Bench::with_jobs("derived-running", Jobs::OnWorkers);
        let told = Arc::new(Told::default());
        let hold = bench.hold_workers();
        let keeps = Keeps::Last("run");
        let _first = asked(&bench, 1, keeps, &told);
        let _started = bench.session.tick(Instant::now());
        let _second = asked(&bench, 2, keeps, &told);
        let _started = bench.session.tick(Instant::now());
        // asked back and forth, the one asked last is the one kept
        let _last = asked(&bench, back, keeps, &told);
        let _stopped = bench.session.tick(Instant::now());
        drop(hold);
        bench.settle();
        assert!(
            matches!(asked(&bench, back, keeps, &told), DerivedAnswer::Ready(_)),
            "{back} asked last does not stand"
        );
        assert_eq!(told.times.load(Ordering::SeqCst), 1, "{back}: a value let go before its job started is computed");
    }
}

/// A derivation that refuses, each of its times counted.
struct Refusing {
    told: Arc<Told>,
}

impl Derive for Refusing {
    fn derive(&self, _stop: &dyn Stop) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        self.told.times.fetch_add(1, Ordering::SeqCst);
        Err(Phrase::new(key!("session-copy-kernel-refused")))
    }
}

/// A VALUE REFUSED IS TOLD REFUSED UNTIL IT IS LET GO, and computed anew after: a refusal of a moment does not stand
/// for good. One computed is not let go by it.
#[test]
fn a_value_refused_is_computed_anew_once_it_is_let_go_and_a_value_computed_stands() {
    let mut bench = Bench::new("derived-refused");
    let told = Arc::new(Told::default());
    let make = || -> Arc<dyn Derive> { Arc::new(Refusing { told: Arc::clone(&told) }) };
    let ask = |bench: &Bench| {
        let asked = DeriveAsk { key: 1, make: &make, keeps: Keeps::Document };
        bench.session.read().facts().derived(&asked)
    };
    for times in 1..=2 {
        assert!(matches!(ask(&bench), DerivedAnswer::Waiting), "{times}: it is not computed anew");
        bench.settle();
        assert!(matches!(ask(&bench), DerivedAnswer::Refused(_)), "{times}: the refusal is not told");
        assert_eq!(told.times.load(Ordering::SeqCst), times);
        bench.session.read().facts().forget_failed(1);
    }
    let _value = landed(&mut bench, 2, Keeps::Document, &told);
    bench.session.read().facts().forget_failed(2);
    assert!(matches!(asked(&bench, 2, Keeps::Document, &told), DerivedAnswer::Ready(_)), "a value computed is let go");
}

/// How long a derivation waits to be told to stop, and a check for it to start.
const TOLD_WITHIN: Duration = Duration::from_secs(60);

/// What a derivation that runs until it is told to stop leaves behind.
#[derive(Default)]
struct Watched {
    started: AtomicBool,
    stopped: AtomicBool,
}

/// A derivation that runs until it is told to stop, [`TOLD_WITHIN`] at most.
struct Long {
    seen: Arc<Watched>,
}

impl Derive for Long {
    fn derive(&self, stop: &dyn Stop) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        self.seen.started.store(true, Ordering::SeqCst);
        let until = Instant::now() + TOLD_WITHIN;
        while !stop.asked() && Instant::now() < until {
            std::thread::yield_now();
        }
        self.seen.stopped.store(stop.asked(), Ordering::SeqCst);
        Ok(Arc::new(0_u128))
    }
}

/// THE JOB OF A VALUE LET GO WHILE IT RUNS IS TOLD TO STOP, and what it gives is dropped: a value of the name asked
/// next lands, and the one let go is asked anew.
#[test]
fn the_running_job_of_a_value_let_go_is_told_to_stop_and_what_it_gives_answers_nobody() {
    let mut bench = Bench::with_jobs("derived-stopped", Jobs::OnWorkers);
    let keeps = Keeps::Last("run");
    let seen = Arc::new(Watched::default());
    let make = || -> Arc<dyn Derive> { Arc::new(Long { seen: Arc::clone(&seen) }) };
    let _waiting = bench.session.read().facts().derived(&DeriveAsk { key: 1, make: &make, keeps });
    let _started = bench.session.tick(Instant::now());
    let until = Instant::now() + TOLD_WITHIN;
    while !seen.started.load(Ordering::SeqCst) {
        assert!(Instant::now() < until, "GUARD: the derivation does not start");
        std::thread::yield_now();
    }
    let told = Arc::new(Told::default());
    let _next = landed(&mut bench, 2, keeps, &told);
    assert!(seen.stopped.load(Ordering::SeqCst), "the job of the value let go is not told to stop");
    // asked again it is computed by a job of its own: what the stopped one gave does not stand for it
    let _again = landed(&mut bench, 1, keeps, &told);
    assert_eq!(told.times.load(Ordering::SeqCst), 2, "a value is not computed as it is asked");
}

/// A VALUE KEPT FOR THE DOCUMENT IS NEVER LET GO BY A NAME IT WAS ALSO ASKED UNDER, the order of the two asks either
/// way: a key asked kept for the document and kept last of a subject outlives the next key of that subject, and is not
/// computed again.
#[test]
fn a_value_kept_for_the_document_outlives_the_next_key_of_a_subject_it_was_also_kept_under() {
    let draft = Keeps::LastOf(LastOf { name: "draft", of: 1 });
    for document_first in [true, false] {
        let mut bench = Bench::new("derived-kept-both");
        let told = Arc::new(Told::default());
        let order = if document_first { [Keeps::Document, draft] } else { [draft, Keeps::Document] };
        let mut held = Vec::new();
        for keeps in order {
            held.push(landed(&mut bench, 1, keeps, &told));
        }
        let _next = landed(&mut bench, 2, draft, &told);
        assert!(held.iter().all(|one| one.upgrade().is_some()), "document first {document_first}: the value is let go");
        let _again = landed(&mut bench, 1, Keeps::Document, &told);
        assert_eq!(told.times.load(Ordering::SeqCst), 2, "document first {document_first}: computed again");
    }
}

/// A VALUE TWO SUBJECTS OF ONE NAME ASK STAYS WHILE ONE OF THEM ASKS IT: the stock the draft of a tool finds is the one
/// its operation finds once applied, under one key.
#[test]
fn a_value_two_subjects_share_is_let_go_when_neither_asks_it() {
    let mut bench = Bench::new("derived-kept-shared");
    let told = Arc::new(Told::default());
    let of = |subject: u128| Keeps::LastOf(LastOf { name: "stock", of: subject });
    let draft = landed(&mut bench, 1, of(1), &told);
    let _operation = landed(&mut bench, 1, of(2), &told);
    let _next = landed(&mut bench, 3, of(1), &told);
    assert!(draft.upgrade().is_some(), "the next draft lets the value of the operation go");
    let _changed = landed(&mut bench, 4, of(2), &told);
    assert!(draft.upgrade().is_none(), "a value nobody asks is held");
    assert_eq!(told.times.load(Ordering::SeqCst), 3, "a value is computed more than once");
}

/// A VALUE ASKED BY ITS KEY ALONE ANSWERS AS IT STANDS, and one never asked is neither noted nor computed; asked so to
/// be kept for the document, it outlives the next key of the subject it was first kept under.
#[test]
fn a_value_known_answers_by_its_key_and_one_never_asked_is_not_noted() {
    let mut bench = Bench::new("derived-known");
    let told = Arc::new(Told::default());
    let draft = Keeps::LastOf(LastOf { name: "draft", of: 1 });
    let known = |bench: &Bench, key: u128| bench.session.read().facts().derived_known(key, Keeps::Document);
    assert!(known(&bench, 1).is_none(), "a key never asked answers");
    bench.settle();
    assert!(known(&bench, 1).is_none(), "a key asked of what is known is noted");
    let _waiting = asked(&bench, 1, draft, &told);
    assert!(matches!(known(&bench, 1), Some(DerivedAnswer::Waiting)), "one on its way");
    bench.settle();
    let held = match known(&bench, 1) {
        Some(DerivedAnswer::Ready(value)) => Arc::downgrade(&value),
        _ => panic!("one landed does not answer"),
    };
    let _next = landed(&mut bench, 2, draft, &told);
    assert!(held.upgrade().is_some(), "kept for the document it is let go by the next of its subject");
    assert_eq!(told.times.load(Ordering::SeqCst), 2, "a value is computed more than once");
}
