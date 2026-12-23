//! A tap and a reamer on every built-in controller: its own cycle where it has one (`G84`/`G74`, `G85`/`G89`), the
//! rigid-tapping word before a tap where the controller wants it, a call over the holes where the controller writes
//! calls (`CYCLE84`, `CYCLE85`), a reamer spelt out in feeds where there is no cycle, and a tap refused there - a tap
//! spelt out in feeds runs with no spindle held to its feed.

#[expect(dead_code, reason = "each probe of the post takes what it needs of the shared reference part")]
mod common;

use common::{CatalogueNames, Operation, controller};
use qymcad_post::{CycleName, Job, PostRefusal, built_in_controllers, emit};

/// The words of the cycles a controller writes itself.
struct Cycles {
    /// The right-hand tap; none where it is not the controller's own.
    tap: Option<&'static str>,
    /// The left-hand tap.
    tap_left: Option<&'static str>,
    /// The reamer fed out.
    ream: Option<&'static str>,
    /// The reamer fed out after a pause.
    ream_dwell: Option<&'static str>,
}

/// The word a controller writes in a block of its own before a tap; none where it writes none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rigid {
    /// No word before the tap.
    Nothing,
    /// This word with the spindle speed.
    Word(&'static str),
}

/// One built-in controller and what it writes of a tap and a reamer.
struct Row {
    /// The built-in controller.
    controller: &'static str,
    /// Its own cycles.
    cycles: Cycles,
    /// The word before a tap.
    rigid: Rigid,
}

const ALL: Cycles = Cycles { tap: Some("G84"), tap_left: Some("G74"), ream: Some("G85"), ream_dwell: Some("G89") };
const NONE: Cycles = Cycles { tap: None, tap_left: None, ream: None, ream_dwell: None };
const CALLS: Cycles =
    Cycles { tap: Some("CYCLE84"), tap_left: Some("CYCLE84"), ream: Some("CYCLE85"), ream_dwell: Some("CYCLE85") };
const REAM_ONLY: Cycles = Cycles { tap: None, tap_left: None, ream: Some("G85"), ream_dwell: Some("G89") };

const ROWS: &[Row] = &[
    Row { controller: "fanuc-0i", cycles: ALL, rigid: Rigid::Word("M29") },
    Row { controller: "grbl", cycles: NONE, rigid: Rigid::Nothing },
    Row { controller: "grblhal", cycles: NONE, rigid: Rigid::Nothing },
    Row { controller: "haas-ngc", cycles: ALL, rigid: Rigid::Nothing },
    Row { controller: "linuxcnc", cycles: ALL, rigid: Rigid::Nothing },
    Row { controller: "mach3", cycles: REAM_ONLY, rigid: Rigid::Nothing },
    Row { controller: "mach4", cycles: ALL, rigid: Rigid::Nothing },
    Row { controller: "pathpilot", cycles: ALL, rigid: Rigid::Nothing },
    Row { controller: "sinumerik", cycles: CALLS, rigid: Rigid::Nothing },
    Row { controller: "sinumerik-iso", cycles: ALL, rigid: Rigid::Nothing },
];

/// One operation of a hole cutter and the cycle that names it.
struct Kind {
    /// The program.
    operation: Operation,
    /// The name of its cycle in a refusal.
    cycle: CycleName,
    /// The word of the controller's own cycle for it.
    word: fn(&Cycles) -> Option<&'static str>,
}

const KINDS: &[Kind] = &[
    Kind { operation: Operation::Tap, cycle: CycleName::Tap, word: |cycles| cycles.tap },
    Kind { operation: Operation::TapLeft, cycle: CycleName::TapLeft, word: |cycles| cycles.tap_left },
    Kind { operation: Operation::Ream, cycle: CycleName::FeedOut, word: |cycles| cycles.ream },
    Kind { operation: Operation::ReamDwell, cycle: CycleName::FeedOutDwell, word: |cycles| cycles.ream_dwell },
];

/// Whether `operation` taps a thread.
fn taps(operation: Operation) -> bool {
    matches!(operation, Operation::Tap | Operation::TapLeft)
}

/// The words of every block of `text`.
fn blocks(text: &str) -> Vec<Vec<&str>> {
    text.lines().map(|line| line.split_whitespace().collect()).collect()
}

#[test]
fn every_built_in_controller_is_in_the_table_of_taps_and_reamers() {
    let mut built_in: Vec<String> =
        built_in_controllers().into_iter().map(|one| one.name.as_str().to_owned()).collect();
    built_in.sort();
    let table: Vec<String> = ROWS.iter().map(|row| row.controller.to_owned()).collect();
    assert_eq!(table, built_in);
}

#[test]
fn a_tap_and_a_reamer_are_written_by_the_controllers_own_cycle_spelt_out_or_refused() {
    let names = CatalogueNames::english();
    for row in ROWS {
        let controller = controller(row.controller);
        for kind in KINDS {
            let program = kind.operation.program();
            let info = kind.operation.info();
            let written = emit(Job { program: &program, info: &info, names: &names }, &controller);
            let what = format!("{:?} on {}", kind.operation, row.controller);
            match (kind.word)(&row.cycles) {
                Some(word) => {
                    let code = written.unwrap_or_else(|refusal| panic!("{what} is written: {refusal:?}"));
                    let blocks = blocks(code.text());
                    if word.starts_with("CYCLE") {
                        let call = blocks.iter().position(|block| {
                            block.contains(&"MCALL") && block.iter().any(|one| one.starts_with(&format!("{word}(")))
                        });
                        let call = call.unwrap_or_else(|| panic!("{what} is written by a call of `{word}`"));
                        let places = &blocks[call + 1..];
                        let end = places.iter().position(|block| block.last() == Some(&"MCALL"));
                        assert_eq!(end, Some(4), "{what}: the four holes, then the end of the call: {places:?}");
                        assert!(places[0].contains(&"G0"), "{what}: the first hole is named with the rapid word");
                        continue;
                    }
                    let at = blocks.iter().position(|block| block.contains(&word));
                    let at = at.unwrap_or_else(|| panic!("{what} is written by its own `{word}`"));
                    let cycle = &blocks[at];
                    for letter in ["X", "Y", "Z", "R", "F"] {
                        assert!(cycle.iter().any(|one| one.starts_with(letter)), "{what}: `{letter}` in {cycle:?}");
                    }
                    let before = at.checked_sub(1).map(|index| &blocks[index]);
                    let rigid = match row.rigid {
                        Rigid::Word(rigid_word) if taps(kind.operation) => Some(rigid_word),
                        Rigid::Word(_) | Rigid::Nothing => None,
                    };
                    let said = before.is_some_and(|block| block.contains(&"M29"));
                    match rigid {
                        Some(rigid_word) => {
                            let before = before.unwrap_or_else(|| panic!("{what}: a block before the cycle"));
                            assert!(before.contains(&rigid_word), "{what}: `{rigid_word}` before the tap");
                            assert!(before.iter().any(|one| one.starts_with('S')), "{what}: the speed with it");
                        }
                        None => assert!(!said, "{what}: no rigid word"),
                    }
                }
                None if taps(kind.operation) => {
                    assert_eq!(written, Err(PostRefusal::CycleNotWritable { cycle: kind.cycle }), "{what}");
                }
                None => {
                    let code = written.unwrap_or_else(|refusal| panic!("{what} is spelt out: {refusal:?}"));
                    let blocks = blocks(code.text());
                    for word in ["G85", "G89", "G80"] {
                        assert!(blocks.iter().all(|block| !block.contains(&word)), "{what}: no `{word}`");
                    }
                }
            }
        }
    }
}
