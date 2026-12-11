//! A DRAWING TOOL DROPS THE SELECTION: with a line selected, every drawing tool taken by its button, and the line,
//! the rectangle and the circle taken by their keys, leave nothing selected, neither when taken nor after a shape is
//! drawn with them. The arrow of selection keeps what is selected.
//!
//! Reported behaviour: a line selected, the circle taken from the panel and drawn, and the line stood selected the
//! whole time and after.

use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_tool::{Aim, Code, code};

use crate::start;

/// Every tool of the sketch that draws a new shape.
const DRAWING: [Code; 10] = [
    code!("point"),
    code!("line"),
    code!("rect"),
    code!("circle"),
    code!("arc"),
    code!("polygon"),
    code!("slot"),
    code!("ellipse"),
    code!("spline"),
    code!("text"),
];

/// The line of the fixture, from (-20, 0) to (20, 0), picked at its middle.
const ON_THE_LINE: Point2 = Point2 { x: 10.0, y: 0.0 };

/// The fixture's line, selected by a click on it with nothing in hand.
fn line_selected(name: &str) -> Driver {
    let mut driver = start(name);
    Fixture::LineInSketch.build(&mut driver).expect("the line in a sketch");
    driver.select(&[Aim::Sheet(ON_THE_LINE)]).expect("the line clicked");
    assert!(!selection_empty(&driver), "GUARD: the line is selected before a tool is taken");
    driver
}

fn selection_empty(driver: &Driver) -> bool {
    driver.harness().read(|read| read.selection().is_empty()).expect("the program runs")
}

#[test]
fn every_drawing_tool_drops_the_selection_by_its_button_and_its_key() {
    let mut faults = Vec::new();
    for tool in DRAWING {
        let mut driver = line_selected("drops-by-button");
        let id = driver.tool("sketch", tool.clone()).expect("the tool in the registry");
        driver.take(&id).expect("the tool taken");
        if !selection_empty(&driver) {
            faults.push(format!("{tool} taken by its button left the line selected"));
        }
        driver.quit();
    }
    for (key, name) in [(egui::Key::L, "line"), (egui::Key::R, "rectangle"), (egui::Key::C, "circle")] {
        let mut driver = line_selected("drops-by-key");
        driver.key(key).expect("the key");
        if driver.tool_in_hand().is_none() {
            faults.push(format!("the key of the {name} took no tool"));
        }
        if !selection_empty(&driver) {
            faults.push(format!("the {name} taken by its key left the line selected"));
        }
        for at in [Point2 { x: 30.0, y: 10.0 }, Point2 { x: 40.0, y: 20.0 }] {
            driver.click_aim(&Aim::Sheet(at)).expect("a click of the shape");
        }
        driver.escape().expect("Esc");
        if !selection_empty(&driver) {
            faults.push(format!("after a {name} drawn the line is selected again"));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "a drawing tool kept the selection made before it:\n{}", faults.join("\n"));
}

#[test]
fn the_arrow_of_selection_keeps_the_selection() {
    let mut driver = line_selected("arrow-keeps");
    driver.run_named("sketch", code!("select")).expect("the arrow");
    assert!(!selection_empty(&driver), "the arrow of selection dropped the line selected");
    driver.quit();
}

/// A CLICK ON THE EMPTY SHEET WITH SHIFT KEEPS THE SELECTION, a plain one lets it go: the released sketch cleared its
/// selection on an empty click only when the click did not add (`sketch_select_click`). A Shift click beside the side
/// of a rectangle let the side go, and a tool taken after found nothing selected to take.
#[test]
fn a_click_on_the_empty_sheet_with_shift_keeps_the_selection_and_a_plain_one_lets_it_go() {
    let mut driver = line_selected("shift-on-empty-keeps");
    let empty = driver.aim(&Aim::Sheet(Point2 { x: 10.0, y: -15.0 })).expect("on screen");
    driver.click_holding(empty, egui::Modifiers::SHIFT).expect("Shift and a click on the empty sheet");
    let kept = !selection_empty(&driver);
    driver.click(empty).expect("a plain click on the empty sheet");
    let dropped = selection_empty(&driver);
    driver.quit();
    assert!(kept && dropped, "Shift on the empty sheet kept the line: {kept}; a plain click let it go: {dropped}");
}

/// What is selected, by kind: curves and points of a sketch, and anything else.
#[derive(Debug, Default, PartialEq, Eq)]
struct Chosen {
    curves: usize,
    points: usize,
    other: usize,
}

/// What is selected now.
fn chosen(driver: &Driver) -> Chosen {
    driver
        .harness()
        .read(|read| {
            let mut chosen = Chosen::default();
            for picked in read.selection().items() {
                match picked.item {
                    qymcad_doc::ItemRef::Record(qymcad_doc::AnyId::Entity(_)) => chosen.curves += 1,
                    qymcad_doc::ItemRef::Record(qymcad_doc::AnyId::SketchPoint(_)) => chosen.points += 1,
                    qymcad_doc::ItemRef::Record(_) | qymcad_doc::ItemRef::Body(_) | qymcad_doc::ItemRef::Laid(_) => {
                        chosen.other += 1;
                    }
                }
            }
            chosen
        })
        .expect("the program runs")
}

/// A lone point put at (10, 20) by the point tool, the tool put down.
fn lone_point(driver: &mut Driver) {
    let tool = driver.tool("sketch", code!("point")).expect("the point tool");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 20.0 })).expect("a point put");
    driver.put_down().expect("put down");
}

