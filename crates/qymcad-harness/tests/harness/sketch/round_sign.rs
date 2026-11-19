//! THE SIGN OF A ROUND DIMENSION IN EVERY BOX THAT SHOWS IT: the box of the radius dimension tool, the box a double
//! click on a circle or an arc held by a size opens, and the box a double click on the label of that size opens - each
//! leads the size by its sign, "\u{d8}" for a diameter and "R" for a radius, and the sign pressed and Enter switch the
//! dimension to the other size.
//!
//! Measured on the released window (stand `the_sign_of_a_round_dimension_in_its_box`): the radius tool on a circle of
//! radius 10 opened "\u{d8} 20 mm", on an arc "R 10 mm"; pressed, the sign read "R" over 10 (the circle) and
//! "\u{d8}" over 20 (the arc), and the dimension measured the other size; a double click on the label of an arc's size
//! opened the same row, and its sign pressed switched the dimension. The released box switched the dimension at the
//! press, as a step of its own; here the box changes nothing before Enter, which lays the switch.

use egui::Pos2;
use qymcad_doc::RoundSize;
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_tool::{Aim, Code, FieldKey, code};

use super::{RoundHeld, round_sizes};
use crate::start;

/// A round curve drawn by its tool, the size it is kept by, and a point of its rim.
struct Round {
    /// The tool that draws it.
    tool: Code,
    /// Its clicks.
    clicks: &'static [Point2],
    /// The size it is kept by, and the field of it in its box.
    size: RoundSize,
    /// That field.
    field: Code,
    /// The number of that size: 20 for the circle's diameter, 10 for the arc's radius.
    number: f64,
    /// A point of its rim.
    rim: Point2,
}

/// A circle about (0, 30) of radius 10; an arc about (40, 30) of radius 10 from (50, 30) to (40, 40).
const ROUNDS: [Round; 2] = [
    Round {
        tool: code!("circle"),
        clicks: &[Point2 { x: 0.0, y: 30.0 }, Point2 { x: 10.0, y: 30.0 }],
        size: RoundSize::Diameter,
        field: code!("diameter"),
        number: 20.0,
        rim: Point2 { x: 0.0, y: 40.0 },
    },
    Round {
        tool: code!("arc"),
        clicks: &[Point2 { x: 40.0, y: 30.0 }, Point2 { x: 50.0, y: 30.0 }, Point2 { x: 40.0, y: 40.0 }],
        size: RoundSize::Radius,
        field: code!("radius"),
        number: 10.0,
        rim: Point2 { x: 47.071, y: 37.071 },
    },
];

/// The door a box of the size is opened by.
#[derive(Clone, Copy, Debug)]
enum Door {
    /// The radius dimension tool clicked on the rim of a free curve.
    RadiusTool,
    /// A double click on the rim of a curve its size holds.
    Rim,
    /// A double click on the label of that size.
    Label,
}

/// The sign of a size.
fn sign(size: RoundSize) -> &'static str {
    match size {
        RoundSize::Diameter => "\u{d8}",
        RoundSize::Radius => "R",
    }
}

/// The other size.
fn other(size: RoundSize) -> RoundSize {
    match size {
        RoundSize::Diameter => RoundSize::Radius,
        RoundSize::Radius => RoundSize::Diameter,
    }
}

/// Whether the window shows a button of exactly `words`.
fn button_shows(driver: &Driver, words: &str) -> bool {
    driver.widget(words).is_some_and(|node| node.role == "Button")
}

/// Where the last frame painted the label of a size: `sign` and a number after it; the middle of the first.
fn painted_at(driver: &Driver, sign: &str) -> Option<Pos2> {
    fn find(shape: &egui::Shape, sign: &str) -> Option<Pos2> {
        if let egui::Shape::Text(text) = shape {
            let after = text.galley.text().strip_prefix(sign).and_then(|rest| rest.chars().next());
            let label = after.is_some_and(|c| c.is_ascii_digit());
            return label.then(|| text.pos + text.galley.rect.center().to_vec2());
        }
        if let egui::Shape::Vec(shapes) = shape {
            return shapes.iter().find_map(|inner| find(inner, sign));
        }
        None
    }
    driver.harness().seen().shapes.iter().find_map(|clipped| find(&clipped.shape, sign))
}

