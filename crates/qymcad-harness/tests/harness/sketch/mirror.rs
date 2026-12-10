//! THE MIRROR OF A SKETCH: what is reflected leaves the selection and the tool waits for the next;
//! the X axis of the sketch is an axis to
//! mirror about as a line is.

use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_tool::{Aim, code};

use super::{line_ends, open_sketch};
use crate::start;

/// The picked line (10, 5) - (30, 25) reflected about the upright line through the origin: three lines, nothing
/// selected, mirror still in hand.
#[test]
fn a_mirror_made_leaves_nothing_selected_and_the_tool_in_hand() {
    let mut driver = start("mirror-made");
    Fixture::LineAndAxisPicked.build(&mut driver).expect("a line picked beside an upright");
    let tool = driver.tool("sketch", code!("mirror")).expect("mirror");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 0.0, y: 10.0 })).expect("the upright clicked");
    driver.settle().expect("settled");
    let lines = line_ends(&mut driver).len();
    let picked = driver.harness().read(|read| read.selection().items().len()).expect("the program runs");
    assert_eq!(lines, 3, "the line is not reflected");
    assert_eq!(picked, 0, "the mirror left {picked} items selected");
    assert_eq!(driver.tool_in_hand(), Some(tool), "the mirror did not stay in hand");
    driver.quit();
}

/// A point standing alone at (10, 20), clicked with the mirror in hand and nothing selected, is what is reflected; the
/// line of the fixture along y = 0 clicked next reflects it: a new point at (10, -20), one step "Mirror".
#[test]
fn a_point_standing_alone_is_reflected_by_the_mirror() {
    let mut driver = start("mirror-a-point");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch with a line along y = 0");
    let point = driver.tool("sketch", code!("point")).expect("the point tool");
    driver.take(&point).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 20.0 })).expect("the point put");
    driver.put_down().expect("put down");
    let sketch = open_sketch(&mut driver);
    let points = |driver: &mut Driver| -> Vec<Point2> {
        driver
            .harness()
            .read(|read| read.doc().sketch(sketch).map(|held| held.lone_points().map(|p| p.at).collect()))
            .expect("the program runs")
            .unwrap_or_default()
    };
    let before = points(&mut driver);
    let steps = crate::undo_steps;
    let was = steps(&driver);
    let tool = driver.tool("sketch", code!("mirror")).expect("mirror");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 20.0 })).expect("the point clicked");
    driver.click_aim(&Aim::Sheet(Point2 { x: -12.0, y: 0.0 })).expect("the line clicked");
    driver.settle().expect("settled");
    let after = points(&mut driver);
    let image = after.iter().any(|p| (p.x - 10.0).abs() < 1e-6 && (p.y + 20.0).abs() < 1e-6);
    let told: Vec<String> = driver.harness().told().into_iter().rev().take(3).map(|told| told.words).collect();
    let made = steps(&driver) - was;
    driver.quit();
    assert!(image && after.len() == before.len() + 1, "no point at (10, -20): {before:?} -> {after:?}, told {told:?}");
    assert_eq!(made, 1, "the mirror made {made} steps of undo");
}

/// THE BAR OF TOOLS IS READ FROM ITS OWN PLACE: in the sketch of the fixture (a line beside an upright) the Constraint
/// submenu of the menu of the view names its items as the commands "Horizontal", "Vertical", buttons off the bar; the
/// buttons the bar is measured by are the ones inside the place the shell laid the bar at, and those items are none of
/// them. Read across the window, a row of the panel named as a command moved when the mirror added rows and the bar was
/// told to have moved (contract `sketch:mirror` `BarStays`, `ToolsBarMoved`); the rows of the panel name their curves
/// now, so the submenu holds the case.
#[test]
fn the_buttons_of_the_bar_of_tools_are_read_from_the_bar_alone() {
    let mut driver = start("bar-read");
    Fixture::LineAndAxisPicked.build(&mut driver).expect("a line picked beside an upright");
    driver.settle().expect("settled");
    let on_the_line = driver.aim(&Aim::Sheet(Point2 { x: 20.0, y: 15.0 })).expect("on screen");
    driver.click_with(on_the_line, qymcad_harness::Button::Secondary).expect("the menu of the view");
    driver.press(qymcad_phrase::key!("sk-constraint")).expect("the Constraint submenu");
    let bar = driver.harness().tools_bar_laid().expect("the bar of tools is laid");
    let names: Vec<String> = driver.harness().commands().into_iter().map(|row| row.name).collect();
    let off_the_bar: Vec<String> = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.role == "Button" && node.bounds.is_some_and(|at| !bar.contains(at.center())))
        .filter_map(|node| node.label.clone())
        .filter(|label| names.contains(label))
        .collect();
    let buttons = driver.command_buttons();
    driver.quit();
    assert!(!off_the_bar.is_empty(), "no button named as a command stands off the bar: the case does not hold");
    assert!(!buttons.is_empty(), "no button is read on the bar of tools");
    let strays: Vec<&str> =
        buttons.iter().filter(|button| !bar.contains(button.at.center())).map(|b| b.words.as_str()).collect();
    assert!(strays.is_empty(), "buttons read off the bar of tools: {strays:?} (named off it: {off_the_bar:?})");
}

