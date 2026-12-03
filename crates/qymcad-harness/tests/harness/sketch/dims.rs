//! A DIMENSION BEING PLACED FOLLOWS THE POINTER AS IT IS: the dimension of a line, led off it and clicked, stands where
//! the pointer stood - near the line as far off - none of the places caught on the line by its own snaps; led to the
//! side of a horizontal line, past its end, it still measures the length, never the height of the line, which is
//! nothing.
//!
//! Reported behaviour: the dimension followed the snapped pointer, the snaps of the very line being dimensioned caught
//! it, and it stuck on the line; the bottom of a rectangle, the pointer led up and to the left, showed a vertical
//! dimension of 0.0.

use qymcad_doc::{ConstraintKind, DistanceAxis, LabelStand, ValueInput};
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_tool::{Aim, code};

use super::open_sketch;
use crate::{start, undo_steps};

mod between;

/// A linear dimension of the open sketch: what it measures, its number, how far its line stands off.
#[derive(Clone, Copy, Debug)]
struct Linear {
    axis: DistanceAxis,
    number: f64,
    off: Option<f64>,
}

fn linear_dimensions(driver: &mut Driver) -> Vec<Linear> {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let held = doc.sketch(sketch).expect("the sketch held");
            held.constraints
                .iter()
                .filter_map(|constraint| {
                    let ConstraintKind::Distance { axis, .. } = &constraint.kind else { return None };
                    let dimension = constraint.dimension()?;
                    let ValueInput::Literal(number) = dimension.value.input() else { return None };
                    let off = match dimension.label.stand {
                        LabelStand::Off(length) => Some(length.mm),
                        LabelStand::Default | LabelStand::Toward(_) => None,
                    };
                    Some(Linear { axis: *axis, number: *number, off })
                })
                .collect()
        })
        .expect("the program runs")
}

/// The fixture's line from (-20, 0) to (20, 0) dimensioned: the tool taken, the line clicked at (10, 0), the
/// pointer led to `to` in ten steps and clicked there, the value left as measured.
fn placed_at(name: &str, to: Point2) -> Vec<Linear> {
    let mut driver = start(name);
    Fixture::LineInSketch.build(&mut driver).expect("a line in a sketch");
    let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
    driver.take(&tool).expect("taken");
    let from = Point2 { x: 10.0, y: 0.0 };
    driver.click_aim(&Aim::Sheet(from)).expect("the line clicked");
    for step in 1..=10 {
        let share = (f64::from(step) / 10.0).min(1.0);
        let at = Point2 { x: from.x + (to.x - from.x) * share, y: from.y + (to.y - from.y) * share };
        let pos = driver.aim(&Aim::Sheet(at)).expect("on screen");
        driver.move_to(pos);
    }
    driver.click_aim(&Aim::Sheet(to)).expect("the place clicked");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let laid = linear_dimensions(&mut driver);
    driver.quit();
    laid
}

#[test]
fn a_dimension_placed_off_its_line_stands_where_the_pointer_stood() {
    let mut faults = Vec::new();
    for off in [1.5, 3.0, 6.0, 10.0] {
        let laid = placed_at("dim-follows", Point2 { x: 10.0, y: -off });
        match laid.as_slice() {
            [one] => {
                if (one.number - 40.0).abs() > 1e-6 {
                    faults.push(format!("placed {off} below, the dimension measures {}", one.number));
                }
                if one.off.is_none_or(|stood| (stood.abs() - off).abs() > 0.25) {
                    faults.push(format!("placed {off} below the line, the dimension stands {:?} off", one.off));
                }
            }
            many => faults.push(format!("placed {off} below, {} dimensions laid: {many:?}", many.len())),
        }
    }
    assert!(faults.is_empty(), "the dimension did not stand where the pointer stood:\n{}", faults.join("\n"));
}

#[test]
fn a_dimension_led_to_the_side_of_a_horizontal_line_keeps_its_length() {
    let laid = placed_at("dim-side", Point2 { x: -25.0, y: 8.0 });
    assert!(
        matches!(laid.as_slice(), [one] if (one.number - 40.0).abs() < 1e-6 && one.axis != DistanceAxis::Vertical),
        "led to the side of a horizontal line of 40, the dimension laid is {laid:?}"
    );
}

