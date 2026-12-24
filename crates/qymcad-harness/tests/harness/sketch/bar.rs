//! THE BAR OF A TOOL OF THE SKETCH as it stands on screen: the buttons of the sketch's bar in their order, and the
//! buttons the bar of each tool ends with and the count of the selection it tells, taken with nothing selected, and
//! once a box of values stands.

use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{Aim, code};

use crate::start;

/// The buttons a bar ends with, as read on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EndsSeen {
    /// Apply and Cancel.
    ApplyCancel,
    /// Close alone.
    Close,
    /// No button.
    Nothing,
}

/// The ends the released bar of the tool a button of the sketch's bar takes showed with nothing selected and no box:
/// the arrow and a constraint waiting for its picks are the selection, the patterns end with Apply and Cancel, the
/// projection is this program's own (a click takes an edge and Enter lays it: Apply stands), every other tool Close.
fn released_ends(command: &str) -> EndsSeen {
    match command {
        "select" | "construction" => EndsSeen::Nothing,
        constraint if constraint.starts_with("con-") => EndsSeen::Nothing,
        "pattern-linear" | "pattern-circular" | "pattern-path" | "project" => EndsSeen::ApplyCancel,
        _ => EndsSeen::Close,
    }
}

/// The ends of the bar of the tool in hand: Close where its words stand, Apply and Cancel where the words of Apply stand
/// once more than the box at the geometry shows them.
fn ends_seen(driver: &Driver, boxes: usize) -> EndsSeen {
    let close = driver.widgets(&driver.say(key!("cmd-close-esc"))).len();
    let apply = driver.widgets(&driver.say(key!("cmd-apply-enter"))).len();
    match (close, apply.saturating_sub(boxes)) {
        (0, 0) => EndsSeen::Nothing,
        (0, _) => EndsSeen::ApplyCancel,
        _ => EndsSeen::Close,
    }
}

/// The buttons of the released sketch's bar, in its order.
const RELEASED_ORDER: [&str; 44] = [
    "select",
    "point",
    "line",
    "rect",
    "circle",
    "arc",
    "polygon",
    "slot",
    "ellipse",
    "spline",
    "text",
    "construction",
    "delete",
    "mirror",
    "pattern-linear",
    "pattern-circular",
    "pattern-path",
    "project",
    "corner",
    "corner-chamfer",
    "offset",
    "move",
    "copy",
    "rotate",
    "scale",
    "trim",
    "extend",
    "break",
    "dim",
    "dim-angle",
    "dim-radius",
    "measure",
    "con-coincident",
    "con-horizontal",
    "con-vertical",
    "con-parallel",
    "con-perpendicular",
    "con-equal",
    "con-collinear",
    "con-concentric",
    "con-tangent",
    "con-symmetric",
    "con-midpoint",
    "con-fix",
];

/// Puts the tool in hand down, if one is.
fn let_go(driver: &mut Driver) {
    if driver.tool_in_hand().is_some() {
        driver.put_down().expect("put down");
    }
    driver.settle().expect("settled");
}

#[test]
fn every_button_of_the_sketch_takes_a_tool_whose_bar_ends_as_the_released_bar_did() {
    let mut driver = start("bar-ends");
    Fixture::LineInSketch.build(&mut driver).expect("a line in an open sketch");
    let_go(&mut driver);
    let rows = crate::bar_rows(&driver, "sketch");
    let order: Vec<&str> = rows.iter().map(|row| row.command.command.as_str()).collect();
    // every bar of the sketch tells how many things are selected, beside its ends
    let tally = driver.harness().say(&Phrase::new(key!("opt-selected-n")).with("n", Arg::Count(0)));
    let mut wrong = Vec::new();
    let mut untold = Vec::new();
    for row in &rows {
        driver.run_command(&row.command).expect("the button pressed");
        driver.settle().expect("settled");
        let seen = ends_seen(&driver, 0);
        let wanted = released_ends(row.command.command.as_str());
        if seen != wanted {
            wrong.push(format!("{}: {seen:?}, released {wanted:?}", row.command.command.as_str()));
        }
        if driver.widgets(&tally).is_empty() {
            untold.push(row.command.command.as_str().to_owned());
        }
        let_go(&mut driver);
    }
    driver.quit();
    assert_eq!(order, RELEASED_ORDER, "the buttons of the sketch's bar stand in another order than the released ones");
    assert!(wrong.is_empty(), "bars ending otherwise than the released ones: {wrong:#?}");
    assert!(untold.is_empty(), "bars not telling \"{tally}\" with nothing selected: {untold:?}");
}