/// The curve drawn; held by its size typed when the door is not the radius tool; every tool put down.
fn lay(driver: &mut Driver, round: &Round, door: Door) {
    let tool = driver.tool("sketch", round.tool.clone()).expect("the tool");
    driver.take(&tool).expect("taken");
    for at in round.clicks {
        driver.click_aim(&Aim::Sheet(*at)).expect("a click of the shape");
    }
    driver.settle().expect("settled");
    match door {
        Door::RadiusTool => driver.escape().expect("Esc"),
        Door::Rim | Door::Label => {
            // written apart from the number the field shows, so the field takes it as typed
            let typed = format!("{:.1}", round.number);
            driver.type_field(&FieldKey::of(round.field.clone()), &typed).expect("the size typed");
            driver.enter().expect("Enter");
        }
    }
    driver.settle().expect("settled");
    driver.put_down().expect("put down");
}

/// The box of the size opened by `door`.
fn open(driver: &mut Driver, round: &Round, door: Door) -> Result<(), String> {
    match door {
        Door::RadiusTool => {
            let tool = driver.tool("sketch", code!("dim-radius")).expect("the radius tool");
            driver.take(&tool).expect("taken");
            driver.click_aim(&Aim::OnCurve(round.rim)).map_err(|e| format!("the rim clicked: {e:?}"))?;
        }
        Door::Rim => {
            let at = driver.aim(&Aim::OnCurve(round.rim)).map_err(|e| format!("the rim on screen: {e:?}"))?;
            driver.double_click(at).map_err(|e| format!("the rim double-clicked: {e:?}"))?;
        }
        Door::Label => {
            let words = sign(round.size);
            let at = painted_at(driver, words).ok_or_else(|| format!("no label {words:?} and a number painted"))?;
            driver.double_click(at).map_err(|e| format!("the label double-clicked: {e:?}"))?;
        }
    }
    driver.settle().map_err(|e| format!("settled: {e:?}"))
}

#[test]
fn the_sign_of_a_round_dimension_switches_it_in_every_box_that_shows_it() {
    let mut faults = Vec::new();
    for round in &ROUNDS {
        for door in [Door::RadiusTool, Door::Rim, Door::Label] {
            let name = format!("{} by {door:?}", round.tool.as_str());
            let mut driver = start("round-dimension-sign");
            Fixture::LineInSketch.build(&mut driver).expect("a sketch");
            lay(&mut driver, round, door);
            if let Err(why) = open(&mut driver, round, door) {
                faults.push(format!("{name}: {why}"));
                driver.quit();
                continue;
            }
            let first = sign(round.size);
            let then = sign(other(round.size));
            if !button_shows(&driver, first) {
                let held = driver.harness().held(|held| held.spec.id.tool.as_str().to_owned());
                faults.push(format!("{name}: no button {first:?} before the size; {held:?} in hand"));
                driver.quit();
                continue;
            }
            driver.press_words(first).expect("the sign pressed");
            driver.settle().expect("settled");
            if !button_shows(&driver, then) {
                faults.push(format!("{name}: pressed {first:?}, the button does not read {then:?}"));
            }
            driver.enter().expect("Enter");
            driver.settle().expect("settled");
            driver.put_down().expect("put down");
            let wanted = match round.size {
                RoundSize::Diameter => round.number / 2.0,
                RoundSize::Radius => round.number * 2.0,
            };
            let laid = round_sizes(&mut driver);
            let switched = laid.len() == 1
                && laid.iter().all(|held| held.size == other(round.size) && (held.number - wanted).abs() < 1e-6);
            if !switched {
                let want = RoundHeld { size: other(round.size), number: wanted };
                faults.push(format!("{name}: the sign pressed and Enter laid {laid:?}, wanted {want:?}"));
            }
            driver.quit();
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