/// THE BOX OF A DIMENSION OPENS ONLY ONCE ITS LABEL IS PUT, as the released box of a length did: the side of the
/// fixture's rectangle clicked with the dimension tool shows no field yet, and the label put 8 below the side lands
/// there, the dimension's line standing 8 off. Reported behaviour: the box opened on the first click and stood 1 to 22 mm
/// under the side, so the click that put the label below it went into the box and the width stood on its line.
#[test]
fn the_box_of_a_dimension_opens_after_its_label_is_put_so_the_label_lands_where_clicked() {
    let mut driver = start("dim-box-after-label");
    Fixture::RectangleInSketch.build(&mut driver).expect("a rectangle in a sketch");
    let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 0.0 })).expect("the bottom side clicked");
    let early: Vec<String> = driver
        .harness()
        .held(|held| held.shown_fields().iter().map(|field| field.key.as_str().to_owned()).collect())
        .unwrap_or_default();
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: -8.0 })).expect("the label put below");
    let late = driver.harness().held(|held| held.shown_fields().len()).unwrap_or(0);
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let laid = linear_dimensions(&mut driver);
    driver.quit();
    let mut faults = Vec::new();
    if !early.is_empty() || late == 0 {
        faults.push(format!("fields shown after the side clicked: {early:?}; after the label put: {late}"));
    }
    match laid.as_slice() {
        [one] if one.off.is_some_and(|off| (off.abs() - 8.0).abs() < 0.5) => {}
        other => faults.push(format!("laid {other:?}, wanted one dimension standing 8 off")),
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Every number the dimensions of the open sketch hold.
pub(super) fn dimension_numbers(driver: &mut Driver) -> Vec<f64> {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let held = doc.sketch(sketch).expect("the sketch held");
            held.constraints
                .iter()
                .filter_map(|constraint| match constraint.dimension()?.value.input() {
                    ValueInput::Literal(number) => Some(*number),
                    ValueInput::Formula(_) => None,
                })
                .collect()
        })
        .expect("the program runs")
}

/// One way of laying a linear dimension: what is drawn first beside the fixture's line along y = 0, the clicks of the
/// tool (the last puts the label), and the number the dimension measures.
struct Between {
    name: &'static str,
    drawn: fn(&mut Driver),
    clicks: [Point2; 3],
    number: f64,
}

/// A line from (-20, 10) to (20, 10), parallel to the fixture's.
fn parallel(driver: &mut Driver) {
    super::chain(driver, &[Point2 { x: -20.0, y: 10.0 }, Point2 { x: 20.0, y: 10.0 }]);
}

/// A point standing alone at (5, 7).
fn lone_point(driver: &mut Driver) {
    let tool = driver.tool("sketch", code!("point")).expect("the point tool");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 5.0, y: 7.0 })).expect("the point put");
    driver.put_down().expect("put down");
}

/// A circle of radius 5 about (0, 30).
fn circle(driver: &mut Driver) {
    let tool = driver.tool("sketch", code!("circle")).expect("the circle tool");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 0.0, y: 30.0 })).expect("the centre");
    driver.click_aim(&Aim::Sheet(Point2 { x: 5.0, y: 30.0 })).expect("the rim");
    driver.settle().expect("settled");
    driver.put_down().expect("put down");
}

/// An ellipse about (0, 30), its major semi-axis 8 along X and its minor 4.
fn ellipse(driver: &mut Driver) {
    let tool = driver.tool("sketch", code!("ellipse")).expect("the ellipse tool");
    driver.take(&tool).expect("taken");
    for at in [Point2 { x: 0.0, y: 30.0 }, Point2 { x: 8.0, y: 30.0 }, Point2 { x: 0.0, y: 34.0 }] {
        driver.click_aim(&Aim::Sheet(at)).expect("a click of the ellipse");
    }
    driver.settle().expect("settled");
    driver.put_down().expect("put down");
}

