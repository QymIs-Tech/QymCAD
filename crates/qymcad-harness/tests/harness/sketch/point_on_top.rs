//! A POINT STANDS OVER THE MARKS DRAWN ACROSS IT: with nothing in hand, a click on a point picks the point and a press
//! on it drags it, though the line of a dimension or the badge of a constraint is drawn across it.
//!
//! Reported behaviour: the centre of a circle under its diameter, and the centre of a rectangle, could not be taken to
//! be dragged: the line of the dimension and the badge beside the point were taken instead.

use qymcad_doc::{AnyId, ItemRef};
use qymcad_harness::{Button, DragPath, Driver, Fixture, ToolUse};
use qymcad_math::Point2;
use qymcad_tool::{Aim, ChoiceKey, ModeIs, ModeKey, code};

use crate::start;

/// A point with a mark drawn across it.
#[derive(Clone, Copy, Debug)]
enum Marked {
    /// The centre of a circle of radius 10 about (30, 40), its diameter laid across it at 45 deg.
    CentreUnderDiameter,
    /// The centre of a rectangle drawn from its centre at (-30, 30), its badge of the middle beside it.
    CentreBesideItsBadge,
}

/// Where the press lands and where it is let go, on the sheet.
#[derive(Clone, Copy, Debug)]
struct Press {
    at: Point2,
    to: Point2,
}

/// The sketch of `case` laid, every tool put down; where its point stands and where it is dragged.
fn laid(driver: &mut Driver, case: Marked) -> Press {
    match case {
        Marked::CentreUnderDiameter => {
            Fixture::LineInSketch.build(driver).expect("a line");
            let circle = driver.tool("sketch", code!("circle")).expect("the circle tool");
            let clicks = vec![Aim::Sheet(Point2 { x: 30.0, y: 40.0 }), Aim::Sheet(Point2 { x: 40.0, y: 40.0 })];
            driver.use_tool(&ToolUse::drawn(circle, clicks)).expect("a circle drawn");
            driver.put_down().expect("put down");
            let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
            driver.take(&tool).expect("taken");
            driver.click_aim(&Aim::Sheet(Point2 { x: 37.071_068, y: 47.071_068 })).expect("the rim");
            driver.click_aim(&Aim::Sheet(Point2 { x: 55.0, y: 65.0 })).expect("the label put");
            driver.enter().expect("Enter");
            driver.put_down().expect("put down");
            Press { at: Point2 { x: 30.0, y: 40.0 }, to: Point2 { x: 24.0, y: 44.0 } }
        }
        Marked::CentreBesideItsBadge => {
            Fixture::LineInSketch.build(driver).expect("a line");
            let tool = driver.tool("sketch", code!("rect")).expect("the rectangle tool");
            let corners = vec![Aim::Sheet(Point2 { x: -30.0, y: 30.0 }), Aim::Sheet(Point2 { x: -15.0, y: 40.0 })];
            let mut using = ToolUse::drawn(tool, corners);
            using.modes =
                vec![ModeIs { group: ModeKey::of(code!("mode")), choice: ChoiceKey::new("centre").expect("a choice") }];
            driver.use_tool(&using).expect("drawn");
            driver.put_down().expect("put down");
            Press { at: Point2 { x: -30.0, y: 30.0 }, to: Point2 { x: -36.0, y: 34.0 } }
        }
    }
}

/// What is picked, as records.
fn picked(driver: &mut Driver) -> Vec<AnyId> {
    driver
        .harness()
        .read(|read| {
            read.selection()
                .items()
                .iter()
                .filter_map(|p| match p.item {
                    ItemRef::Record(id) => Some(id),
                    ItemRef::Body(_) | ItemRef::Laid(_) => None,
                })
                .collect()
        })
        .expect("the program runs")
}

/// Where the points of the open sketch stand.
fn points(driver: &mut Driver) -> Vec<Point2> {
    let sketch = super::kit::held_sketch(driver);
    sketch.points.iter().filter_map(|p| sketch.point_at(p.id)).collect()
}

/// THE POINT UNDER A MARK IS TAKEN, over every mark: a click on the point with nothing in hand picks it alone; a
/// press on it led 6 mm away drags it there.
#[test]
fn a_point_under_a_dimension_line_or_beside_its_badge_is_clicked_and_dragged_by_itself() {
    let mut faults = Vec::new();
    for case in [Marked::CentreUnderDiameter, Marked::CentreBesideItsBadge] {
        let mut driver = start("point-on-top");
        let press = laid(&mut driver, case);
        driver.clear_selection().expect("nothing selected");
        driver.click_aim(&Aim::Sheet(press.at)).expect("the point clicked");
        driver.settle().expect("settled");
        let clicked = picked(&mut driver);
        driver.clear_selection().expect("nothing selected");
        let from = driver.aim(&Aim::Sheet(press.at)).expect("on screen");
        let to = driver.aim(&Aim::Sheet(press.to)).expect("on screen");
        driver.drag(&DragPath { from, to, button: Button::Primary, steps: Some(8) }).expect("the drag");
        driver.settle().expect("settled");
        let stand = points(&mut driver);
        let moved = stand.iter().any(|point| point.distance(press.to) < 0.05);
        driver.quit();
        if !matches!(clicked.as_slice(), [AnyId::SketchPoint(_)]) {
            faults.push(format!("{case:?}: a click on the point picked {clicked:?}"));
        }
        if !moved {
            faults.push(format!("{case:?}: no point stands where the press on the point was let go: {stand:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
