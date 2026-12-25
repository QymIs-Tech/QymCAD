//! A NUMBER TYPED PAST WHAT THE SKETCH REACHES, as the released dimension tool took it (`solve_or_roll_back`): the
//! dimension laid at what it measures, the number rolled back and the misfit said (`sk-dim-incompatible`), the sketch
//! arguing with nothing. A step laid tells no count of the operations it rebuilt: the released program had no such
//! words.

use qymcad_doc::DimMode;
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_phrase::{Arg, Phrase, Tone, key};
use qymcad_tool::{Aim, FieldKey, code};
use qymcad_value::Limits;

use super::open_sketch;
use crate::start;

/// The modes of the dimensions of the open sketch, in the order laid.
fn spans(driver: &mut Driver) -> Vec<DimMode> {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            read.doc().sketch(sketch).map_or_else(Vec::new, |held| {
                held.constraints.iter().filter_map(|c| c.dimension().map(|d| d.mode)).collect()
            })
        })
        .expect("the program runs")
}

/// A dimension laid by the tool in hand: its clicks, the last putting its label, `typed` in its field, Enter.
fn lay(driver: &mut Driver, clicks: &[Point2], typed: &str) {
    let mut seen = Vec::new();
    for at in clicks {
        driver.click_aim(&Aim::Sheet(*at)).expect("a click");
        let plate: Vec<String> = driver
            .harness()
            .held(|tool| tool.derived.says.iter().map(|said| format!("{:?}", said.phrase.key)).collect())
            .unwrap_or_default();
        let told = driver.harness().told().last().map(|told| told.words.clone());
        seen.push(format!("{at:?}: {plate:?} {told:?}"));
    }
    if let Err(fault) = driver.type_field(&FieldKey::of(code!("value")), typed) {
        let plate: Vec<String> = driver
            .harness()
            .held(|tool| tool.derived.says.iter().map(|said| format!("{:?}", said.phrase.key)).collect())
            .unwrap_or_default();
        let told: Vec<String> = driver.harness().told().into_iter().rev().take(4).map(|told| told.words).collect();
        panic!("{typed} not typed after {seen:#?}: {fault:?}; the plate {plate:?}; told {told:?}");
    }
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
}

/// How many times `sk-dim-incompatible` was told since `before` as a refusal, whatever misfit it names.
fn misfits_said(driver: &Driver, before: u64) -> usize {
    const MARK: &str = "\u{1}";
    let said = driver.harness().say(&Phrase::new(key!("sk-dim-incompatible")).with("r", Arg::Text(MARK.to_owned())));
    let (head, tail) = said.split_once(MARK).unwrap_or((said.as_str(), ""));
    let told = &driver.harness().told_since(before);
    told.iter()
        .filter(|told| told.tone == Tone::Refusal && told.words.starts_with(head) && told.words.ends_with(tail))
        .count()
}

/// The centres of the buttons of the panel drawn with `glyph`, top to bottom.
fn buttons(driver: &Driver, glyph: &str) -> Vec<egui::Pos2> {
    let mut found: Vec<egui::Pos2> = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.label.as_deref() == Some(glyph))
        .filter_map(|node| node.bounds.map(|rect| rect.center()))
        .collect();
    found.sort_by(|a, b| a.y.total_cmp(&b.y));
    found
}