#[test]
fn the_bar_of_the_dimension_tool_closes_until_its_box_stands_and_then_applies() {
    let mut driver = start("bar-ends-dim");
    Fixture::LineInSketch.build(&mut driver).expect("a line in an open sketch");
    let_go(&mut driver);
    let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
    driver.take(&tool).expect("taken");
    driver.settle().expect("settled");
    let taken = ends_seen(&driver, 0);
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 0.0 })).expect("the line clicked");
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: -8.0 })).expect("the label put below");
    driver.settle().expect("settled");
    let boxed = driver.harness().held(|held| held.shown_fields().len()).unwrap_or(0);
    let placed = ends_seen(&driver, 1);
    driver.quit();
    assert_eq!(taken, EndsSeen::Close, "the dimension tool taken ends its bar with {taken:?}");
    assert!(boxed > 0, "no box of the value stands after the label was put");
    assert_eq!(placed, EndsSeen::ApplyCancel, "the bar with the box of the value standing ends with {placed:?}");
}

/// THE COUNT OF THE BAR TELLS WHAT THE TOOL HOLDS: a square drawn, the rounding taken and two of its sides clicked -
/// the bar says "selected: 2"; the tool takes the picks into itself, and the selection of the document stays empty.
/// Reported behaviour: the bar of every tool said "selected: 0" whatever was picked.
#[test]
fn the_count_of_the_bar_tells_what_the_tool_holds() {
    let mut driver = start("bar-count-of-the-tool");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let square = [
        Point2 { x: 0.0, y: 10.0 },
        Point2 { x: 40.0, y: 10.0 },
        Point2 { x: 40.0, y: 40.0 },
        Point2 { x: 0.0, y: 40.0 },
        Point2 { x: 0.0, y: 10.0 },
    ];
    super::chain(&mut driver, &square);
    let corner = driver.tool("sketch", code!("corner")).expect("the rounding");
    driver.take(&corner).expect("taken");
    let first = driver.aim(&Aim::Sheet(Point2 { x: 0.0, y: 25.0 })).expect("on screen");
    driver.click(first).expect("a side");
    let second = driver.aim(&Aim::Sheet(Point2 { x: 20.0, y: 10.0 })).expect("on screen");
    driver.click_holding(second, egui::Modifiers::SHIFT).expect("a side with Shift");
    driver.settle().expect("settled");
    let two = driver.harness().say(&Phrase::new(key!("opt-selected-n")).with("n", Arg::Count(2)));
    let told = !driver.widgets(&two).is_empty();
    driver.quit();
    assert!(told, "the bar does not say {two:?}");
}

/// Two edges of the body picked by the projection, then its source switched to the outline of the face: the slot of the
/// edges is gone from the bar and so are its picks from the count, which says what the outline holds, nothing yet.
/// Reported behaviour: the count of the bar added the picks of a slot the bar no longer showed.
#[test]
fn the_count_of_the_bar_leaves_out_what_a_hidden_slot_holds() {
    use qymcad_tool::{ChoiceKey, ModeIs, ModeKey};
    let mut driver = start("bar-count-hidden-slot");
    Fixture::SketchOnBlockTop.build(&mut driver).expect("a sketch on the top of the block");
    let tool = driver.tool("sketch", code!("project")).expect("the projection");
    driver.take(&tool).expect("taken");
    for edge in [
        Aim::Edge(qymcad_math::Point3 { x: 20.0, y: 0.0, z: 10.0 }),
        Aim::Edge(qymcad_math::Point3 { x: 40.0, y: 15.0, z: 10.0 }),
    ] {
        driver.click_aim(&edge).expect("an edge clicked");
    }
    driver.settle().expect("settled");
    let count = |driver: &mut Driver, n: i64| {
        let words = driver.harness().say(&Phrase::new(key!("opt-selected-n")).with("n", Arg::Count(n)));
        !driver.widgets(&words).is_empty()
    };
    let two = count(&mut driver, 2);
    driver
        .set_mode(&ModeIs { group: ModeKey::of(code!("source")), choice: ChoiceKey::of(code!("face-outline")) })
        .expect("the outline of the face chosen");
    driver.settle().expect("settled");
    let none = count(&mut driver, 0);
    let still_two = count(&mut driver, 2);
    driver.quit();
    assert!(
        two && none && !still_two,
        "with the edges the bar said 2: {two}; with the outline 0: {none}, 2: {still_two}"
    );
}