/// THE LINEAR DIMENSION BETWEEN WHAT IS CLICKED: two parallel lines measure the gap between them, a point and a line
/// the distance of the point from the line, a circle or an ellipse and a line the least distance between them.
/// Coverage of an outcome equal to the
/// released one.
#[test]
fn a_dimension_between_two_things_clicked_measures_what_lies_between_them() {
    let cases = [
        Between {
            name: "parallel lines",
            drawn: parallel,
            clicks: [Point2 { x: 10.0, y: 0.0 }, Point2 { x: 10.0, y: 10.0 }, Point2 { x: 30.0, y: 5.0 }],
            number: 10.0,
        },
        Between {
            name: "a point and a line",
            drawn: lone_point,
            clicks: [Point2 { x: 5.0, y: 7.0 }, Point2 { x: 12.0, y: 0.0 }, Point2 { x: 25.0, y: 3.0 }],
            number: 7.0,
        },
        Between {
            name: "a circle and a line",
            drawn: circle,
            clicks: [Point2 { x: 3.535_533_9, y: 26.464_466 }, Point2 { x: 12.0, y: 0.0 }, Point2 { x: 15.0, y: 15.0 }],
            number: 25.0,
        },
        Between {
            name: "an ellipse and a line",
            drawn: ellipse,
            clicks: [Point2 { x: 0.0, y: 26.0 }, Point2 { x: 12.0, y: 0.0 }, Point2 { x: 15.0, y: 15.0 }],
            number: 26.0,
        },
    ];
    let mut faults = Vec::new();
    for case in &cases {
        let mut driver = start("dim-between");
        Fixture::LineInSketch.build(&mut driver).expect("a line in a sketch");
        (case.drawn)(&mut driver);
        let before = dimension_numbers(&mut driver).len();
        let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
        driver.take(&tool).expect("taken");
        for at in case.clicks {
            driver.click_aim(&Aim::Sheet(at)).expect("a click");
        }
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let numbers = dimension_numbers(&mut driver);
        let told: Vec<String> = driver.harness().told().into_iter().rev().take(2).map(|told| told.words).collect();
        driver.quit();
        let laid: Vec<f64> = numbers.into_iter().skip(before).collect();
        if !matches!(laid.as_slice(), [one] if (one - case.number).abs() < 1e-6) {
            faults.push(format!("{}: laid {laid:?}, not {}; told {told:?}", case.name, case.number));
        }
    }
    assert!(faults.is_empty(), "dimensions between two things:\n{}", faults.join("\n"));
}

/// An upright line from (10, 10) to (10, 30).
fn upright(driver: &mut Driver) {
    super::chain(driver, &[Point2 { x: 10.0, y: 10.0 }, Point2 { x: 10.0, y: 30.0 }]);
}

