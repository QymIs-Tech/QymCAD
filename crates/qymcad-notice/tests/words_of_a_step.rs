//! THE WORDS OF A STEP OUTLIVE THE REBUILD IT ASKS FOR: an applied step says what it made, naming it ("Done:
//! Extrusion", not a bare "Done"); the rebuild that step asks for ends, its notice made by `rebuild_said` and said on
//! the board by `rebuild_ended`. A rebuild that built what it was asked says nothing, so the line still names what the
//! step made; a rebuild that left a node unbuilt or unwound says so on the line; a failure that takes the step back
//! says, after the rebuild, what was taken back, and that stands over the rebuild's own words.
//!
//! The words the session gives a step made are its own; here they stand in under a key of the test.

use qymcad_doc::{IdAlloc, Node, Refusal, RefusalCode, RefusalPlace, StructureRefusal};
use qymcad_notice::{Notice, NoticeBoard, Source, rebuild_said};
use qymcad_phrase::{Arg, Phrase, Tone, key};
use qymcad_rebuild::{NodeFailure, RebuildEnd, RebuildReport};

/// What follows the end of the rebuild in the same action.
#[derive(Clone, Copy, Debug)]
enum After {
    /// Nothing.
    Nothing,
    /// The step is taken back and that is said.
    TakenBack,
}

/// Which notice the status line must show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shows {
    /// The step's words, naming what it made.
    Step,
    /// What the rebuild said at its end.
    Rebuild,
    /// What was taken back.
    TakenBack,
}

/// A row: how the rebuild ended, what follows, what the line shows and whether the rebuild has a line of its own.
struct Row {
    what: &'static str,
    report: RebuildReport,
    after: After,
    shows: Shows,
    rebuild_line: Option<Tone>,
}

/// What a made step says, naming the node: "Done: Extrusion".
fn step_made() -> Notice {
    let named = Phrase::new(key!("test-node-extrusion"));
    Notice { tone: Tone::Done, phrase: Phrase::new(key!("test-step-done")).with("what", Arg::Phrase(Box::new(named))) }
}

/// What a failure taking the step back says, naming the step.
fn taken_back() -> Notice {
    let named = Phrase::new(key!("test-node-extrusion"));
    Notice {
        tone: Tone::Error,
        phrase: Phrase::new(key!("test-rebuild-failed-undone")).with("what", Arg::Phrase(Box::new(named))),
    }
}

fn refusal() -> Refusal {
    Refusal { cause: RefusalCode::Structure(StructureRefusal::Root), at: RefusalPlace::Whole }
}

#[test]
fn the_end_of_a_rebuild_leaves_the_words_of_the_step_unless_it_has_something_to_say() {
    let mut ids = IdAlloc::past(1, None);
    let one_failed = vec![NodeFailure { node: ids.fresh::<Node>(), refusal: refusal() }];
    let rows = vec![
        Row {
            what: "a rebuild that built the step",
            report: RebuildReport { built: 1, ..RebuildReport::default() },
            after: After::Nothing,
            shows: Shows::Step,
            rebuild_line: None,
        },
        Row {
            what: "a quiet rebuild with nothing to build (grounding a part)",
            report: RebuildReport::default(),
            after: After::Nothing,
            shows: Shows::Step,
            rebuild_line: None,
        },
        Row {
            what: "a rebuild that left one node unbuilt",
            report: RebuildReport { built: 1, failed: one_failed, ..RebuildReport::default() },
            after: After::Nothing,
            shows: Shows::Rebuild,
            rebuild_line: Some(Tone::Warning),
        },
        Row {
            what: "a rebuild that unwound",
            report: RebuildReport { ended: RebuildEnd::Panicked, ..RebuildReport::default() },
            after: After::Nothing,
            shows: Shows::Rebuild,
            rebuild_line: Some(Tone::Error),
        },
        Row {
            what: "a rebuild that unwound for the step, which is taken back",
            report: RebuildReport { ended: RebuildEnd::Panicked, ..RebuildReport::default() },
            after: After::TakenBack,
            shows: Shows::TakenBack,
            rebuild_line: Some(Tone::Error),
        },
        Row {
            what: "a rebuild that could not run for the step, which is taken back",
            report: RebuildReport { ended: RebuildEnd::Failed { refusal: refusal() }, ..RebuildReport::default() },
            after: After::TakenBack,
            shows: Shows::TakenBack,
            rebuild_line: Some(Tone::Error),
        },
    ];
    let mut failures = Vec::new();
    for row in &rows {
        let mut board = NoticeBoard::new();
        board.new_event();
        board.say(step_made(), Source::Document);
        let ended = rebuild_said(&row.report);
        board.rebuild_ended(&row.report);
        match row.after {
            After::TakenBack => board.say(taken_back(), Source::Document),
            After::Nothing => {}
        }
        let want = match row.shows {
            Shows::Step => Some(step_made()),
            Shows::Rebuild => ended.clone(),
            Shows::TakenBack => Some(taken_back()),
        };
        let line = board.rebuild_line().map(|n| n.tone);
        if board.status() != want.as_ref() || line != row.rebuild_line {
            failures.push(format!(
                "{}: the line says {:?} (want {want:?}), the rebuild line {line:?} (want {:?})",
                row.what,
                board.status(),
                row.rebuild_line
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A rebuild that built one node and had nothing to say.
fn built_one() -> RebuildReport {
    RebuildReport { built: 1, ..RebuildReport::default() }
}

#[test]
fn a_rebuild_nobody_spoke_before_ends_with_done() {
    let mut board = NoticeBoard::new();
    // the first rebuild of a new document builds nothing and says nothing
    board.rebuild_ended(&RebuildReport::default());
    let at_start = board.status().cloned();
    board.new_event();
    let grounded = Notice { tone: Tone::Info, phrase: Phrase::new(key!("test-step-done")) };
    board.say(grounded.clone(), Source::Document);
    board.rebuild_ended(&built_one());
    let after_words = board.status().cloned();
    // the words were put back by the rebuild and are its own now: the next rebuild, asked for by nothing that spoke,
    // ends with "Done" rather than with old news; so does one after the rebuild's own words of a stop asked too late
    board.new_event();
    board.rebuild_ended(&built_one());
    let done = Notice { tone: Tone::Done, phrase: Phrase::new(key!("io-ready")) };
    let after_nothing = board.status().cloned();
    let stopping = Notice { tone: Tone::Info, phrase: Phrase::new(key!("io-rebuild-cancelling")) };
    board.say(stopping, Source::Rebuild);
    board.rebuild_ended(&built_one());
    let after_stopping = board.status().cloned();
    let kept = board.history().count();
    assert_eq!(at_start, None, "a rebuild of nothing on a new document said {at_start:?}");
    assert_eq!(after_words, Some(grounded), "the operation spoke, the rebuild it asked for ended and the line changed");
    assert_eq!(
        after_nothing,
        Some(done.clone()),
        "a rebuild nobody spoke before ended well and the line does not say Done"
    );
    assert_eq!(after_stopping, Some(done), "a rebuild that ended before its stop was read left {after_stopping:?}");
    assert_eq!(kept, 2, "the history keeps the line's Done as a thing told");
}
