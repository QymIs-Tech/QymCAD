//! The board: what the status line, the rebuild line, the latest event and the history hold after a sequence of
//! notices said across actions of the person.

use qymcad_doc::{Fault, FaultCode, FaultFacts, FaultPlace};
use qymcad_notice::{HISTORY_LIMIT, Notice, NoticeBoard, Source, Told};
use qymcad_phrase::{Arg, Key, Phrase, Said, Tone, key};

/// One thing that happens to a board.
#[derive(Clone, Copy)]
enum Step {
    /// A notice is said.
    Say(Spoken),
    /// The person acts.
    Act,
}

/// A notice to say, by its key, tone and source.
#[derive(Clone, Copy)]
struct Spoken {
    key: Key,
    tone: Tone,
    source: Source,
}

const fn say(key: Key, tone: Tone, source: Source) -> Step {
    Step::Say(Spoken { key, tone, source })
}

/// What the board must hold after a row's steps.
struct Row {
    name: &'static str,
    steps: &'static [Step],
    status: Option<Key>,
    last_event: &'static [Key],
    rebuild_line: Option<Key>,
}

fn notice(key: Key, tone: Tone) -> Notice {
    Notice { tone, phrase: Phrase::new(key) }
}

fn run(steps: &[Step]) -> NoticeBoard {
    let mut board = NoticeBoard::new();
    for step in steps {
        match step {
            Step::Say(said) => board.say(notice(said.key, said.tone), said.source),
            Step::Act => board.new_event(),
        }
    }
    board
}

fn key_of(notice: &Notice) -> Key {
    match &notice.phrase.key {
        qymcad_phrase::MessageKey::Builtin(key) => *key,
        qymcad_phrase::MessageKey::Plugin(plugin) => panic!("a plugin key on the board: {plugin:?}"),
    }
}

const NEWER: Key = key!("test-autosave-newer");
const LOADED: Key = key!("test-project-loaded");
const SAVED: Key = key!("test-saved");
const REFUSED: Key = key!("test-refused");
const FAILED: Key = key!("test-failed");
const HINT: Key = key!("test-hint");
const REBUILT: Key = key!("test-rebuilt");
const REBUILD_FAILED: Key = key!("test-rebuild-failed");
const STEP_DONE: Key = key!("test-step-done");
const MOVED: Key = key!("test-moved");