/// THE AXIS OF THE SHEET AS THE SECOND THING: a point standing alone at (5, 7) and the Y axis clicked at (0, 15), and an
/// upright line at x = 10 and the Y axis clicked at (0, 40), measure their distance from the axis - 5 and 10 - with the
/// label put by a third click; the line and the origin clicked measure 10 likewise; the line clicked at its middle and
/// the X axis measure 20, the point made at the middle from the axis.
#[test]
fn a_point_or_a_line_and_an_axis_of_the_sheet_measure_the_distance_from_the_axis() {
    let cases = [
        Between {
            name: "a point and the Y axis",
            drawn: lone_point,
            clicks: [Point2 { x: 5.0, y: 7.0 }, Point2 { x: 0.0, y: 15.0 }, Point2 { x: 3.0, y: 25.0 }],
            number: 5.0,
        },
        Between {
            name: "an upright line and the Y axis",
            drawn: upright,
            clicks: [Point2 { x: 10.0, y: 20.0 }, Point2 { x: 0.0, y: 40.0 }, Point2 { x: 5.0, y: 45.0 }],
            number: 10.0,
        },
        // the line clicked at its middle (10, 20) is a point made there, 20 off the X axis (the axis clicked past the
        // end of the fixture's line along y = 0)
        Between {
            name: "an upright line at its middle and the X axis",
            drawn: upright,
            clicks: [Point2 { x: 10.0, y: 20.0 }, Point2 { x: 40.0, y: 0.0 }, Point2 { x: 45.0, y: 5.0 }],
            number: 20.0,
        },
        Between {
            name: "an upright line and the origin",
            drawn: upright,
            clicks: [Point2 { x: 10.0, y: 20.0 }, Point2 { x: 0.0, y: 0.0 }, Point2 { x: 5.0, y: 45.0 }],
            number: 10.0,
        },
    ];
    let mut faults = Vec::new();
    for case in &cases {
        let mut driver = start("dim-axis");
        Fixture::LineInSketch.build(&mut driver).expect("a line in a sketch");
        (case.drawn)(&mut driver);
        let before = dimension_numbers(&mut driver).len();
        let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
        driver.take(&tool).expect("taken");
        for at in case.clicks {
            driver.click_aim(&Aim::Sheet(at)).expect("a click");
        }
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let numbers = dimension_numbers(&mut driver);
        let told: Vec<String> = driver.harness().told().into_iter().rev().take(2).map(|told| told.words).collect();
        driver.quit();
        let laid: Vec<f64> = numbers.into_iter().skip(before).collect();
        if !matches!(laid.as_slice(), [one] if (one - case.number).abs() < 1e-6) {
            faults.push(format!("{}: laid {laid:?}, not {}; told {told:?}", case.name, case.number));
        }
    }
    assert!(faults.is_empty(), "dimensions from an axis:\n{}", faults.join("\n"));
}

/// THE AXIS FIRST WAITS FOR THE SECOND THING, A CIRCLE ALONE IS ITS DIAMETER: the Y axis clicked first lays no length of
/// its own and the point at (5, 7) clicked after it is measured from it - 5; a circle of radius 5 clicked alone and its
/// label put measures its diameter - 10 (released: an axis picked first offered no temporary length and waited for the
/// second element; a circle picked first was its diameter). Coverage of outcomes equal to the released ones.
#[test]
fn an_axis_first_waits_for_the_second_thing_and_a_circle_alone_is_its_diameter() {
    let cases = [
        Between {
            name: "the Y axis, then a point",
            drawn: lone_point,
            clicks: [Point2 { x: 0.0, y: 15.0 }, Point2 { x: 5.0, y: 7.0 }, Point2 { x: 3.0, y: 25.0 }],
            number: 5.0,
        },
        Between {
            name: "a circle alone",
            drawn: circle,
            clicks: [
                Point2 { x: 3.535_533_9, y: 26.464_466 },
                Point2 { x: 15.0, y: 40.0 },
                Point2 { x: 15.0, y: 40.0 },
            ],
            number: 10.0,
        },
    ];
    let mut faults = Vec::new();
    for case in &cases {
        let mut driver = start("dim-first");
        Fixture::LineInSketch.build(&mut driver).expect("a line in a sketch");
        (case.drawn)(&mut driver);
        let before = dimension_numbers(&mut driver).len();
        let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
        driver.take(&tool).expect("taken");
        // the third click of the circle stands where its label was put: the label is put once
        let clicks = if case.clicks[1] == case.clicks[2] { &case.clicks[..2] } else { &case.clicks[..] };
        for at in clicks {
            driver.click_aim(&Aim::Sheet(*at)).expect("a click");
        }
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let numbers = dimension_numbers(&mut driver);
        driver.quit();
        let laid: Vec<f64> = numbers.into_iter().skip(before).collect();
        if !matches!(laid.as_slice(), [one] if (one - case.number).abs() < 1e-6) {
            faults.push(format!("{}: laid {laid:?}, not {}", case.name, case.number));
        }
    }
    assert!(faults.is_empty(), "the first thing of a dimension:\n{}", faults.join("\n"));
}

