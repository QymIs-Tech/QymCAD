//! A CIRCLE AND AN ARC TAKE A SIZE ONLY WHEN IT IS TYPED: drawn, each opens the field of its size - a diameter, a
//! radius - and lays it as a dimension only when a value is typed and the field closed with Enter. Closed untouched,
//! or with Esc, the shape is left free, and a free shape shows no number of its own. A double click on a free circle
//! opens the same field, and lays a size by the same rule.
//!
//! Reported behaviour: on circles a radius was always put, even with no value typed, and it nailed the circle down.

use qymcad_doc::{EntityKind, RoundSize};
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_tool::{Aim, Code, FieldKey, code};

use super::{RoundHeld, round_sizes, words_drawn};
use crate::{start, undo_steps};

/// How the field of a shape just drawn is closed.
#[derive(Clone, Copy, Debug)]
enum Close {
    /// Enter, nothing typed.
    Untouched,
    /// Esc, nothing typed.
    Escaped,
    /// A value typed, then Enter.
    Typed,
    /// A value typed, then Esc.
    TypedThenEscaped,
}

const EVERY_CLOSE: [Close; 4] = [Close::Untouched, Close::Escaped, Close::Typed, Close::TypedThenEscaped];

/// The value typed.
const TYPED: f64 = 50.0;

/// A round shape the check draws.
struct Round {
    tool: Code,
    clicks: [Point2; 3],
    clicks_used: usize,
    size: RoundSize,
    field: Code,
}

/// A circle by its centre (0, 30) and a point of its rim, 10 in radius; an arc by its centre (40, 30), start and end,
/// 10 in radius. Both clear of the fixture's line along y = 0.
const ROUNDS: [Round; 2] = [
    Round {
        tool: code!("circle"),
        clicks: [Point2 { x: 0.0, y: 30.0 }, Point2 { x: 10.0, y: 30.0 }, Point2 { x: 0.0, y: 0.0 }],
        clicks_used: 2,
        size: RoundSize::Diameter,
        field: code!("diameter"),
    },
    Round {
        tool: code!("arc"),
        clicks: [Point2 { x: 40.0, y: 30.0 }, Point2 { x: 50.0, y: 30.0 }, Point2 { x: 40.0, y: 40.0 }],
        clicks_used: 3,
        size: RoundSize::Radius,
        field: code!("radius"),
    },
];

fn close(driver: &mut Driver, how: Close, field: &Code) {
    let typed = format!("{TYPED}");
    match how {
        Close::Untouched => driver.enter().expect("Enter"),
        Close::Escaped => driver.escape().expect("Esc"),
        Close::Typed => {
            driver.type_field(&FieldKey::of(field.clone()), &typed).expect("the size typed");
            driver.enter().expect("Enter");
        }
        Close::TypedThenEscaped => {
            driver.type_field(&FieldKey::of(field.clone()), &typed).expect("the size typed");
            driver.escape().expect("Esc");
        }
    }
}

/// Words on screen that read as the size of a rim: a diameter sign or `R` before a digit.
fn rim_labels(driver: &Driver) -> Vec<String> {
    words_drawn(driver)
        .into_iter()
        .filter(|words| {
            let rest = words.strip_prefix('\u{d8}').or_else(|| words.strip_prefix('R'));
            rest.is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
        })
        .collect()
}

fn wanted(how: Close, size: RoundSize) -> Vec<RoundHeld> {
    match how {
        Close::Typed => vec![RoundHeld { size, number: TYPED }],
        Close::Untouched | Close::Escaped | Close::TypedThenEscaped => Vec::new(),
    }
}