const ROWS: &[Row] = &[
    Row { name: "an empty board", steps: &[], status: None, last_event: &[], rebuild_line: None },
    Row {
        name: "one notice",
        steps: &[say(HINT, Tone::Info, Source::Program)],
        status: Some(HINT),
        last_event: &[HINT],
        rebuild_line: None,
    },
    Row {
        name: "a warning then information of the same load: the warning stays (#310)",
        steps: &[say(NEWER, Tone::Warning, Source::File), say(LOADED, Tone::Info, Source::File)],
        status: Some(NEWER),
        last_event: &[NEWER, LOADED],
        rebuild_line: None,
    },
    Row {
        name: "information then a warning: the warning takes the line",
        steps: &[say(LOADED, Tone::Info, Source::File), say(NEWER, Tone::Warning, Source::File)],
        status: Some(NEWER),
        last_event: &[NEWER, LOADED],
        rebuild_line: None,
    },
    Row {
        name: "two of one tone: the later takes the line",
        steps: &[say(HINT, Tone::Info, Source::Tool), say(LOADED, Tone::Info, Source::File)],
        status: Some(LOADED),
        last_event: &[LOADED, HINT],
        rebuild_line: None,
    },
    Row {
        name: "every tone in rising order: heaviest first",
        steps: &[
            say(HINT, Tone::Info, Source::Program),
            say(SAVED, Tone::Done, Source::File),
            say(NEWER, Tone::Warning, Source::File),
            say(REFUSED, Tone::Refusal, Source::Document),
            say(FAILED, Tone::Error, Source::Window),
        ],
        status: Some(FAILED),
        last_event: &[FAILED, REFUSED, NEWER, SAVED, HINT],
        rebuild_line: None,
    },
    Row {
        name: "every tone in falling order: heaviest first",
        steps: &[
            say(FAILED, Tone::Error, Source::Window),
            say(REFUSED, Tone::Refusal, Source::Document),
            say(NEWER, Tone::Warning, Source::File),
            say(SAVED, Tone::Done, Source::File),
            say(HINT, Tone::Info, Source::Program),
        ],
        status: Some(FAILED),
        last_event: &[FAILED, REFUSED, NEWER, SAVED, HINT],
        rebuild_line: None,
    },
    Row {
        name: "the tool's words of a step take the place of the document's word of it",
        steps: &[say(STEP_DONE, Tone::Done, Source::Document), say(MOVED, Tone::Info, Source::Step)],
        status: Some(MOVED),
        last_event: &[MOVED],
        rebuild_line: None,
    },
    Row {
        name: "the document's word of a step said after the tool's words of it stays off the line",
        steps: &[say(MOVED, Tone::Info, Source::Step), say(STEP_DONE, Tone::Done, Source::Document)],
        status: Some(MOVED),
        last_event: &[MOVED],
        rebuild_line: None,
    },
    Row {
        name: "the tool's words of a step leave a warning and another action's done standing",
        steps: &[
            say(STEP_DONE, Tone::Done, Source::Document),
            Step::Act,
            say(NEWER, Tone::Warning, Source::File),
            say(SAVED, Tone::Done, Source::File),
            say(MOVED, Tone::Info, Source::Step),
        ],
        status: Some(NEWER),
        last_event: &[NEWER, SAVED, MOVED],
        rebuild_line: None,
    },
    Row {
        name: "a refusal then done: the refusal stays",
        steps: &[say(REFUSED, Tone::Refusal, Source::Document), say(SAVED, Tone::Done, Source::File)],
        status: Some(REFUSED),
        last_event: &[REFUSED, SAVED],
        rebuild_line: None,
    },
    Row {
        name: "a new action that says something takes the line: an error of the last action does not hide the next",
        steps: &[say(FAILED, Tone::Error, Source::Document), Step::Act, say(HINT, Tone::Info, Source::Tool)],
        status: Some(HINT),
        last_event: &[HINT],
        rebuild_line: None,
    },
    Row {
        name: "a new action with nothing said leaves the last words on the line",
        steps: &[say(NEWER, Tone::Warning, Source::File), Step::Act],
        status: Some(NEWER),
        last_event: &[],
        rebuild_line: None,
    },
    Row {
        name: "actions that say nothing keep the words of the last one that did",
        steps: &[
            say(REFUSED, Tone::Refusal, Source::Tool),
            Step::Act,
            say(HINT, Tone::Info, Source::Tool),
            Step::Act,
            Step::Act,
        ],
        status: Some(HINT),
        last_event: &[],
        rebuild_line: None,
    },
    Row {
        name: "the rebuild ended after the action says on the status line",
        steps: &[say(HINT, Tone::Info, Source::Tool), Step::Act, say(REBUILT, Tone::Done, Source::Rebuild)],
        status: Some(REBUILT),
        last_event: &[],
        rebuild_line: Some(REBUILT),
    },
    Row {
        name: "the rebuild has its own line, stays out of the event and gives way to the next words",
        steps: &[say(REBUILT, Tone::Done, Source::Rebuild), say(HINT, Tone::Info, Source::Tool)],
        status: Some(HINT),
        last_event: &[HINT],
        rebuild_line: Some(REBUILT),
    },
    Row {
        name: "the rebuild line stays across actions",
        steps: &[say(REBUILD_FAILED, Tone::Error, Source::Rebuild), Step::Act, Step::Act],
        status: Some(REBUILD_FAILED),
        last_event: &[],
        rebuild_line: Some(REBUILD_FAILED),
    },
    Row {
        name: "the next rebuild replaces the rebuild line, whatever the tones",
        steps: &[
            say(REBUILD_FAILED, Tone::Error, Source::Rebuild),
            Step::Act,
            say(REBUILT, Tone::Done, Source::Rebuild),
        ],
        status: Some(REBUILT),
        last_event: &[],
        rebuild_line: Some(REBUILT),
    },
];