/// A PLAIN CLICK PICKS THE THING ALONE, SHIFT ADDS: the line clicked is selected; clicked again it stays selected
/// alone; the lone point clicked with Shift joins it. Coverage of an equal outcome.
#[test]
fn a_plain_click_picks_the_thing_alone_and_shift_adds() {
    let mut driver = start("select-again-and-shift");
    Fixture::LineInSketch.build(&mut driver).expect("the line in a sketch");
    lone_point(&mut driver);
    let line = driver.aim(&Aim::Sheet(ON_THE_LINE)).expect("on screen");
    let point = driver.aim(&Aim::Sheet(Point2 { x: 10.0, y: 20.0 })).expect("on screen");
    driver.click(line).expect("the line clicked");
    let once = chosen(&driver);
    driver.click(line).expect("the line clicked again");
    let twice = chosen(&driver);
    driver.click_holding(point, egui::Modifiers::SHIFT).expect("the point clicked with Shift");
    let added = chosen(&driver);
    driver.quit();
    assert_eq!(once, Chosen { curves: 1, ..Chosen::default() }, "one click");
    assert_eq!(twice, Chosen { curves: 1, ..Chosen::default() }, "a second plain click on the line selected");
    assert_eq!(added, Chosen { curves: 1, points: 1, other: 0 }, "the point added with Shift");
}

/// SHIFT ON A THING SELECTED LETS IT GO: the line and a lone point selected (a click, Shift and a click), the line
/// clicked again with Shift - the point stays selected alone. Red before: the line stayed selected with the point.
#[test]
fn shift_on_a_thing_selected_lets_it_go() {
    let mut driver = start("shift-lets-go");
    Fixture::LineInSketch.build(&mut driver).expect("the line in a sketch");
    lone_point(&mut driver);
    let line = driver.aim(&Aim::Sheet(ON_THE_LINE)).expect("on screen");
    let point = driver.aim(&Aim::Sheet(Point2 { x: 10.0, y: 20.0 })).expect("on screen");
    driver.click(line).expect("the line clicked");
    driver.click_holding(point, egui::Modifiers::SHIFT).expect("the point clicked with Shift");
    let both = chosen(&driver);
    driver.click_holding(line, egui::Modifiers::SHIFT).expect("the line clicked again with Shift");
    let left = chosen(&driver);
    driver.quit();
    assert_eq!(both, Chosen { curves: 1, points: 1, other: 0 }, "GUARD: the line and the point selected");
    assert_eq!(left, Chosen { points: 1, ..Chosen::default() }, "the line clicked again with Shift");
}