#[test]
fn a_circle_and_an_arc_drawn_take_a_size_only_when_typed() {
    let mut faults = Vec::new();
    for round in &ROUNDS {
        for how in EVERY_CLOSE {
            let mut driver = start("size-when-typed");
            Fixture::LineInSketch.build(&mut driver).expect("a sketch");
            let tool = driver.tool("sketch", round.tool.clone()).expect("the tool");
            driver.take(&tool).expect("taken");
            for at in &round.clicks[..round.clicks_used] {
                driver.click_aim(&Aim::Sheet(*at)).expect("a click of the shape");
            }
            let open = driver
                .harness()
                .held(|held| held.shown_fields().iter().any(|f| f.key == FieldKey::of(round.field.clone())));
            if open != Some(true) {
                faults.push(format!("the {} drawn opened no field of its size", round.tool));
                driver.quit();
                continue;
            }
            close(&mut driver, how, &round.field);
            driver.put_down().expect("put down");
            let got = round_sizes(&mut driver);
            let want = wanted(how, round.size);
            if got != want {
                faults.push(format!("the {} closed {how:?}: sizes laid {got:?}, wanted {want:?}", round.tool));
            }
            if want.is_empty() && !rim_labels(&driver).is_empty() {
                faults.push(format!("the {} closed {how:?} is free and shows {:?}", round.tool, rim_labels(&driver)));
            }
            driver.quit();
        }
    }
    assert!(faults.is_empty(), "the size of a circle or an arc:\n{}", faults.join("\n"));
}

#[test]
fn a_double_click_on_a_free_circle_lays_a_size_only_when_typed() {
    let mut faults = Vec::new();
    let circle = &ROUNDS[0];
    for how in EVERY_CLOSE {
        let mut driver = start("double-click-free-circle");
        Fixture::LineInSketch.build(&mut driver).expect("a sketch");
        let tool = driver.tool("sketch", circle.tool.clone()).expect("the tool");
        driver.take(&tool).expect("taken");
        for at in &circle.clicks[..circle.clicks_used] {
            driver.click_aim(&Aim::Sheet(*at)).expect("a click of the shape");
        }
        driver.escape().expect("Esc");
        driver.put_down().expect("put down");
        assert!(round_sizes(&mut driver).is_empty(), "GUARD: the circle is free");
        let rim = driver.aim(&Aim::Sheet(Point2 { x: 0.0, y: 40.0 })).expect("the rim on screen");
        driver.double_click(rim).expect("a double click on the rim");
        let open = driver
            .harness()
            .held(|held| held.shown_fields().iter().any(|f| f.key == FieldKey::of(circle.field.clone())));
        if open != Some(true) {
            faults.push(format!("{how:?}: a double click on the circle opened no field"));
            driver.quit();
            continue;
        }
        close(&mut driver, how, &circle.field);
        driver.put_down().expect("put down");
        let got = round_sizes(&mut driver);
        let want = wanted(how, circle.size);
        if got != want {
            faults.push(format!("a double click on a free circle closed {how:?}: sizes {got:?}, wanted {want:?}"));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "a double click on a free circle:\n{}", faults.join("\n"));
}

/// THE BOX OF EVERY SHAPE A DRAWING TOOL LAYS, closed by Enter with nothing typed: the box goes, the shape stays as it
/// was laid (the document as before the Enter), nothing is refused, and the tool stays in hand for the next shape.
/// Apply stands green there, and Enter is what it does. Every drawing tool of the registry whose ordinary clicks open
/// a box of sizes is driven.
#[test]
fn enter_in_the_untouched_box_of_every_shape_closes_it_keeps_the_tool_and_lays_nothing() {
    let mut driver = start("enter-in-an-untouched-box");
    let contracts: Vec<_> = driver
        .harness()
        .contracts()
        .into_iter()
        .filter(|contract| {
            driver.harness().spec(&contract.tool).is_some_and(|spec| matches!(spec.flow, qymcad_tool::Flow::Drawing(_)))
        })
        .collect();
    let mut opened = 0;
    let mut faults = Vec::new();
    for contract in &contracts {
        let tool = &contract.tool;
        driver.put_down().expect("put down");
        Fixture::build_named(&contract.fixture, &mut driver).expect("the fixture");
        driver.take(tool).expect("the tool taken");
        for aim in &contract.picks {
            driver.click_aim(aim).expect("a click of the shape");
        }
        let boxed = driver
            .harness()
            .held(|held| {
                matches!(held.spec.flow, qymcad_tool::Flow::Drawing(_))
                    && held.state.editing.kind() == qymcad_tool::EditingKind::Existing
                    && !held.shown_fields().is_empty()
            })
            .unwrap_or(false);
        if !boxed {
            continue;
        }
        opened += 1;
        let key = |driver: &Driver| driver.harness().read(|read| read.state().key);
        let before = key(&driver);
        let said = driver.harness().told_count();
        driver.enter().expect("Enter");
        let name = tool.tool.as_str();
        if key(&driver) != before {
            faults.push(format!("{name}: Enter in the untouched box changed the document"));
        }
        let refused: Vec<String> = driver
            .harness()
            .told_since(said)
            .iter()
            .filter(|told| told.tone == qymcad_phrase::Tone::Refusal || told.tone == qymcad_phrase::Tone::Error)
            .map(|told| told.words.clone())
            .collect();
        if !refused.is_empty() {
            faults.push(format!("{name}: Enter in the untouched box was refused: {refused:?}"));
        }
        if driver.tool_in_hand().as_ref() != Some(tool) {
            faults.push(format!("{name}: Enter in the untouched box put the tool down"));
        }
        let open = driver.harness().held(|held| held.state.editing.kind() == qymcad_tool::EditingKind::Existing);
        if open == Some(true) {
            faults.push(format!("{name}: Enter in the untouched box left the box open"));
        }
    }
    driver.quit();
    assert!(opened >= 6, "GUARD: the rectangle, circle, arc, polygon, slot and ellipse open a box; {opened} did");
    assert!(faults.is_empty(), "Enter in an untouched box:\n{}", faults.join("\n"));
}

/// The radius of the round curve the check drew (a circle, an arc) in the document shown.
fn drawn_radius(driver: &mut Driver, round: &Round) -> Option<f64> {
    match round.size {
        RoundSize::Diameter => circle_radii(driver).first().copied(),
        RoundSize::Radius => super::arc_radii(driver).first().copied(),
    }
}

/// The radius of every circle of the open sketch.
fn circle_radii(driver: &mut Driver) -> Vec<f64> {
    let sketch = super::open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            read.doc().sketch(sketch).map(|held| {
                held.entities
                    .iter()
                    .filter_map(|entity| match &entity.kind {
                        EntityKind::Circle { radius, .. } => Some(radius.mm),
                        EntityKind::Line(_)
                        | EntityKind::Arc(_)
                        | EntityKind::Ellipse { .. }
                        | EntityKind::Spline { .. } => None,
                    })
                    .collect()
            })
        })
        .flatten()
        .unwrap_or_default()
}