/// A DIMENSION LED AND LEFT LAYS NOTHING: the line of the fixture clicked with the dimension tool and its length led
/// by the pointer, then Esc until the tool is down - or the line tool taken in its place - leaves the sketch as it was:
/// no dimension, no step of undo (released: Esc while the temporary length followed the pointer gave the sketch back
/// as before the pick, and so did another tool taken). Coverage of an equal outcome: this program's dimension is a draft
/// until Enter.
#[test]
fn a_dimension_led_and_left_by_esc_or_another_tool_lays_nothing() {
    let mut faults = Vec::new();
    for by_esc in [true, false] {
        let mut driver = start("dim-left");
        Fixture::LineInSketch.build(&mut driver).expect("a line in a sketch");
        let before = dimension_numbers(&mut driver).len();
        let was = undo_steps(&driver);
        let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
        driver.take(&tool).expect("taken");
        driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 0.0 })).expect("the line");
        let led = driver.aim(&Aim::Sheet(Point2 { x: 10.0, y: 12.0 })).expect("on screen");
        driver.rest_over(led);
        if by_esc {
            let mut presses = 0;
            while driver.tool_in_hand().is_some() && presses < 5 {
                driver.escape().expect("Esc");
                presses += 1;
            }
        } else {
            let line = driver.tool("sketch", code!("line")).expect("the line tool");
            driver.take(&line).expect("the line tool taken");
        }
        driver.settle().expect("settled");
        let after = dimension_numbers(&mut driver).len();
        let now = undo_steps(&driver);
        driver.quit();
        if after != before || now != was {
            let how = if by_esc { "Esc" } else { "another tool" };
            faults.push(format!("{how}: dimensions {before} -> {after}, steps {was} -> {now}"));
        }
    }
    assert!(faults.is_empty(), "a dimension left:\n{}", faults.join("\n"));
}

/// A DIMENSION IS SELECTED BY ITS TEXT OR ITS LINE: on the sized rectangle, with nothing in hand, a click on the label of
/// the height (laid 8 right of the right side, at (48, 15), its text turned along its upright line) selects that
/// dimension alone, and so does a click on its line at (48, 4). Coverage of an equal outcome.
#[test]
fn a_dimension_is_selected_by_a_click_on_its_text_or_its_line() {
    let mut faults = Vec::new();
    for at in [Point2 { x: 48.0, y: 15.0 }, Point2 { x: 48.0, y: 4.0 }] {
        let mut driver = start("dim-selected");
        Fixture::SizedRectangleInSketch.build(&mut driver).expect("a sized rectangle");
        if driver.tool_in_hand().is_some() {
            driver.put_down().expect("put down");
        }
        driver.click_aim(&Aim::Sheet(at)).expect("a click");
        let picked = driver
            .harness()
            .read(|read| {
                let doc = read.doc();
                read.selection()
                    .items()
                    .iter()
                    .map(|picked| {
                        let qymcad_doc::ItemRef::Record(qymcad_doc::AnyId::Constraint(id)) = picked.item else {
                            return format!("{:?}", picked.item);
                        };
                        doc.sketches()
                            .iter()
                            .find_map(|sketch| sketch.constraints.get(id))
                            .and_then(|constraint| constraint.dimension())
                            .map_or_else(|| "a constraint".to_owned(), |_| "a dimension".to_owned())
                    })
                    .collect::<Vec<_>>()
            })
            .expect("the program runs");
        driver.quit();
        if picked != ["a dimension"] {
            faults.push(format!("a click at {at:?} selected {picked:?}"));
        }
    }
    assert!(faults.is_empty(), "a dimension selected:\n{}", faults.join("\n"));
}

