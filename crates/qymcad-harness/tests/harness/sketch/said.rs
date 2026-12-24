//! THE WORDS OF THE STATUS LINE a sketch says as the released sketch said them: what a step came to (a pattern made or
//! updated, a paste landed, a move, a copy, a turn, a delete by the tool or by the key), what Esc let go (a pattern,
//! the corners of a shape, a copy waiting, an insert, a move, a measure), and the refusal of a circle or an arc the
//! clicks give no size, in the words of its way of drawing. Each said once, in its tone.

use qymcad_harness::{Driver, DriverError, Fixture};
use qymcad_math::Point2;
use qymcad_phrase::{Arg, Key, Measure, Phrase, Precision, Tone, key};
use qymcad_tool::{Aim, ChoiceKey, FieldKey, ModeIs, ModeKey, code};

use super::note_on;

use crate::start;

use super::kit::told_times;

/// Words of the status line with their tone.
#[derive(Clone, Debug, PartialEq)]
struct Said {
    /// The tone.
    tone: Tone,
    /// The words.
    words: String,
}

/// What was told since `before`, with its tone.
fn told_since(driver: &Driver, before: u64) -> Vec<Said> {
    driver.harness().told_since(before).iter().map(|told| Said { tone: told.tone, words: told.words.clone() }).collect()
}

/// A tool of the sketch taken on a fixture, and what Esc letting it go says.
struct LetGo {
    /// The fixture.
    fixture: Fixture,
    /// The code of the tool.
    tool: &'static str,
    /// The words said as it goes.
    said: Key,
}