/// A SIZE TYPED IN THE BOX OF A SHAPE IS TRIED BEFORE ENTER: the circle or the arc just drawn takes the radius the value
/// typed gives it in the document shown, the undo list takes no step for it, and Esc gives the shape back the radius it
/// was drawn with. The released box of a shape tried each good number on the sketch as it was typed and took it back
/// on Esc.
#[test]
fn a_size_typed_in_the_box_of_a_shape_is_tried_before_enter_and_taken_back_by_esc() {
    let mut faults = Vec::new();
    for round in &ROUNDS {
        let mut driver = start("size-tried-while-typed");
        Fixture::LineInSketch.build(&mut driver).expect("a sketch");
        let tool = driver.tool("sketch", round.tool.clone()).expect("the tool");
        driver.take(&tool).expect("taken");
        for at in &round.clicks[..round.clicks_used] {
            driver.click_aim(&Aim::Sheet(*at)).expect("a click of the shape");
        }
        driver.settle().expect("settled");
        let drawn = drawn_radius(&mut driver, round);
        let steps = undo_steps(&driver);
        let field = FieldKey::of(round.field.clone());
        let want = match round.size {
            RoundSize::Diameter => TYPED / 2.0,
            RoundSize::Radius => TYPED,
        };
        driver.type_field(&field, &format!("{TYPED}")).expect("the size typed");
        driver.settle().expect("settled");
        let tried = drawn_radius(&mut driver, round);
        if tried.is_none_or(|r| (r - want).abs() > 1e-6) {
            faults.push(format!("{}: typed {TYPED}, the shape shows radius {tried:?}, wanted {want}", round.tool));
        }
        if undo_steps(&driver) != steps {
            faults.push(format!("{}: the value tried took a step of undo before Enter", round.tool));
        }
        driver.escape().expect("Esc");
        driver.escape().expect("Esc");
        driver.settle().expect("settled");
        let back = drawn_radius(&mut driver, round);
        if back != drawn {
            faults.push(format!("{}: after Esc the radius is {back:?}, drawn {drawn:?}", round.tool));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "a size tried while typed:\n{}", faults.join("\n"));
}

/// The sign a round size stands under, the one a press turns it to, and the field of that one.
struct Flip {
    /// The sign drawn first.
    sign: &'static str,
    /// The sign after a press.
    other: &'static str,
    /// The field shown after a press.
    other_field: Code,
}

/// Whether the box of the tool in hand shows a button of exactly `words`.
fn button_shows(driver: &Driver, words: &str) -> bool {
    driver.widget(words).is_some_and(|node| node.role == "Button")
}

/// THE SIGN OF A ROUND SIZE IS THE BUTTON THAT SWITCHES IT, in the place of its caption, as the released box of a circle
/// and an arc laid it (stand `the_box_of_each_shape_just_drawn`: "\u{d8}" before the 20 of a circle, "R" before the 10
/// of an arc, no caption of words): a circle drawn shows "\u{d8}" and its diameter; pressed, the button reads "R", the
/// field its radius, and a number typed lays a radius; an arc shows "R" and its radius. Red before: the box captioned
/// the size "Diameter \u{d8}" or "Radius" in words, with nothing to press.
#[test]
fn the_sign_of_a_round_size_is_a_button_that_switches_the_size_laid() {
    let mut faults = Vec::new();
    for round in &ROUNDS {
        let mut driver = start("round-sign");
        Fixture::LineInSketch.build(&mut driver).expect("a sketch");
        let tool = driver.tool("sketch", round.tool.clone()).expect("the tool");
        driver.take(&tool).expect("taken");
        for at in &round.clicks[..round.clicks_used] {
            driver.click_aim(&Aim::Sheet(*at)).expect("a click of the shape");
        }
        driver.settle().expect("settled");
        let flip = match round.size {
            RoundSize::Diameter => Flip { sign: "\u{d8}", other: "R", other_field: code!("radius") },
            RoundSize::Radius => Flip { sign: "R", other: "\u{d8}", other_field: code!("diameter") },
        };
        let Flip { sign, other, other_field } = flip;
        let name = round.tool.as_str();
        if !button_shows(&driver, sign) {
            faults.push(format!("{name}: no button {sign:?} before the size"));
            driver.quit();
            continue;
        }
        for caption in ["Diameter \u{d8}", "Radius"] {
            if driver.widget(caption).is_some() {
                faults.push(format!("{name}: the size captioned {caption:?}"));
            }
        }
        driver.press_words(sign).expect("the sign pressed");
        driver.settle().expect("settled");
        if !button_shows(&driver, other) {
            faults.push(format!("{name}: pressed {sign:?}, the button does not read {other:?}"));
        }
        let shown = driver
            .harness()
            .held(|held| held.shown_fields().iter().map(|field| field.key.as_str().to_owned()).collect::<Vec<_>>());
        // an arc shows its place below its size ([`super::reopen::ARC_FIELDS`])
        let mut wanted = vec![other_field.as_str().to_owned()];
        if round.tool == code!("arc") {
            wanted.extend(super::reopen::ARC_FIELDS.iter().skip(1).map(|field| (*field).to_owned()));
        }
        if shown != Some(wanted) {
            faults.push(format!("{name}: pressed {sign:?}, the box shows {shown:?}"));
        }
        driver.type_field(&FieldKey::of(other_field.clone()), "15").expect("typed");
        driver.enter().expect("Enter");
        driver.put_down().expect("put down");
        let other_size = match round.size {
            RoundSize::Diameter => RoundSize::Radius,
            RoundSize::Radius => RoundSize::Diameter,
        };
        let laid = round_sizes(&mut driver);
        if laid != vec![RoundHeld { size: other_size, number: 15.0 }] {
            faults.push(format!("{name}: 15 typed after {other:?} laid {laid:?}"));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