/// What a sloping line from (40, 10) to (70, 30) gets when its label is put at `to`, with the pointer led there.
fn sloping_placed_at(to: Point2) -> Vec<Linear> {
    let mut driver = start("dim-orientation");
    Fixture::LineInSketch.build(&mut driver).expect("a line in a sketch");
    let exact = qymcad_tool::SwitchIs { key: qymcad_tool::SwitchKey::of(code!("no-ties")), is: qymcad_tool::Lit::On };
    let line = driver.tool("sketch", code!("line")).expect("the line tool");
    driver.take(&line).expect("taken");
    driver.set_switch(&exact).expect("no ties");
    driver.click_aim(&Aim::Sheet(Point2 { x: 40.0, y: 10.0 })).expect("the start");
    driver.click_aim(&Aim::Sheet(Point2 { x: 70.0, y: 30.0 })).expect("the end");
    driver.put_down().expect("put down");
    let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
    driver.take(&tool).expect("taken");
    let from = Point2 { x: 55.0, y: 20.0 };
    driver.click_aim(&Aim::Sheet(from)).expect("the line clicked");
    for step in 1..=10 {
        let share = f64::from(step) / 10.0;
        let at = Point2 { x: from.x + (to.x - from.x) * share, y: from.y + (to.y - from.y) * share };
        let pos = driver.aim(&Aim::Sheet(at)).expect("on screen");
        driver.move_to(pos);
    }
    driver.click_aim(&Aim::Sheet(to)).expect("the place clicked");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let laid = linear_dimensions(&mut driver);
    driver.quit();
    laid
}

/// Where a label is led and what the dimension then measures.
struct Led {
    to: Point2,
    axis: DistanceAxis,
    number: f64,
}

/// THE WAY A DIMENSION MEASURES FOLLOWS WHERE ITS LABEL IS LED: a line from (40, 10) to (70, 30) dimensioned with the
/// label led far to its side measures its rise (20, upright), led far above it its run (30, level), and led square off
/// its middle its length (36.06, aligned) - one way more than 1.7 times the other picks that way.
/// Coverage of an equal outcome.
#[test]
fn a_dimension_of_a_sloping_line_measures_the_way_its_label_is_led() {
    let rows = [
        Led { to: Point2 { x: 95.0, y: 22.0 }, axis: DistanceAxis::Vertical, number: 20.0 },
        Led { to: Point2 { x: 57.0, y: 60.0 }, axis: DistanceAxis::Horizontal, number: 30.0 },
        Led { to: Point2 { x: 51.0, y: 26.0 }, axis: DistanceAxis::Aligned, number: 13.0_f64.sqrt() * 10.0 },
    ];
    let mut faults = Vec::new();
    for Led { to, axis, number } in rows {
        let laid = sloping_placed_at(to);
        let fits = |one: &Linear| one.axis == axis && (one.number - number).abs() < 0.05;
        if !laid.iter().any(fits) {
            faults.push(format!("the label put at {to:?}: laid {laid:?}, wanted {axis:?} {number:.2}"));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// The angles the dimensions of the open sketch hold, as typed or measured.
fn angle_numbers(driver: &mut Driver) -> Vec<f64> {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let held = doc.sketch(sketch).expect("the sketch held");
            held.constraints
                .iter()
                .filter(|c| matches!(c.kind, ConstraintKind::Angle { .. } | ConstraintKind::AngleLines { .. }))
                .filter_map(|c| {
                    let ValueInput::Literal(number) = c.dimension()?.value.input() else { return None };
                    Some(*number)
                })
                .collect()
        })
        .expect("the program runs")
}

/// THE ANGLE OF TWO LINES IS THEIR OPENING: the two lines of the fixture from the origin (along X and at 45 deg)
/// clicked with the angle tool and the label put between them, Enter with nothing typed lays the angle as it stands,
/// 45 deg. Coverage of an equal
/// outcome.
#[test]
fn the_angle_of_two_lines_is_their_opening() {
    let mut driver = start("dim-angle-opening");
    Fixture::TwoLinesInSketch.build(&mut driver).expect("two lines");
    let tool = driver.tool("sketch", code!("dim-angle")).expect("the angle tool");
    driver.take(&tool).expect("taken");
    for at in [Point2 { x: 20.0, y: 0.0 }, Point2 { x: 14.14, y: 14.14 }, Point2 { x: 12.0, y: 5.0 }] {
        driver.click_aim(&Aim::Sheet(at)).expect("a click");
    }
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let angles = angle_numbers(&mut driver);
    driver.quit();
    assert!(
        matches!(angles.as_slice(), [one] if (one - 45.0).abs() < 0.2),
        "the angle of the two lines laid {angles:?}, not their opening of 45"
    );
}

/// The linear dimensions of the open sketch with whether each is a reference.
fn modes(driver: &mut Driver) -> Vec<qymcad_doc::DimMode> {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let held = doc.sketch(sketch).expect("the sketch held");
            held.constraints.iter().filter_map(|c| c.dimension().map(|d| d.mode)).collect()
        })
        .expect("the program runs")
}