/// THE X AXIS OF THE SKETCH IS AN AXIS OF THE MIRROR: the picked line (10, 5) - (30, 25), the mirror taken and the X
/// axis clicked at (40, 0), clear of every line, lays the line (10, -5) - (30, -25) beside it.
#[test]
fn the_x_axis_of_the_sketch_is_an_axis_of_the_mirror() {
    let mut driver = start("mirror-about-x");
    Fixture::LineAndAxisPicked.build(&mut driver).expect("a line picked beside an upright");
    let tool = driver.tool("sketch", code!("mirror")).expect("mirror");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 40.0, y: 0.0 })).expect("the X axis clicked");
    driver.settle().expect("settled");
    let lines = line_ends(&mut driver);
    driver.quit();
    let low = Point2 { x: 10.0, y: -5.0 };
    let high = Point2 { x: 30.0, y: -25.0 };
    let image = lines.iter().any(|[a, b]| {
        (a.distance(low) < 1e-6 && b.distance(high) < 1e-6) || (b.distance(low) < 1e-6 && a.distance(high) < 1e-6)
    });
    assert!(image, "no line (10, -5) - (30, -25) about the X axis: {lines:?}");
}

/// THE FIRST ESC LETS EVERY PICK GO, THE NEXT PUTS THE TOOL DOWN, in every workbench: the four sides of the rectangle
/// picked with the mirror in hand, one Esc leaves nothing picked and the mirror in hand, the next leaves nothing in
/// hand. Reported behaviour: a tool with twenty picks took twenty-one presses of Esc, the picks let go one by one.
#[test]
fn the_first_esc_lets_every_pick_go_the_next_puts_the_tool_down() {
    let mut driver = start("esc-every-pick");
    Fixture::RectangleInSketch.build(&mut driver).expect("the rectangle");
    let mirror = driver.tool("sketch", code!("mirror")).expect("the mirror");
    driver.take(&mirror).expect("taken");
    let sides = [
        Point2 { x: 20.0, y: 0.0 },
        Point2 { x: 40.0, y: 15.0 },
        Point2 { x: 20.0, y: 30.0 },
        Point2 { x: 0.0, y: 15.0 },
    ];
    for (k, side) in sides.iter().enumerate() {
        let at = driver.aim(&Aim::Sheet(*side)).expect("on screen");
        if k == 0 {
            driver.click(at).expect("a side");
        } else {
            driver.click_holding(at, egui::Modifiers::SHIFT).expect("a side with Shift");
        }
    }
    let picks = |driver: &Driver| driver.values_held();
    let before = picks(&driver);
    driver.escape().expect("the first Esc");
    let after_first = picks(&driver);
    driver.escape().expect("the second Esc");
    let in_hand = driver.tool_in_hand().is_some();
    driver.quit();
    assert!(before.is_some_and(|n| n >= 4), "GUARD: the sides picked: {before:?}");
    assert_eq!(after_first, Some(0), "picks held after the first Esc, the mirror in hand");
    assert!(!in_hand, "a tool in hand after the second Esc");
}

/// A BOX OVER THE CURVES GIVES THE MIRROR WHAT IT REFLECTS, NOT ITS AXIS: a rectangle drawn from (10, 10) to (40, 30)
/// beside the line of [`Fixture::LineInSketch`], the mirror taken, a box dragged from right above the rectangle to left
/// below it, touching its four sides - no mirror is laid; then the Y axis of the sheet clicked lays one mirror, the four
/// sides reflected. Reported behaviour: a box over the curves with the mirror in hand laid a mirror of every two of
/// them at once, the second taken for the axis.
#[test]
fn a_box_over_the_curves_gives_the_mirror_what_it_reflects_and_the_axis_lays_one_mirror() {
    let mut driver = start("mirror-boxed");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let rectangle = driver.tool("sketch", code!("rect")).expect("the rectangle");
    driver
        .use_tool(&qymcad_harness::ToolUse::drawn(
            rectangle,
            vec![Aim::Sheet(Point2 { x: 10.0, y: 10.0 }), Aim::Sheet(Point2 { x: 40.0, y: 30.0 })],
        ))
        .expect("a rectangle");
    driver.escape().expect("nothing in hand");
    let drawn = line_ends(&mut driver).len();
    let tool = driver.tool("sketch", code!("mirror")).expect("mirror");
    driver.take(&tool).expect("taken");
    // drawn from the right, the box takes what it touches: the four sides
    let from = driver.sheet_on_screen(Point2 { x: 45.0, y: 35.0 }).expect("a sketch").expect("in view");
    let to = driver.sheet_on_screen(Point2 { x: 5.0, y: 5.0 }).expect("a sketch").expect("in view");
    driver
        .drag(&qymcad_harness::DragPath { from, to, button: qymcad_harness::Button::Primary, steps: None })
        .expect("the box");
    driver.settle().expect("settled");
    let boxed = line_ends(&mut driver).len();
    driver.click_aim(&Aim::Sheet(Point2 { x: 0.0, y: 50.0 })).expect("the Y axis clicked");
    driver.settle().expect("settled");
    let mirrored = line_ends(&mut driver).len();
    driver.quit();
    assert_eq!(boxed, drawn, "the box laid a mirror before the axis was clicked");
    assert_eq!(mirrored, drawn + 4, "the axis clicked did not reflect the four sides boxed");
}