#[test]
fn the_board_holds_the_heaviest_notice_of_the_latest_event_on_the_status_line() {
    let mut failures = Vec::new();
    for row in ROWS {
        let board = run(row.steps);
        let status = board.status().map(key_of);
        let last_event: Vec<Key> = board.last_event().iter().map(key_of).collect();
        let rebuild_line = board.rebuild_line().map(key_of);
        if status != row.status || last_event != row.last_event || rebuild_line != row.rebuild_line {
            failures.push(format!(
                "{}: status {status:?} (want {:?}), last event {last_event:?} (want {:?}), rebuild line \
                 {rebuild_line:?} (want {:?})",
                row.name, row.status, row.last_event, row.rebuild_line
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn a_warning_of_a_load_is_not_overwritten_by_the_project_is_loaded() {
    let mut board = NoticeBoard::new();
    board.new_event();
    board.say(notice(NEWER, Tone::Warning), Source::File);
    board.say(notice(LOADED, Tone::Info), Source::File);
    assert_eq!(board.status(), Some(&notice(NEWER, Tone::Warning)));
    assert_eq!(board.last_event(), &[notice(NEWER, Tone::Warning), notice(LOADED, Tone::Info)]);
}

#[test]
fn the_history_keeps_the_latest_notices_up_to_its_limit_with_their_source_and_event() {
    let mut board = NoticeBoard::new();
    let total = HISTORY_LIMIT + 10;
    for n in 0..total {
        if n % 3 == 0 {
            board.new_event();
        }
        let source = Source::ALL[n % Source::ALL.len()];
        let said = Notice {
            tone: Tone::Info,
            phrase: Phrase::new(HINT).with("n", Arg::Count(i64::try_from(n).expect("a small count"))),
        };
        board.say(said, source);
    }
    let history: Vec<&Told> = board.history().collect();
    assert_eq!(history.len(), HISTORY_LIMIT);
    let first = history.first().expect("a full history");
    let last = history.last().expect("a full history");
    assert_eq!(first.notice.phrase.args[0].value, Arg::Count(10), "the oldest ten went");
    assert_eq!(last.notice.phrase.args[0].value, Arg::Count(i64::try_from(total - 1).expect("a small count")));
    assert_eq!(last.source, Source::ALL[(total - 1) % Source::ALL.len()]);
    assert_eq!(last.event, board.event());
    assert!(history.windows(2).all(|pair| pair[0].event <= pair[1].event), "the history is in the order said");
}

/// A READER THAT REMEMBERS THE COUNT FINDS WHAT WAS SAID SINCE, past the limit of the history too: the count goes on
/// when the oldest notices go, and what was said since is the newest of the history in the order said.
#[test]
fn what_was_said_since_a_count_is_found_past_the_limit_of_the_history() {
    let mut board = NoticeBoard::new();
    let counted = |n: usize| Notice {
        tone: Tone::Info,
        phrase: Phrase::new(HINT).with("n", Arg::Count(i64::try_from(n).expect("a small count"))),
    };
    for n in 0..HISTORY_LIMIT + 5 {
        board.say(counted(n), Source::Program);
    }
    let seen = board.told();
    assert_eq!(seen, u64::try_from(HISTORY_LIMIT + 5).expect("a small count"), "every notice said is counted");
    assert_eq!(board.told_since(seen).count(), 0, "nothing said since");
    board.say(counted(1000), Source::File);
    board.say(counted(1001), Source::Rebuild);
    let since: Vec<&Arg> = board.told_since(seen).map(|told| &told.notice.phrase.args[0].value).collect();
    assert_eq!(since, [&Arg::Count(1000), &Arg::Count(1001)], "what was said since, in the order said");
}

#[test]
fn one_event_keeps_its_heaviest_notice_however_many_lighter_ones_follow() {
    let mut board = NoticeBoard::new();
    board.say(notice(FAILED, Tone::Error), Source::File);
    for _ in 0..1000 {
        board.say(notice(HINT, Tone::Info), Source::File);
    }
    assert_eq!(board.status(), Some(&notice(FAILED, Tone::Error)));
    assert!(board.last_event().len() < 1000, "one event is bounded: {}", board.last_event().len());
}

#[test]
fn a_notice_of_a_said_value_takes_its_phrase_and_tone() {
    let fault = Fault { code: FaultCode::RootCount, at: FaultPlace::Document, facts: FaultFacts::Count { found: 2 } };
    let made = Notice::of(&fault);
    assert_eq!(made.tone, fault.tone());
    assert_eq!(made.phrase, fault.phrase());
    let again = Notice::of(&made);
    assert_eq!(again, made);
}