/// A DIMENSION THE OTHERS HOLD IS LAID AS A REFERENCE, WHATEVER IS TYPED: the top side of the rectangle whose width
/// the bottom's dimension holds, dimensioned and closed with nothing typed or with 50 typed, is a third dimension laid
/// as a reference measuring 40; nothing is refused and the rectangle stays 40 wide. Red
/// before (50 typed): a length laid driving at 50, arguing with the width.
#[test]
fn a_dimension_the_others_hold_is_a_reference_whatever_is_typed() {
    let mut faults = Vec::new();
    for typed in [None, Some("50")] {
        let mut driver = start("dim-held-by-others");
        Fixture::SizedRectangleInSketch.build(&mut driver).expect("a sized rectangle");
        let before = modes(&mut driver);
        let said = driver.harness().told_count();
        let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
        driver.take(&tool).expect("taken");
        driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 30.0 })).expect("the top side clicked");
        driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 38.0 })).expect("the label put above");
        if let Some(text) = typed {
            driver.type_field(&qymcad_tool::FieldKey::of(code!("value")), text).expect("typed");
        }
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let refused = driver.harness().told_since(said).iter().any(|told| told.tone == qymcad_phrase::Tone::Refusal)
            || driver.harness().held(|held| matches!(held.stage, qymcad_tool::Stage::Refused { .. })) == Some(true);
        driver.put_down().expect("put down");
        let after = modes(&mut driver);
        let numbers = dimension_numbers(&mut driver);
        driver.quit();
        let added: Vec<_> = after.iter().skip(before.len()).collect();
        let fifty = numbers.iter().any(|n| (n - 50.0).abs() < 1e-6);
        if added != [&qymcad_doc::DimMode::Driven] || refused || fifty {
            faults.push(format!("{typed:?} typed: added {added:?}, refused {refused}, numbers {numbers:?}"));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// THE RADIUS TOOL BY A POLYGON OPENS THE BOX OF THE POLYGON: a hexagon about (60, 0) with a corner at (80, 0), the
/// radius tool clicked on a side half a millimetre off the rim of its circle, by the corner - the polygon tool is taken
/// on the polygon (its box of sides, radius and turn) and "The radius of the polygon circle - type a value" said as
/// information. Red before: refused with "click nearer a circle", the radius tool kept.
#[test]
fn the_radius_tool_by_a_polygon_opens_the_box_of_the_polygon() {
    let mut driver = start("radius-by-a-polygon");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let polygon = driver.tool("sketch", code!("polygon")).expect("the polygon tool");
    driver.take(&polygon).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 60.0, y: 0.0 })).expect("the centre");
    driver.click_aim(&Aim::Sheet(Point2 { x: 80.0, y: 0.0 })).expect("a corner");
    driver.settle().expect("settled");
    driver.put_down().expect("put down");
    let radius = driver.tool("sketch", code!("dim-radius")).expect("the radius tool");
    driver.take(&radius).expect("taken");
    let before = driver.harness().told_count();
    driver.click_aim(&Aim::Sheet(Point2 { x: 79.5, y: 0.866 })).expect("a side by the corner");
    driver.settle().expect("settled");
    let told: Vec<String> = driver.harness().words_since(before);
    let in_hand = driver.tool_in_hand().map(|id| id.tool.as_str().to_owned());
    driver.quit();
    assert_eq!(in_hand.as_deref(), Some("polygon"), "the tool in hand after the click; said {told:?}");
    assert_eq!(told, vec!["The radius of the polygon circle \u{2014} type a value".to_owned()], "said");
}

/// HOW A BOX OF A POLYGON THE RADIUS TOOL HANDED OVER IS LET GO.
#[derive(Clone, Copy, Debug)]
enum LetGo {
    /// A radius typed and Enter.
    Typed,
    /// Esc once.
    Esc,
}