#[test]
fn every_sketch_tool_that_lets_a_thing_go_says_it_once_when_esc_puts_it_down() {
    let rows = [
        LetGo { fixture: Fixture::LineAndAxisPicked, tool: "pattern-linear", said: key!("in-array-cancelled") },
        LetGo { fixture: Fixture::LineAndAxisPicked, tool: "pattern-circular", said: key!("in-array-cancelled") },
        LetGo { fixture: Fixture::LineAndAxisPicked, tool: "clip-copy", said: key!("in-copy-cancelled") },
        LetGo { fixture: Fixture::LineAndAxisPicked, tool: "clip-cut", said: key!("in-copy-cancelled") },
        LetGo { fixture: Fixture::LineAndAxisCopied, tool: "paste", said: key!("in-insert-cancelled") },
        LetGo { fixture: Fixture::LineAndAxisPicked, tool: "move", said: key!("in-move-cancelled") },
        LetGo { fixture: Fixture::LineAndAxisPicked, tool: "copy", said: key!("in-move-cancelled") },
        LetGo { fixture: Fixture::LineAndAxisPicked, tool: "rotate", said: key!("in-move-cancelled") },
        LetGo { fixture: Fixture::LineAndAxisPicked, tool: "scale", said: key!("in-move-cancelled") },
        LetGo { fixture: Fixture::LineInSketch, tool: "measure", said: key!("in-measure-cancelled") },
    ];
    let mut wrong = Vec::new();
    for row in rows {
        let mut driver = start(&format!("let-go-{}", row.tool));
        row.fixture.build(&mut driver).expect("the fixture");
        let tool = driver.tool("sketch", qymcad_tool::Code::new(row.tool).expect("a code")).expect("the tool");
        driver.take(&tool).expect("taken");
        let before = driver.harness().told_count();
        driver.put_down().expect("put down by Esc");
        driver.settle().expect("settled");
        let once = told_times(&driver, before, &Phrase::new(row.said), Tone::Info);
        if once != 1 {
            wrong.push(format!("{}: said {once} times, told {:?}", row.tool, told_since(&driver, before)));
        }
        driver.quit();
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The words a step said, and how many times.
fn said_after(driver: &Driver, before: u64, said: Key) -> usize {
    told_times(driver, before, &Phrase::new(said), Tone::Info)
}

#[test]
fn a_pattern_says_it_is_made_and_reopened_says_it_is_updated() {
    let mut driver = start("pattern-made-updated");
    Fixture::LineAndAxisPicked.build(&mut driver).expect("the fixture");
    let tool = driver.tool("sketch", code!("pattern-linear")).expect("the linear pattern");
    driver.take(&tool).expect("taken");
    let before = driver.harness().told_count();
    driver.enter().expect("laid");
    driver.settle().expect("settled");
    let made = said_after(&driver, before, key!("g-array-created"));
    // the first copy, 20 along X from the line (10, 5) - (30, 25), double-clicked at its middle
    let copy = driver.aim(&Aim::Sheet(Point2 { x: 40.0, y: 15.0 })).expect("on screen");
    driver.double_click(copy).expect("reopened");
    driver.settle().expect("settled");
    let reopened = driver.tool_in_hand().is_some();
    let edit_hint = plate_holds(&driver, &Phrase::new(key!("sk-array-edit-hint")));
    let before = driver.harness().told_count();
    driver.type_field(&FieldKey::of(code!("count")), "4").expect("a count typed");
    driver.enter().expect("applied again");
    driver.settle().expect("settled");
    let updated = said_after(&driver, before, key!("g-array-updated"));
    driver.quit();
    assert_eq!(made, 1, "the pattern laid says it is made, once");
    assert!(reopened, "a copy double-clicked reopens the pattern");
    assert_eq!(updated, 1, "the pattern reopened and applied says it is updated, once");
    assert!(edit_hint, "the plate of a pattern reopened says it is edited");
}

/// Whether the plate of the tool in hand holds `phrase` among what the tool derived to say.
fn plate_holds(driver: &Driver, phrase: &Phrase) -> bool {
    driver.harness().held(|tool| tool.derived.says.iter().any(|said| said.phrase == *phrase)).unwrap_or(false)
}

/// A tool of the sketch taken on a fixture and the hint its plate holds, the words the released status line held from
/// the take.
struct Hint {
    /// The fixture.
    fixture: Fixture,
    /// The code of the tool.
    tool: &'static str,
    /// The words of the hint.
    words: Phrase,
}

#[test]
fn every_sketch_tool_taken_holds_the_released_hint_of_its_take_on_its_plate() {
    let point = |what| Arg::Phrase(Box::new(Phrase::new(what)));
    let rows = [
        Hint {
            fixture: Fixture::LineAndAxisPicked,
            tool: "move",
            words: Phrase::new(key!("cmd-click-what")).with("what", point(key!("f-base-point"))),
        },
        Hint {
            fixture: Fixture::LineInSketch,
            tool: "copy",
            words: Phrase::new(key!("cmd-select-then-click")).with("what", point(key!("f-base-point"))),
        },
        Hint {
            fixture: Fixture::LineAndAxisPicked,
            tool: "rotate",
            words: Phrase::new(key!("cmd-click-what")).with("what", point(key!("f-rotation-centre"))),
        },
        Hint {
            fixture: Fixture::LineAndAxisPicked,
            tool: "scale",
            words: Phrase::new(key!("cmd-click-what")).with("what", point(key!("f-scale-centre"))),
        },
        Hint {
            fixture: Fixture::LineAndAxisPicked,
            tool: "pattern-linear",
            words: Phrase::new(key!("msg-lin-array-sketch")),
        },
        Hint {
            fixture: Fixture::LineInSketch,
            tool: "pattern-circular",
            words: Phrase::new(key!("msg-circ-array-sketch")),
        },
        Hint { fixture: Fixture::LineInSketch, tool: "measure", words: Phrase::new(key!("in-measure-hint")) },
        Hint { fixture: Fixture::LineInSketch, tool: "project", words: Phrase::new(key!("tb-project-hint")) },
        // the hints the released bar of options said, on the plate of the same tool
        Hint { fixture: Fixture::LineInSketch, tool: "project", words: Phrase::new(key!("opt-project-hint")) },
        Hint { fixture: Fixture::LineInSketch, tool: "dim", words: Phrase::new(key!("opt-dim-hint")) },
        Hint { fixture: Fixture::CircleInSketch, tool: "dim-radius", words: Phrase::new(key!("opt-dim-hint")) },
        Hint { fixture: Fixture::TwoLinesInSketch, tool: "dim-angle", words: Phrase::new(key!("opt-dim-hint")) },
        Hint { fixture: Fixture::LineAndAxisPicked, tool: "mirror", words: Phrase::new(key!("opt-mirror-axis-hint")) },
        Hint { fixture: Fixture::CornerInSketch, tool: "corner", words: Phrase::new(key!("opt-fillet-hint")) },
        Hint { fixture: Fixture::CornerInSketch, tool: "corner-chamfer", words: Phrase::new(key!("opt-chamfer-hint")) },
    ];
    let mut wrong = Vec::new();
    for row in rows {
        let mut driver = start(&format!("hint-{}", row.tool));
        row.fixture.build(&mut driver).expect("the fixture");
        let tool = driver.tool("sketch", qymcad_tool::Code::new(row.tool).expect("a code")).expect("the tool");
        driver.take(&tool).expect("taken");
        driver.settle().expect("settled");
        if !plate_holds(&driver, &row.words) {
            let says = driver.harness().held(|tool| tool.derived.says.clone());
            wrong.push(format!("{}: the plate says {says:?}", row.tool));
        }
        driver.quit();
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A step of an editing tool and the words it says when made.
struct Step {
    /// The fixture.
    fixture: Fixture,
    /// The code of the tool.
    tool: &'static str,
    /// The clicks on the sheet after the take.
    clicks: &'static [Point2],
    /// The number typed before Enter, for a turn or a scale.
    number: Option<&'static str>,
    /// The words said once the step is made.
    said: Phrase,
}

impl Step {
    /// The field its number is typed in.
    fn field(&self) -> FieldKey {
        FieldKey::of(if self.tool == "scale" { code!("factor") } else { code!("angle") })
    }
}

/// The base point (10, 5) of the picked line and a target 40 above it.
const MOVED: &[Point2] = &[Point2 { x: 10.0, y: 5.0 }, Point2 { x: 10.0, y: 45.0 }];

#[test]
fn every_editing_step_of_the_sketch_says_what_it_came_to_once_on_the_status_line() {
    let picked = Fixture::LineAndAxisPicked;
    let by = |tool, clicks, said| Step { fixture: picked, tool, clicks, number: None, said: Phrase::new(said) };
    let turned = 22.5;
    let rows = [
        by("move", MOVED, key!("sk-moved")),
        by("copy", MOVED, key!("sk-copied")),
        Step { fixture: Fixture::LineAndAxisCopied, ..by("paste", &[Point2 { x: 60.0, y: 40.0 }], key!("sk-pasted")) },
        Step { fixture: Fixture::RectangleSidePicked, ..by("delete", &[], key!("in-deleted")) },
        Step {
            number: Some("22.5"),
            said: Phrase::new(key!("sk-rotated-by")).with("a", Arg::Angle(turned)),
            ..by("rotate", &[Point2 { x: 0.0, y: 0.0 }], key!("sk-rotated-by"))
        },
        Step {
            number: Some("2.5"),
            said: Phrase::new(key!("sk-scaled-by"))
                .with("k", Arg::Number(Measure { value: 2.5, precision: Precision::Thousandths })),
            ..by("scale", &[Point2 { x: 0.0, y: 0.0 }], key!("sk-scaled-by"))
        },
    ];
    let mut wrong = Vec::new();
    for step in rows {
        let mut driver = start(&format!("step-said-{}", step.tool));
        step.fixture.build(&mut driver).unwrap_or_else(|fault| panic!("the fixture of {}: {fault:?}", step.tool));
        let tool = driver.tool("sketch", qymcad_tool::Code::new(step.tool).expect("a code")).expect("the tool");
        let before = driver.harness().told_count();
        // the delete taken with the side selected acts at once and is put down: no tool stays in hand
        let taken = driver.take(&tool);
        assert!(matches!(taken, Ok(()) | Err(DriverError::NotTaken { .. })), "{}: {taken:?}", step.tool);
        for at in step.clicks {
            driver.click_aim(&Aim::Sheet(*at)).expect("clicked");
        }
        if let Some(number) = step.number {
            driver.type_field(&step.field(), number).expect("the number typed");
            driver.enter().expect("applied");
        }
        driver.settle().expect("settled");
        let once = told_times(&driver, before, &step.said, Tone::Info);
        if once != 1 {
            wrong.push(format!("{}: said {once} times, told {:?}", step.tool, told_since(&driver, before)));
        }
        // the status line shows the step's own words in their tone, not the document's "Done: Move"
        let line = driver.harness().read(|view| view.board().status().cloned()).flatten();
        let shown = line.as_ref().map(|notice| (notice.tone, driver.harness().say(&notice.phrase)));
        let wanted = Some((Tone::Info, driver.harness().say(&step.said)));
        if shown != wanted {
            wrong.push(format!("{}: the status line shows {shown:?}, wanted {wanted:?}", step.tool));
        }
        driver.quit();
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_delete_key_in_a_sketch_says_what_went() {
    let mut driver = start("delete-key-said");
    Fixture::RectangleSidePicked.build(&mut driver).expect("the fixture");
    let before = driver.harness().told_count();
    driver.key(egui::Key::Delete).expect("the key");
    driver.settle().expect("settled");
    let once = said_after(&driver, before, key!("in-deleted"));
    let told = told_since(&driver, before);
    driver.quit();
    assert_eq!(once, 1, "the side deleted by the key says so once: {told:?}");
}

/// A way of drawing a round shape and three clicks that give it no size.
struct NoSize {
    /// The code of the tool.
    tool: &'static str,
    /// The choice of its mode.
    way: &'static str,
    /// The clicks.
    clicks: &'static [Point2],
    /// The refusal.
    said: Key,
}

#[test]
fn a_circle_or_an_arc_the_clicks_give_no_size_is_refused_in_the_words_of_its_way() {
    let along: &[Point2] = &[Point2 { x: -10.0, y: 30.0 }, Point2 { x: 0.0, y: 30.0 }, Point2 { x: 10.0, y: 30.0 }];
    let rows = [
        NoSize { tool: "circle", way: "three-points", clicks: along, said: key!("sk-points-collinear-circle") },
        NoSize { tool: "arc", way: "three-points", clicks: along, said: key!("sk-points-collinear-arc") },
        // from the end (20, 0) of the line along X, to (40, 0) on the line's own way
        NoSize {
            tool: "arc",
            way: "tangent",
            clicks: &[Point2 { x: 20.0, y: 0.0 }, Point2 { x: 40.0, y: 0.0 }],
            said: key!("sk-arc-end-on-tangent"),
        },
    ];
    let mut wrong = Vec::new();
    for row in rows {
        let mut driver = start(&format!("no-size-{}-{}", row.tool, row.way));
        Fixture::LineInSketch.build(&mut driver).expect("the fixture");
        let tool = driver.tool("sketch", qymcad_tool::Code::new(row.tool).expect("a code")).expect("the tool");
        driver.take(&tool).expect("taken");
        let way = ModeIs { group: ModeKey::of(code!("mode")), choice: ChoiceKey::new(row.way).expect("a choice") };
        driver.set_mode(&way).expect("the way chosen");
        let before = driver.harness().told_count();
        for at in row.clicks {
            driver.click_aim(&Aim::Sheet(*at)).expect("clicked");
        }
        driver.settle().expect("settled");
        let once = told_times(&driver, before, &Phrase::new(row.said), Tone::Refusal);
        if once != 1 {
            wrong.push(format!("{} {}: said {once} times, told {:?}", row.tool, row.way, told_since(&driver, before)));
        }
        driver.quit();
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A tool of the sketch worked by hand after its take, and the words its step says once made.
struct Worked {
    /// The fixture.
    fixture: Fixture,
    /// The code of the tool.
    tool: &'static str,
    /// What the person does with the tool in hand.
    act: fn(&mut Driver),
    /// The words said once the step is made.
    said: Phrase,
}

/// A click on the sheet at `at`.
fn click_at(driver: &mut Driver, at: Point2) {
    driver.click_aim(&Aim::Sheet(at)).expect("clicked");
}

#[test]
fn every_cut_and_every_note_says_what_it_came_to_once() {
    let rows = [
        // the lower half of the circle clicked away
        Worked {
            fixture: Fixture::LineThroughCircle,
            tool: "trim",
            act: |driver| click_at(driver, Point2 { x: 0.0, y: -10.0 }),
            said: Phrase::new(key!("sk-done")),
        },
        // the corner at the origin rounded by the radius its box opens with
        Worked {
            fixture: Fixture::CornerInSketch,
            tool: "corner",
            act: |driver| {
                click_at(driver, Point2 { x: 0.0, y: 0.0 });
                driver.enter().expect("applied");
            },
            said: Phrase::new(key!("sk-done")),
        },
        // the four corners of the rectangle rounded at once, "All corners" ticked
        Worked {
            fixture: Fixture::RectangleInSketch,
            tool: "corner",
            act: |driver| {
                crate::sketch::kit::tick_all_corners(driver);
                click_at(driver, Point2 { x: 20.0, y: 0.0 });
                driver.enter().expect("applied");
            },
            said: Phrase::new(key!("sk-filleted-n")).with("n", Arg::Count(4)),
        },
        Worked {
            fixture: Fixture::LineInSketch,
            tool: "text",
            act: |driver| {
                driver.set_switch(&note_on()).expect("Note");
                driver.type_field(&FieldKey::of(code!("words")), "a note").expect("the words typed");
                click_at(driver, Point2 { x: 10.0, y: 20.0 });
            },
            said: Phrase::new(key!("sk-note-added")),
        },
    ];
    let mut wrong = Vec::new();
    for row in rows {
        let mut driver = start(&format!("worked-said-{}", row.tool));
        row.fixture.build(&mut driver).expect("the fixture");
        let tool = driver.tool("sketch", qymcad_tool::Code::new(row.tool).expect("a code")).expect("the tool");
        let before = driver.harness().told_count();
        driver.take(&tool).expect("taken");
        (row.act)(&mut driver);
        driver.settle().expect("settled");
        let once = told_times(&driver, before, &row.said, Tone::Info);
        if once != 1 {
            wrong.push(format!("{}: said {once} times, told {:?}", row.tool, told_since(&driver, before)));
        }
        driver.quit();
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The line (10, 5) - (30, 25) with both ends fixed, picked again, and a step that carries it.
#[test]
fn a_move_or_a_turn_its_constraints_hold_warns_once_that_the_shape_stayed() {
    let line = Fixture::LineAndAxisPicked;
    let rows = [
        // the line moved 40 up from its middle
        Step {
            fixture: line,
            tool: "move",
            clicks: &[Point2 { x: 20.0, y: 15.0 }, Point2 { x: 20.0, y: 55.0 }],
            number: None,
            said: Phrase::new(key!("sk-move-held")),
        },
        // the line turned a quarter about its upper end
        Step {
            fixture: line,
            tool: "rotate",
            clicks: &[Point2 { x: 30.0, y: 25.0 }],
            number: Some("90"),
            said: Phrase::new(key!("sk-turn-held")),
        },
        // the line taken twice its size about its upper end
        Step {
            fixture: line,
            tool: "scale",
            clicks: &[Point2 { x: 30.0, y: 25.0 }],
            number: Some("2"),
            said: Phrase::new(key!("sk-scale-held")),
        },
    ];
    let ends = [Aim::Sheet(Point2 { x: 10.0, y: 5.0 }), Aim::Sheet(Point2 { x: 30.0, y: 25.0 })];
    let mut wrong = Vec::new();
    for step in rows {
        let mut driver = start(&format!("step-held-{}", step.tool));
        step.fixture.build(&mut driver).expect("the fixture");
        for end in &ends {
            driver.select(std::slice::from_ref(end)).expect("an end picked");
            driver.run_named("sketch", code!("con-fix")).expect("Fix");
        }
        driver.select(&[Aim::Sheet(Point2 { x: 15.0, y: 10.0 })]).expect("the line picked");
        let tool = driver.tool("sketch", qymcad_tool::Code::new(step.tool).expect("a code")).expect("the tool");
        let before = driver.harness().told_count();
        driver.take(&tool).expect("taken");
        for at in step.clicks {
            click_at(&mut driver, *at);
        }
        if let Some(number) = step.number {
            driver.type_field(&step.field(), number).expect("the number typed");
            driver.enter().expect("applied");
        }
        driver.settle().expect("settled");
        let once = told_times(&driver, before, &step.said, Tone::Warning);
        if once != 1 {
            let sketch = super::open_sketch(&mut driver);
            let points = driver.harness().read(|read| {
                read.doc().sketch(sketch).map(|held| {
                    let at: Vec<_> = held.points.iter().map(|p| p.at).collect();
                    let ties: Vec<_> = held.constraints.iter().map(|c| format!("{:?}", c.kind)).collect();
                    (at, ties)
                })
            });
            let told = told_since(&driver, before);
            wrong.push(format!("{}: said {once} times, told {told:?}, points {points:?}", step.tool));
        }
        driver.quit();
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A dimension led to its label, a number typed in its box, and the words that refuse it.
struct DimRefused {
    /// The fixture.
    fixture: Fixture,
    /// The code of the tool.
    tool: &'static str,
    /// The clicks: what is measured, then the label.
    clicks: &'static [Point2],
    /// The number typed.
    typed: &'static str,
    /// The words of the refusal.
    said: Phrase,
    /// The caption of the field Enter says the refusal with, as the released box said "Caption: why".
    caption: Key,
}

#[test]
fn a_number_a_dimension_does_not_take_is_refused_in_the_words_of_its_kind() {
    let line: &[Point2] = &[Point2 { x: 10.0, y: 0.0 }, Point2 { x: 10.0, y: 8.0 }];
    let longest = Arg::length(10_000.0);
    let length = |typed, said| DimRefused {
        fixture: Fixture::LineInSketch,
        tool: "dim",
        clicks: line,
        typed,
        said,
        caption: key!("sk-dim"),
    };
    let rows = [
        length("0", Phrase::new(key!("sk-dim-must-be-positive"))),
        length("-5", Phrase::new(key!("sk-dim-must-be-positive"))),
        length("20000", Phrase::new(key!("sk-dim-too-large")).with("max", longest)),
        // the two lines from the origin, along X and at 45 deg, the label between them
        DimRefused {
            fixture: Fixture::TwoLinesInSketch,
            tool: "dim-angle",
            clicks: &[Point2 { x: 20.0, y: 0.0 }, Point2 { x: 14.14, y: 14.14 }, Point2 { x: 12.0, y: 5.0 }],
            typed: "190",
            said: Phrase::new(key!("sk-angle-range")),
            caption: key!("sk-angle"),
        },
    ];
    let mut wrong = Vec::new();
    for row in rows {
        let mut driver = start(&format!("dim-refused-{}-{}", row.tool, row.typed));
        row.fixture.build(&mut driver).expect("the fixture");
        let tool = driver.tool("sketch", qymcad_tool::Code::new(row.tool).expect("a code")).expect("the tool");
        driver.take(&tool).expect("taken");
        for at in row.clicks {
            click_at(&mut driver, *at);
        }
        driver.type_field(&FieldKey::of(code!("value")), row.typed).expect("typed");
        driver.settle().expect("settled");
        let at_field = driver.harness().held(|held| {
            let qymcad_tool::Stage::Refused { refusal, at: qymcad_tool::InputRef::Field(_) } = &held.stage else {
                return None;
            };
            Some(qymcad_phrase::Said::phrase(refusal))
        });
        let at_field = at_field.flatten();
        let before = driver.harness().told_count();
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        // Enter says it with the caption of the field, as the released box said "Caption: why"
        let at_enter = Phrase::new(key!("frame-field-refused"))
            .with("field", Arg::Phrase(Box::new(Phrase::new(row.caption))))
            .with("why", Arg::Phrase(Box::new(row.said.clone())));
        let said = told_times(&driver, before, &at_enter, Tone::Refusal);
        if at_field.as_ref() != Some(&row.said) || said != 1 {
            wrong.push(format!(
                "{} {}: the field holds {at_field:?}, Enter said {said} times, told {:?}",
                row.tool,
                row.typed,
                told_since(&driver, before)
            ));
        }
        driver.quit();
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A thing of the sketch clicked with nothing in hand, and the words the click says.
struct Selected {
    /// The fixture.
    fixture: Fixture,
    /// What the person lays before the click.
    lays: fn(&mut Driver),
    /// Where the click lands.
    at: Point2,
    /// The words.
    said: Key,
}

/// A note "a note" laid at (10, 20) by the text tool, the tool put down.
fn a_note(driver: &mut Driver) {
    let tool = driver.tool("sketch", code!("text")).expect("the text tool");
    driver.take(&tool).expect("taken");
    driver.set_switch(&note_on()).expect("Note");
    driver.type_field(&FieldKey::of(code!("words")), "a note").expect("the words typed");
    click_at(driver, Point2 { x: 10.0, y: 20.0 });
    driver.put_down().expect("put down");
}

#[test]
fn a_click_with_nothing_in_hand_says_what_it_selected() {
    let nothing = |_: &mut Driver| {};
    let rows = [
        // the label of the height of the rectangle, 8 right of its right side
        Selected {
            fixture: Fixture::SizedRectangleInSketch,
            lays: nothing,
            at: Point2 { x: 48.0, y: 15.0 },
            said: key!("sk-constraint-selected"),
        },
        // the line (10, 5) - (30, 25) at its middle
        Selected {
            fixture: Fixture::LineAndAxisPicked,
            lays: nothing,
            at: Point2 { x: 20.0, y: 15.0 },
            said: key!("sk-midpoint-picked"),
        },
        Selected {
            fixture: Fixture::LineInSketch,
            lays: a_note,
            at: Point2 { x: 10.0, y: 20.0 },
            said: key!("sk-note-selected"),
        },
    ];
    let mut wrong = Vec::new();
    for row in rows {
        let mut driver = start(&format!("selected-said-{}", row.said.as_str()));
        row.fixture.build(&mut driver).expect("the fixture");
        (row.lays)(&mut driver);
        driver.put_down().expect("nothing in hand");
        let before = driver.harness().told_count();
        click_at(&mut driver, row.at);
        driver.settle().expect("settled");
        let once = told_times(&driver, before, &Phrase::new(row.said), Tone::Info);
        if once != 1 {
            wrong.push(format!("{}: said {once} times, told {:?}", row.said.as_str(), told_since(&driver, before)));
        }
        driver.quit();
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Clicks of a dimension tool, in a way of its, on a fixture and the words its plate holds after them: the released
/// status line's after that pick (`dim_click_inner`, `make_between_dim`).
struct DimStep {
    /// The code of the tool.
    tool: &'static str,
    /// The way chosen in its group `by`, when not the first.
    way: Option<&'static str>,
    /// The fixture.
    fixture: Fixture,
    /// The clicks on the sheet.
    clicks: &'static [Point2],
    /// The words.
    words: Phrase,
}

/// A step of the linear dimension tool.
fn dim(fixture: Fixture, clicks: &'static [Point2], words: Key) -> DimStep {
    DimStep { tool: "dim", way: None, fixture, clicks, words: Phrase::new(words) }
}

/// The middle of the line at 45 deg of the fixture of two lines.
const SLOPED: Point2 = Point2 { x: 10.6, y: 10.6 };

#[test]
fn the_dimension_tool_says_on_its_plate_what_its_picks_came_to() {
    let added = Phrase::new(key!("sk-angle-added")).with("a", Arg::Angle(45.0));
    let rows = [
        dim(Fixture::LineInSketch, &[Point2 { x: 5.0, y: 0.0 }], key!("sk-length-hint")),
        dim(Fixture::LineInSketch, &[Point2 { x: 0.0, y: 15.0 }], key!("sk-axis-picked")),
        dim(Fixture::LineInSketch, &[Point2 { x: 20.0, y: 0.0 }], key!("sk-point-picked")),
        dim(Fixture::CircleInSketch, &[Point2 { x: 6.0, y: 8.0 }], key!("sk-size-hint")),
        dim(Fixture::LineInSketch, &[Point2 { x: 5.0, y: 0.0 }, Point2 { x: 5.0, y: -8.0 }], key!("sk-dim-placed")),
        // a corner and the opposite side make a distance to put; held by the height of the rectangle, a reference
        dim(
            Fixture::RectangleInSketch,
            &[Point2 { x: 40.0, y: 0.0 }, Point2 { x: 13.0, y: 30.0 }],
            key!("sk-drag-dim-hint"),
        ),
        dim(
            Fixture::SizedRectangleInSketch,
            &[Point2 { x: 40.0, y: 0.0 }, Point2 { x: 13.0, y: 30.0 }],
            key!("sk-driven-dim-hint"),
        ),
        DimStep {
            tool: "dim-angle",
            ..dim(Fixture::TwoLinesInSketch, &[Point2 { x: 15.0, y: 0.0 }], key!("sk-line1-picked"))
        },
        DimStep {
            tool: "dim-angle",
            ..dim(Fixture::TwoLinesInSketch, &[Point2 { x: 15.0, y: 0.0 }, SLOPED], key!("sk-drag-dim-hint"))
        },
        DimStep {
            tool: "dim-angle",
            way: Some("points"),
            words: added,
            ..dim(
                Fixture::TwoLinesInSketch,
                &[Point2 { x: 30.0, y: 0.0 }, Point2 { x: 0.0, y: 0.0 }, Point2 { x: 21.21, y: 21.21 }],
                key!("sk-angle-added"),
            )
        },
        DimStep {
            tool: "dim-radius",
            ..dim(Fixture::CircleInSketch, &[Point2 { x: 6.0, y: 8.0 }], key!("sk-enter-diameter"))
        },
        DimStep {
            tool: "dim-radius",
            ..dim(Fixture::ArcInSketch, &[Point2 { x: 14.14, y: 14.14 }], key!("sk-enter-arc-radius"))
        },
        DimStep {
            tool: "dim-radius",
            ..dim(Fixture::EllipseInSketch, &[Point2 { x: 16.0, y: 6.0 }], key!("sk-dim-placed"))
        },
    ];
    let mut wrong = Vec::new();
    for row in rows {
        let mut driver = start(&format!("dim-step-words-{}", row.tool));
        row.fixture.build(&mut driver).expect("the fixture");
        let tool = driver.tool("sketch", qymcad_tool::Code::new(row.tool).expect("a code")).expect("the tool");
        driver.take(&tool).expect("taken");
        if let Some(way) = row.way {
            let way = ModeIs { group: ModeKey::of(code!("by")), choice: ChoiceKey::new(way).expect("a choice") };
            driver.set_mode(&way).expect("the way chosen");
        }
        for at in row.clicks {
            click_at(&mut driver, *at);
        }
        driver.settle().expect("settled");
        let wanted = driver.harness().say(&row.words);
        let plate: Vec<String> = driver
            .harness()
            .held(|tool| tool.derived.says.iter().map(|said| driver.harness().say(&said.phrase)).collect())
            .unwrap_or_default();
        if plate.first() != Some(&wanted) {
            wrong.push(format!("{} {:?} after {:?}: the plate holds {plate:?}", row.tool, row.words.key, row.clicks));
        }
        driver.quit();
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
