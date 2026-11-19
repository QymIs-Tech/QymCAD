//! TRIM BY A DRAG: with trim in hand a drag of the left button across the curves cuts every piece its trail goes
//! through, each piece once.

use qymcad_doc::EntityKind;
use qymcad_harness::{Button, DragPath, Driver, Fixture};
use qymcad_math::Point2;
use qymcad_tool::code;

use super::{chain, line_ends, open_sketch};
use crate::start;

/// The grid of the drags: the line of the fixture along y = 0, three uprights at x = 10, 20, 30 from y 10 to 50, two
/// levels at y = 20 and 40 across them; trim taken.
fn grid_with_trim_in_hand(name: &str) -> Driver {
    let mut driver = start(name);
    Fixture::LineInSketch.build(&mut driver).expect("a sketch with a line along y = 0");
    for x in [10.0, 20.0, 30.0] {
        chain(&mut driver, &[Point2 { x, y: 10.0 }, Point2 { x, y: 50.0 }]);
    }
    for y in [20.0, 40.0] {
        chain(&mut driver, &[Point2 { x: 0.0, y }, Point2 { x: 40.0, y }]);
    }
    let tool = driver.tool("sketch", code!("trim")).expect("trim");
    driver.take(&tool).expect("taken");
    driver
}

/// A drag across a grid of three uprights at x = 10, 20, 30 (from y 10 to 50) held by two levels at y = 20 and 40,
/// along y = 30 from x = 5 to 35, cuts the middle span of each upright: six pieces of uprights, the two levels and the
/// line of the fixture below the grid stay, none crosses y = 30.
#[test]
fn a_drag_across_the_curves_cuts_each_piece_its_trail_goes_through() {
    let mut driver = grid_with_trim_in_hand("trim-by-a-drag");
    let tool = driver.tool("sketch", code!("trim")).expect("trim");
    let from = driver.sheet_on_screen(Point2 { x: 5.0, y: 30.0 }).expect("a sketch").expect("in view");
    let to = driver.sheet_on_screen(Point2 { x: 35.0, y: 30.0 }).expect("a sketch").expect("in view");
    driver.drag(&DragPath { from, to, button: Button::Primary, steps: Some(20) }).expect("the drag");
    driver.settle().expect("settled");
    let lines = line_ends(&mut driver);
    let across = lines.iter().filter(|[a, b]| (a.y - 30.0) * (b.y - 30.0) < 0.0).count();
    assert_eq!(
        lines.len(),
        9,
        "the drag left {} lines, not six pieces of uprights, two levels and the line: {lines:?}",
        lines.len()
    );
    assert_eq!(across, 0, "{across} lines still cross the trail: {lines:?}");
    assert_eq!(driver.tool_in_hand(), Some(tool), "trim did not stay in hand");
    driver.quit();
}

/// The same drag, watched frame by frame with the button still held: the first upright (x = 10) is cut once the trail
/// has gone past it and before the trail reaches the second (x = 20), the shown sketch holding seven lines then; let
/// go, the whole drag is one undo step.
#[test]
fn a_drag_cuts_each_curve_as_its_trail_reaches_it_and_takes_one_step_at_the_release() {
    let mut driver = grid_with_trim_in_hand("trim-while-dragged");
    let sketch = open_sketch(&mut driver);
    let lines = |driver: &Driver| {
        driver
            .harness()
            .read(|read| {
                read.doc().sketch(sketch).map_or(0, |held| {
                    held.entities.iter().filter(|entity| matches!(entity.kind, EntityKind::Line(_))).count()
                })
            })
            .expect("the program runs")
    };
    let steps = crate::undo_steps;
    let before = steps(&driver);
    assert_eq!(lines(&driver), 6, "the grid is not six lines");
    let from = driver.sheet_on_screen(Point2 { x: 5.0, y: 30.0 }).expect("a sketch").expect("in view");
    let to = driver.sheet_on_screen(Point2 { x: 35.0, y: 30.0 }).expect("a sketch").expect("in view");
    // 20 frames of 1.5 mm: frame k stands at x = 5 + 1.5 k, past the first upright at k = 4, short of the second at
    // k = 9 (x = 18.5)
    let mut seen: Vec<usize> = Vec::new();
    let mut stepped = Vec::new();
    driver
        .drag_seen(&DragPath { from, to, button: Button::Primary, steps: Some(20) }, egui::Modifiers::NONE, |driver| {
            seen.push(lines(driver));
            stepped.push(steps(driver));
        })
        .expect("the drag");
    driver.settle().expect("settled");
    let mut faults = Vec::new();
    if seen.get(8) != Some(&7) {
        faults.push(format!(
            "held at x = 18.5 the sketch shows {:?} lines, not 7 (lines by frame {seen:?})",
            seen.get(8)
        ));
    }
    if stepped.iter().any(|count| *count != before) {
        faults.push(format!("undo took steps while the button was held: {stepped:?} from {before}"));
    }
    if steps(&driver) != before + 1 {
        faults.push(format!("the drag made {} steps of undo, not one", steps(&driver) - before));
    }
    if lines(&driver) != 9 {
        faults.push(format!("let go, the sketch holds {} lines, not 9", lines(&driver)));
    }
    driver.quit();
    assert!(faults.is_empty(), "trim dragged across a grid: {faults:#?}");
}