/// THE POLYGON THE RADIUS TOOL HANDED OVER IS LET GO WITH ITS BOX: the hexagon of the probe above opened by the radius
/// tool clicked by its corner, then a radius of 25 typed and Enter, or Esc once - the polygon tool is no longer in
/// hand, as a box reopened by a double click goes with its tool. Reported behaviour: after the edit the polygon tool
/// stood in hand, which the person had not taken, the next click drew a new polygon, and Esc had to be pressed twice.
#[test]
fn the_polygon_the_radius_tool_handed_over_is_let_go_with_its_box() {
    let mut faults = Vec::new();
    for end in [LetGo::Typed, LetGo::Esc] {
        let mut driver = start(&format!("radius-hand-over-{end:?}"));
        Fixture::LineInSketch.build(&mut driver).expect("a sketch");
        let polygon = driver.tool("sketch", code!("polygon")).expect("the polygon tool");
        driver.take(&polygon).expect("taken");
        driver.click_aim(&Aim::Sheet(Point2 { x: 60.0, y: 0.0 })).expect("the centre");
        driver.click_aim(&Aim::Sheet(Point2 { x: 80.0, y: 0.0 })).expect("a corner");
        driver.settle().expect("settled");
        driver.put_down().expect("put down");
        let radius = driver.tool("sketch", code!("dim-radius")).expect("the radius tool");
        driver.take(&radius).expect("taken");
        driver.click_aim(&Aim::Sheet(Point2 { x: 79.5, y: 0.866 })).expect("a side by the corner");
        driver.settle().expect("settled");
        match end {
            LetGo::Typed => {
                driver.type_field(&qymcad_tool::FieldKey::of(code!("radius")), "25").expect("the radius typed");
                driver.enter().expect("Enter");
            }
            LetGo::Esc => driver.escape().expect("Esc"),
        }
        driver.settle().expect("settled");
        let in_hand = driver.tool_in_hand().map(|id| id.tool.as_str().to_owned());
        driver.quit();
        if in_hand.as_deref() == Some("polygon") {
            faults.push(format!("{end:?}: the polygon tool still in hand"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A distance of the open sketch: what it measures, and where its two points stand.
#[derive(Clone, Copy, Debug)]
struct Apart {
    number: f64,
    ends: [Point2; 2],
}

/// A NUMBER A TOOL PUTS IN A FIELD READS IN THE DECIMALS OF THE SETTINGS: a line from (0, 10) to (10, 20), 14.142...
/// long, the dimension taken and the line clicked - its field reads the length in the two decimals the settings show a
/// length in, "14.14", as a number typed is shown, while the number it holds stays whole. Reported behaviour: the
/// fields a tool filled read three and four decimals and more, past the setting of the decimals.
#[test]
fn a_number_a_tool_puts_in_a_field_reads_in_the_decimals_of_the_settings() {
    let mut driver = start("dim-decimals");
    Fixture::LineInSketch.build(&mut driver).expect("a line in a sketch");
    super::chain(&mut driver, &[Point2 { x: 0.0, y: 10.0 }, Point2 { x: 10.0, y: 20.0 }]);
    let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 5.0, y: 15.0 })).expect("the sloping line clicked");
    driver.settle().expect("settled");
    let key = qymcad_tool::FieldKey::new("value").expect("a key");
    let text = driver.harness().held(|tool| tool.state.entry(&key).map(|entry| entry.text.clone())).flatten();
    let number = driver
        .harness()
        .held(|tool| match tool.state.entry(&key).and_then(|entry| entry.input.value()) {
            Some(ValueInput::Literal(number)) => Some(*number),
            Some(ValueInput::Formula(_)) | None => None,
        })
        .flatten();
    driver.quit();
    let whole = std::f64::consts::SQRT_2 * 10.0;
    assert!(
        text.as_deref() == Some("14.14") && number.is_some_and(|number| (number - whole).abs() < 1e-9),
        "the field reads {text:?} holding {number:?}"
    );
}
