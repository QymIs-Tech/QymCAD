//! THE MANUAL STEPS OF THE PLAN: their words checked where they enter, their place among the operations, the one
//! operation that says each of them, and the file that keeps them.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{SetUp, set_up};
use proptest::prelude::*;
use qymcad_cam::{
    CamOp, CamRefusal, CamSection, ManualChangeAsk, ManualStep, OperationId, OperationMoveAsk, PlanRow, RecordOp,
    RowPlace, SetupId, StepWords, apply, check, read_section, write_section,
};

/// A row asked of the plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    Operation,
    Step,
}

/// A row of a plan under test: its setup of two, and what it is.
#[derive(Clone, Copy, Debug)]
struct Row {
    setup: usize,
    asked: Asked,
}

/// A row made: its id and its setup with what was asked.
#[derive(Clone, Copy, Debug)]
struct RowMade {
    id: OperationId,
    row: Row,
}

/// A section of two parts, each on a setup of its own, with a plan of rows.
struct Planned {
    section: CamSection,
    setups: Vec<SetupId>,
    rows: Vec<RowMade>,
}

fn words(text: &str) -> StepWords {
    StepWords::new(text).expect("words of a step")
}

fn planned(rows: &[Row]) -> Planned {
    let mut plan = set_up(2);
    let mut made = Vec::new();
    for (place, row) in rows.iter().enumerate() {
        let op = match row.asked {
            Asked::Operation => RecordOp::AddOperation(Box::new(plan.contour(row.setup))),
            Asked::Step => RecordOp::AddManual(ManualStep {
                setup: plan.setups[row.setup],
                words: words(&format!("step {place}")),
            }),
        };
        made.push(RowMade { id: plan.add_row(op), row: *row });
    }
    let SetUp { section, setups, .. } = plan;
    Planned { section, setups, rows: made }
}

fn row_drawn() -> impl Strategy<Value = Row> {
    (0_usize..2, prop_oneof![Just(Asked::Operation), Just(Asked::Step)]).prop_map(|(setup, asked)| Row { setup, asked })
}

/// What the programs of `setup` say in turn, each operation a "cut" among the steps it says, against the rows of it.
fn said_as_planned(section: &CamSection, setup: SetupId) -> Result<(), TestCaseError> {
    let mut wanted: Vec<String> = Vec::new();
    let mut said: Vec<String> = Vec::new();
    for entry in section.rows().filter(|entry| entry.row.setup() == setup) {
        match entry.row {
            PlanRow::Operation(_) => {
                wanted.push(String::from("cut"));
                let around = section.steps_around(entry.id);
                said.extend(around.before.iter().map(|words| words.as_str().to_owned()));
                said.push(String::from("cut"));
                said.extend(around.after.iter().map(|words| words.as_str().to_owned()));
            }
            PlanRow::Manual(step) => wanted.push(step.words.as_str().to_owned()),
        }
    }
    if !said.is_empty() {
        prop_assert_eq!(said, wanted, "the programs in turn do not say the plan");
    }
    Ok(())
}

#[test]
fn the_words_of_a_step_are_one_line_of_at_most_two_hundred_characters_one_space_apart() {
    struct Case {
        typed: String,
        read: Result<&'static str, CamRefusal>,
    }
    let long = "\u{449}".repeat(200);
    let cases = [
        Case { typed: "  turn the clamp ".into(), read: Ok("turn the clamp") },
        Case { typed: String::new(), read: Err(CamRefusal::StepBlank) },
        Case { typed: " \u{a0}\t ".into(), read: Err(CamRefusal::StepBlank) },
        Case { typed: "\u{200b}\u{feff} \u{2060}".into(), read: Err(CamRefusal::StepBlank) },
        Case { typed: "one\ntwo".into(), read: Ok("one two") },
        Case { typed: "one \r\n\t two\u{2028}three\u{2029}four".into(), read: Ok("one two three four") },
        Case { typed: "bell\u{7}s".into(), read: Ok("bell s") },
        Case { typed: format!("{long}x"), read: Err(CamRefusal::StepTooLong { most: 200 }) },
    ];
    for case in &cases {
        let read = StepWords::new(&case.typed);
        assert_eq!(read.as_ref().map(StepWords::as_str), case.read.as_ref().copied(), "{:?}", case.typed);
    }
    assert_eq!(StepWords::new(&long).as_ref().map(StepWords::as_str), Ok(long.as_str()), "200 letters fit");
}

#[test]
fn a_step_changes_where_it_stands_and_only_a_step_is_changed_as_one() {
    let step = Row { setup: 0, asked: Asked::Step };
    let cut = Row { setup: 0, asked: Asked::Operation };
    let Planned { section, setups, rows } = planned(&[step, cut]);
    let change = |row: usize, setup, text: &str| {
        let step = ManualStep { setup, words: words(text) };
        CamOp::Record(RecordOp::ChangeManual(ManualChangeAsk { id: rows[row].id, step }))
    };
    let changed = apply(&section, &change(0, setups[0], "again")).expect("the step changed").section;
    let order: Vec<OperationId> = changed.rows().map(|entry| entry.id).collect();
    assert_eq!(order, vec![rows[0].id, rows[1].id], "its place is not kept");
    let held = changed.row(rows[0].id).and_then(PlanRow::manual).map(|step| step.words.as_str());
    assert_eq!(held, Some("again"));
    let unchanged = CamRefusal::OperationUnchanged { operation: rows[0].id };
    assert_eq!(check(&section, &change(0, setups[0], "step 0")), Some(unchanged));
    let no_step = CamRefusal::NoSuchOperation { operation: rows[1].id };
    assert_eq!(check(&section, &change(1, setups[0], "again")), Some(no_step), "an operation changed as a step");
    let gone = SetupId::of_raw(99);
    assert_eq!(check(&section, &change(0, gone, "again")), Some(CamRefusal::NoSuchSetup { setup: gone }));
}