/// A triangle, two of its sides given their lengths 30; the third then given 70, past the 60 the two reach: the length
/// is laid driving at what the side measures, the 70 rolled back, the sketch not arguing, and the status line says
/// `sk-dim-incompatible` once, in refusal, never a conflict.
/// The third side picked again repeats the length laid and argues with
/// nothing, and no row of the panel offers the ruler of a conflict. Red with the length laid at the number typed: laid
/// driving at 70, the sketch arguing, `sk-length-conflict` said and a ruler standing.
#[test]
fn a_number_past_reach_is_rolled_back_and_said_and_the_sketch_argues_with_nothing() {
    let mut driver = start("argues");
    Fixture::LineInSketch.build(&mut driver).expect("the fixture");
    // a triangle off the axes, its sides about 30.4, 35.9 and 37.2 long (no two alike, so the line tool ties none
    // equal), each label put across its side so that the dimension is its length and not its run along an axis
    let corners = [Point2 { x: 40.0, y: 15.0 }, Point2 { x: 10.0, y: 10.0 }, Point2 { x: 18.0, y: 45.0 }];
    super::chain(&mut driver, &[corners[0], corners[1], corners[2], corners[0]]);
    let mut wrong = Vec::new();
    let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
    driver.take(&tool).expect("taken");
    let first = driver.on_curve(Point2 { x: 25.0, y: 12.5 }).expect("the first side");
    lay(&mut driver, &[first, Point2 { x: 30.0, y: 7.5 }], "30");
    let second = driver.on_curve(Point2 { x: 14.0, y: 27.5 }).expect("the second side");
    lay(&mut driver, &[second, Point2 { x: 9.0, y: 32.5 }], "30");
    let before = driver.harness().told_count();
    let third = driver.on_curve(Point2 { x: 29.0, y: 30.0 }).expect("the third side");
    lay(&mut driver, &[third, Point2 { x: 34.0, y: 35.0 }], "70");
    let laid = spans(&mut driver);
    let held = super::dims::dimension_numbers(&mut driver);
    let ends = super::line_ends(&mut driver);
    // the fixture's line, then the three sides of the triangle: the third from (18, 45) back to (40, 15)
    let third_long = ends.get(3).map_or(f64::NAN, |[a, b]| (a.x - b.x).hypot(a.y - b.y));
    let rolled_back = matches!(held.as_slice(), [a, b, c] if (a - 30.0).abs() < 0.01 && (b - 30.0).abs() < 0.01
        && (c - third_long).abs() < 0.01 && *c < 60.0);
    if laid != [DimMode::Driving, DimMode::Driving, DimMode::Driving] || !rolled_back || ends.len() != 4 {
        wrong.push(format!("the lengths {laid:?} {held:?}, the lines {ends:?}: wanted three driving, 30, 30 and the third as it measures"));
    }
    let incompatible = misfits_said(&driver, before);
    let conflict = super::kit::told_times(&driver, before, &Phrase::new(key!("sk-length-conflict")), Tone::Refusal);
    if incompatible != 1 || conflict != 0 {
        let told: Vec<String> = driver.harness().words_since(before);
        wrong.push(format!("the roll back said {incompatible} times, a conflict {conflict} times: told {told:?}"));
    }
    let before = driver.harness().told_count();
    if driver.tool_in_hand().is_none() {
        driver.take(&tool).expect("taken again");
    }
    let third = driver.on_curve(Point2 { x: 29.0, y: 30.0 }).expect("the third side");
    driver.click_aim(&Aim::Sheet(third)).expect("the third side");
    driver.settle().expect("settled");
    let length = super::kit::told_times(&driver, before, &Phrase::new(key!("sk-length-conflict")), Tone::Refusal);
    if length != 0 {
        wrong.push(format!("the length of the third side picked again said a conflict {length} times"));
    }
    driver.put_down().expect("put down");
    driver.settle().expect("settled");
    // the sketch holds, so no row of its panel offers the ruler
    let rulers = buttons(&driver, egui_phosphor::regular::RULER);
    if !rulers.is_empty() {
        wrong.push(format!("{} rulers stand in the panel of a sketch that holds", rulers.len()));
    }
    driver.quit();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A dimension laid on the line of the fixture tells the word of its step and no count of operations rebuilt: the
/// released program told none (no such words in its catalogue). Red before: "One operation rebuilt" was told after
/// every step that rebuilt a node.
#[test]
fn a_dimension_laid_tells_no_count_of_operations_rebuilt() {
    let mut driver = start("no-rebuilt-count");
    Fixture::LineInSketch.build(&mut driver).expect("the fixture");
    let before = driver.harness().told_count();
    let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
    driver.take(&tool).expect("taken");
    for at in [Point2 { x: 10.0, y: 0.0 }, Point2 { x: 10.0, y: 8.0 }] {
        driver.click_aim(&Aim::Sheet(at)).expect("a click");
    }
    driver.type_field(&FieldKey::of(code!("value")), "30").expect("typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let told: Vec<String> = driver.harness().words_since(before);
    driver.quit();
    let counted: Vec<&String> = told.iter().filter(|words| words.contains("rebuilt")).collect();
    assert!(counted.is_empty(), "told a count of the operations rebuilt: {told:?}");
    assert!(!told.is_empty(), "GUARD: the step said nothing");
}

/// THE SIDE OF A RECTANGLE TAKES EVERY LENGTH ITS FIELD TAKES, from a hundredth to the longest a sketch takes: the
/// 40 of the fixture typed as each of them, nothing refused and the side as long as typed.
#[test]
fn the_side_of_a_rectangle_takes_every_length_up_to_the_longest_of_a_sketch() {
    let mut driver = start("side-of-any-length");
    let mut wrong = Vec::new();
    for typed in [0.01, 0.5, 40.5, 400.0, 1_000.0, 3_000.0, Limits::MAX_SKETCH_LENGTH.mm] {
        Fixture::RectangleInSketch.build(&mut driver).expect("the fixture");
        let before = driver.harness().told_count();
        let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
        driver.take(&tool).expect("taken");
        lay(&mut driver, &[Point2 { x: 20.0, y: 0.0 }, Point2 { x: 20.0, y: -10.0 }], &format!("{typed}"));
        driver.put_down().expect("put down");
        let laid = super::dims::dimension_numbers(&mut driver);
        let ends = super::line_ends(&mut driver);
        let long = ends.first().map_or(f64::NAN, |[a, b]| (a.x - b.x).hypot(a.y - b.y));
        let refused = misfits_said(&driver, before);
        if refused != 0 || laid != [typed] || (long - typed).abs() > 1.0e-4 {
            wrong.push(format!("{typed}: refused {refused} times, the dimension {laid:?}, the side {long}"));
        }
    }
    driver.quit();
    assert!(wrong.is_empty(), "{wrong:#?}");
}