/// CTRL+A SELECTS EVERY CURVE AND EVERY LONE POINT: the fixture's line and a lone point, Ctrl+A over the sheet - the
/// line and the point selected, not the ends of the line nor the points of the sheet's frame. Coverage of an equal
/// outcome.
#[test]
fn ctrl_a_selects_every_curve_and_every_lone_point() {
    let mut driver = start("select-all-in-a-sketch");
    Fixture::LineInSketch.build(&mut driver).expect("the line in a sketch");
    lone_point(&mut driver);
    let over = driver.aim(&Aim::Sheet(Point2 { x: 30.0, y: 30.0 })).expect("on screen");
    driver.move_to(over);
    driver.key_with(egui::Key::A, egui::Modifiers::COMMAND).expect("Ctrl+A");
    let all = chosen(&driver);
    driver.quit();
    assert_eq!(all, Chosen { curves: 1, points: 1, other: 0 }, "Ctrl+A in the sketch");
}

/// ESC LETS THE SELECTION GO AND KEEPS THE SKETCH OPEN, CTRL+ENTER LEAVES IT: the line selected, Esc - nothing
/// selected, the sketch still open; Ctrl+Enter - the sketch is closed (released: Esc at the bottom of the ladder lets
/// the selection go, leaving a sketch is Ctrl+Enter). Coverage of an equal outcome.
#[test]
fn esc_lets_the_selection_go_and_keeps_the_sketch_open_and_ctrl_enter_leaves_it() {
    let mut driver = line_selected("esc-then-ctrl-enter");
    driver.escape().expect("Esc");
    let after_esc = chosen(&driver);
    let open_after_esc = driver.view().expect("the view").sketch.is_some();
    driver.key_with(egui::Key::Enter, egui::Modifiers::COMMAND).expect("Ctrl+Enter");
    let open_after_exit = driver.view().expect("the view").sketch.is_some();
    driver.quit();
    assert_eq!(after_esc, Chosen::default(), "Esc with the line selected");
    assert!(open_after_esc, "Esc with the line selected left the sketch");
    assert!(!open_after_exit, "Ctrl+Enter kept the sketch open");
}

/// A RIGHT CLICK ON A THING NOT SELECTED SELECTS IT: the lone point selected, the line clicked with the right button -
/// the line selected alone, the menu over it. Coverage of an equal outcome.
#[test]
fn a_right_click_on_a_thing_not_selected_selects_it_alone() {
    let mut driver = start("right-click-selects");
    Fixture::LineInSketch.build(&mut driver).expect("the line in a sketch");
    lone_point(&mut driver);
    let line = driver.aim(&Aim::Sheet(ON_THE_LINE)).expect("on screen");
    let point = driver.aim(&Aim::Sheet(Point2 { x: 10.0, y: 20.0 })).expect("on screen");
    driver.click(point).expect("the point clicked");
    driver.click_with(line, qymcad_harness::Button::Secondary).expect("the line clicked with the right button");
    let after = chosen(&driver);
    driver.quit();
    assert_eq!(after, Chosen { curves: 1, ..Chosen::default() }, "a right click on the line");
}

/// AN AXIS OF THE SHEET IS SELECTED AS A LINE: a line from (40, 10) to (70, 30) tied to nothing, the X axis clicked at
/// (55, 0) where nothing else is near and the line added with Shift, Parallel pressed - the line lies level, parallel
/// to the axis. Red before: the click on the axis selected nothing and Parallel, given
/// the line alone, left it sloping.
#[test]
fn an_axis_of_the_sheet_clicked_with_nothing_in_hand_is_selected_as_a_line() {
    let mut driver = start("axis-selected");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let exact = qymcad_tool::SwitchIs { key: qymcad_tool::SwitchKey::of(code!("no-ties")), is: qymcad_tool::Lit::On };
    let line = driver.tool("sketch", code!("line")).expect("the line tool");
    driver.take(&line).expect("taken");
    driver.set_switch(&exact).expect("no ties");
    driver.click_aim(&Aim::Sheet(Point2 { x: 40.0, y: 10.0 })).expect("the start");
    driver.click_aim(&Aim::Sheet(Point2 { x: 70.0, y: 30.0 })).expect("the end");
    driver.put_down().expect("put down");
    driver
        .select(&[Aim::Sheet(Point2 { x: 55.0, y: 0.0 }), Aim::Sheet(Point2 { x: 55.0, y: 20.0 })])
        .expect("the axis, then the line with Shift");
    let picked = driver.harness().read(|read| read.selection().items().len()).expect("the program runs");
    driver.run_named("sketch", code!("con-parallel")).expect("Parallel");
    driver.settle().expect("settled");
    let rise =
        super::line_ends(&mut driver).iter().find(|[a, b]| a.x > 30.0 || b.x > 30.0).map(|[a, b]| (b.y - a.y).abs());
    driver.quit();
    assert_eq!(picked, 2, "the axis and the line selected");
    assert!(rise.is_some_and(|rise| rise < 1e-6), "the line made parallel to the X axis rises {rise:?}");
}