proptest! {
    /// EVERY STEP OF A SETUP THAT CUTS IS SAID ONCE, BY THE OPERATION IT STANDS BEFORE, the steps past the last
    /// operation by the last; a step put into the other setup is said there; the file reads back; a setup removed takes
    /// its rows.
    #[test]
    fn every_step_is_said_once_by_the_operation_it_stands_by_in_any_plan(
        rows in prop::collection::vec(row_drawn(), 0..12),
        carried in 0_usize..12,
        onto in 0_usize..12,
        place in prop_oneof![Just(RowPlace::Before), Just(RowPlace::After)],
        changed in 0_usize..12,
    ) {
        let Planned { mut section, setups, rows: made } = planned(&rows);
        if let (Some(from), Some(to)) = (made.get(carried), made.get(onto)) {
            let ask = OperationMoveAsk { id: from.id, onto: to.id, place };
            let moved = apply(&section, &CamOp::Record(RecordOp::MoveOperation(ask)));
            // an operation stays with its part, a step crosses
            let strange = matches!(moved, Err(CamRefusal::PartNotInSetup { .. }));
            prop_assert_eq!(strange, from.row.setup != to.row.setup && from.row.asked == Asked::Operation);
            if let Ok(applied) = moved {
                section = applied.section;
                prop_assert_eq!(section.row(from.id).map(PlanRow::setup), Some(setups[to.row.setup]));
            }
        }
        if let Some(step) = made.get(changed).filter(|made| made.row.asked == Asked::Step) {
            let other = ManualStep { setup: setups[1 - step.row.setup], words: words("changed") };
            let ask = ManualChangeAsk { id: step.id, step: other };
            section = apply(&section, &CamOp::Record(RecordOp::ChangeManual(ask))).expect("the step changed").section;
        }
        for setup in &setups {
            said_as_planned(&section, *setup)?;
        }
        let bytes = write_section(&section).expect("written");
        prop_assert_eq!(read_section(&bytes), Ok(section.clone()));
        let left = apply(&section, &CamOp::Record(RecordOp::RemoveSetup(setups[0]))).expect("a setup removed").section;
        prop_assert!(left.rows().all(|entry| entry.row.setup() == setups[1]), "rows of a setup gone");
    }
}

#[test]
fn a_file_with_a_step_of_bad_words_of_no_setup_or_of_an_id_given_twice_or_a_row_of_both_or_nothing_is_not_read() {
    let cut = Row { setup: 0, asked: Asked::Operation };
    let step = Row { setup: 0, asked: Asked::Step };
    let text = |rows: &[Row]| {
        String::from_utf8(write_section(&planned(rows).section).expect("written")).expect("a section is text")
    };
    let steps = text(&[step]);
    assert!(read_section(steps.as_bytes()).is_ok(), "GUARD: the step reads");
    let blank = steps.replacen("\"step 0\"", "\"  \"", 1);
    assert_ne!(blank, steps, "GUARD: the words stand in the file");
    assert_eq!(read_section(blank.as_bytes()), Err(CamRefusal::Unreadable));
    let long = steps.replacen("step 0", &"x".repeat(201), 1);
    assert_eq!(read_section(long.as_bytes()), Err(CamRefusal::Unreadable), "words too long");
    let (_, step_text) = steps.split_once("manual: (").expect("the step stands in the file");
    let step_text = step_text.split_inclusive("words: \"step 0\",").next().expect("the words of the step");
    let both = text(&[cut]).replacen("op: (", &format!("manual: ({step_text}),\nop: ("), 1);
    assert_eq!(read_section(both.as_bytes()), Err(CamRefusal::Unreadable), "a row of both");
    let neither = common::as_version(&steps, &["manual"], qymcad_cam::SECTION_VERSION);
    assert_ne!(neither, steps, "GUARD: the step is taken out");
    assert_eq!(read_section(neither.as_bytes()), Err(CamRefusal::Unreadable));
    // a step of a setup the section does not hold, and one under the id of another row
    let (head, tail) = steps.split_at(steps.find("manual: (").expect("the step stands in the file"));
    let astray = format!("{head}{}", tail.replacen("raw: 0", "raw: 7", 1));
    assert_eq!(read_section(astray.as_bytes()), Err(CamRefusal::Unreadable), "a step of a setup not held");
    let two = text(&[cut, step]);
    let last = two.rfind("raw: 1,").expect("the id of the second row");
    let twice = format!("{}raw: 0,{}", &two[..last], &two[last + "raw: 1,".len()..]);
    assert!(read_section(two.as_bytes()).is_ok(), "GUARD: the two rows read");
    assert_eq!(read_section(twice.as_bytes()), Err(CamRefusal::Unreadable), "two rows of one id");
    // an operation is written as every version before the steps wrote it, with no mark of an option
    assert!(text(&[cut]).contains("op: ("), "an operation is not written as before");
}