/// CTRL+ENTER UNDER A TOOL OF THE SKETCH leaves the sketch while the tool's bar stands without Apply and keeps it open
/// while Apply stands, as the released key left it under any tool but a pattern of the sketch (`exit_context` behind
/// `pattern().is_none()`, and not while a field held the keyboard): a dimension, an offset or a move in hand with
/// nothing taken - the sketch closed; a linear pattern in hand, or a dimension laid on the line so its box stands, the keyboard let go by Esc - the sketch open, the tool in hand. Red before: every command in hand kept the
/// sketch open.
#[test]
fn ctrl_enter_under_a_tool_of_the_sketch_leaves_it_unless_the_tool_applies_by_enter() {
    let leave = [code!("dim"), code!("offset"), code!("move")];
    let stay = [code!("pattern-linear")];
    let mut faults = Vec::new();
    for tool in leave.iter().chain(&stay) {
        let mut driver = start(&format!("ctrl-enter-under-{}", tool.as_str()));
        Fixture::LineInSketch.build(&mut driver).expect("the line in a sketch");
        let taken = driver.tool("sketch", tool.clone()).expect("the tool");
        driver.take(&taken).expect("the tool taken");
        let after = if stay.contains(tool) { Sketch::Open } else { Sketch::Closed };
        faults.extend(ctrl_enter_under(driver, tool, after));
    }
    let mut driver = start("ctrl-enter-under-a-dimension-box");
    Fixture::LineInSketch.build(&mut driver).expect("the line in a sketch");
    let dim = driver.tool("sketch", code!("dim")).expect("the dimension");
    driver.take(&dim).expect("the dimension taken");
    driver.click_aim(&Aim::Sheet(ON_THE_LINE)).expect("the line clicked");
    let place = Point2 { x: ON_THE_LINE.x, y: ON_THE_LINE.y + 10.0 };
    let pos = driver.aim(&Aim::Sheet(place)).expect("on screen");
    driver.move_to(pos);
    driver.click_aim(&Aim::Sheet(place)).expect("the place of the label clicked");
    // the first Esc gives the keyboard up from the field the take gave it to; the box stays
    driver.escape().expect("Esc");
    if !super::box_stands(&driver) {
        faults.push("dim laid on the line: the box not standing".to_owned());
    }
    faults.extend(ctrl_enter_under(driver, &code!("dim"), Sketch::Open));
    assert!(faults.is_empty(), "{faults:#?}");
}

/// How the sketch stands after Ctrl+Enter.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sketch {
    /// Kept open, the tool in hand.
    Open,
    /// Closed.
    Closed,
}

/// Ctrl+Enter pressed with `tool` in hand of `driver` and the keyboard free, the program let go: what differs from `after`.
fn ctrl_enter_under(mut driver: Driver, tool: &Code, after: Sketch) -> Vec<String> {
    let mut faults = Vec::new();
    let free = driver.harness().held(|held| held.keyboard.clone());
    if free != Some(qymcad_tool::Keyboard::Free) {
        faults.push(format!("{}: before Ctrl+Enter the keyboard is {free:?}", tool.as_str()));
    }
    driver.key_with(egui::Key::Enter, egui::Modifiers::COMMAND).expect("Ctrl+Enter");
    let open = driver.view().expect("the view").sketch.is_some();
    let held = driver.tool_in_hand().is_some();
    driver.quit();
    let stays = after == Sketch::Open;
    if open != stays {
        faults.push(format!("{}: the sketch open after Ctrl+Enter: {open}", tool.as_str()));
    }
    if stays && !held {
        faults.push(format!("{}: the tool was put down by Ctrl+Enter", tool.as_str()));
    }
    faults
}
