//! THE BOX OF A DIMENSION REOPENED OR LAID, as the dimension tool lays it by hand: the keyboard it takes, where it
//! stands, what Ctrl+Z in it takes away, and the box of the polygon a dimension of its circle opens.

use qymcad_harness::Fixture;
use qymcad_math::Point2;
use qymcad_tool::{Aim, code};

use super::{box_stands, painted_on_sheet};
use crate::{start, undo_steps};

/// A DIMENSION REOPENED BY A DOUBLE CLICK ON ITS LABEL TAKES THE KEYBOARD INTO ITS VALUE, as the released box of a
/// dimension took the focus at once (`sk.dim.focus = true`): the line's dimension of 40 laid, its label double-clicked
/// opens the box with the keyboard in the value. Red before: the box opened with the keyboard where it was.
#[test]
fn a_dimension_reopened_by_its_label_takes_the_keyboard_into_its_value() {
    let mut driver = start("dim-reopened-keyboard");
    Fixture::LineInSketch.build(&mut driver).expect("a line in a sketch");
    let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 0.0 })).expect("the line clicked");
    for step in 1..=10 {
        let pos = driver.aim(&Aim::Sheet(Point2 { x: 10.0, y: f64::from(step) })).expect("on screen");
        driver.move_to(pos);
    }
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 10.0 })).expect("the place clicked");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let label = painted_on_sheet(&mut driver).into_iter().find(|run| run.words == "40").expect("the label 40");
    let at = egui::pos2(label.left + 4.0, label.bottom - 4.0);
    driver.double_click(at).expect("the label double-clicked");
    driver.settle().expect("settled");
    let keyboard =
        driver.harness().held(|tool| matches!(tool.keyboard, qymcad_tool::Keyboard::InField(_))).unwrap_or_default();
    let reopened = driver.tool_in_hand().is_some();
    driver.quit();
    assert!(reopened, "the double click opened no box");
    assert!(keyboard, "the box of the dimension opened with the keyboard elsewhere");
}

/// CTRL+Z IN THE BOX OF A DIMENSION CLOSES THE BOX AND TAKES THE DIMENSION AWAY, as the released sketch took the key
/// from the field of a dimension's box (`undo_keys`: the box went with the undo): a new dimension of the line led and
/// placed, its box open with the keyboard in it - Ctrl+Z closes the box, no dimension and the line kept; the dimension
/// laid by Enter, its label double-clicked - Ctrl+Z closes the box and takes the dimension back. Red before: the key
/// undid the text of the field and the box stayed.
#[test]
fn ctrl_z_in_the_box_of_a_dimension_closes_the_box_and_takes_the_dimension_away() {
    let mut faults = Vec::new();
    let mut driver = start("ctrl-z-in-a-new-dimension");
    Fixture::LineInSketch.build(&mut driver).expect("a line in a sketch");
    let was = undo_steps(&driver);
    let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 0.0 })).expect("the line clicked");
    let place = Point2 { x: 10.0, y: 10.0 };
    let pos = driver.aim(&Aim::Sheet(place)).expect("on screen");
    driver.move_to(pos);
    driver.click_aim(&Aim::Sheet(place)).expect("the place clicked");
    let opened = box_stands(&driver);
    driver.key_with(egui::Key::Z, egui::Modifiers::COMMAND).expect("Ctrl+Z");
    driver.settle().expect("settled");
    let seen = format!(
        "box {}, dimensions {}, steps {}",
        box_stands(&driver),
        super::dims::dimension_numbers(&mut driver).len(),
        undo_steps(&driver)
    );
    driver.quit();
    if !opened || seen != format!("box false, dimensions 0, steps {was}") {
        faults.push(format!("a new dimension: the box open {opened}, after Ctrl+Z {seen}"));
    }
    let mut driver = start("ctrl-z-in-a-reopened-dimension");
    Fixture::LineInSketch.build(&mut driver).expect("a line in a sketch");
    let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 0.0 })).expect("the line clicked");
    driver.move_to(pos);
    driver.click_aim(&Aim::Sheet(place)).expect("the place clicked");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let label = painted_on_sheet(&mut driver).into_iter().find(|run| run.words == "40").expect("the label 40");
    driver.double_click(egui::pos2(label.left + 4.0, label.bottom - 4.0)).expect("the label double-clicked");
    driver.settle().expect("settled");
    let opened = box_stands(&driver);
    driver.key_with(egui::Key::Z, egui::Modifiers::COMMAND).expect("Ctrl+Z");
    driver.settle().expect("settled");
    let seen = format!("box {}, dimensions {}", box_stands(&driver), super::dims::dimension_numbers(&mut driver).len());
    driver.quit();
    if !opened || seen != "box false, dimensions 0" {
        faults.push(format!("a reopened dimension: the box open {opened}, after Ctrl+Z {seen}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE BOX OF A DIMENSION REOPENED STANDS BY ITS LABEL, as the released box of a dimension stood by its label, clear
/// only of the label itself: the line's dimension of 40 laid with its label 10 and then 30 above the line, its label
/// double-clicked - the field of the box stands on the row of the label, right of it within 200 points, and follows it
/// up. Measured before: the box stood at the left end of the line wherever the label was (its field 429 points down,
/// the label at 361 and 297); the box of a new dimension stood with its field 100 points right of the place clicked.
#[test]
fn the_box_of_a_dimension_reopened_stands_by_its_label() {
    let mut faults = Vec::new();
    for above in [10.0, 30.0] {
        let mut driver = start("dim-reopened-box-place");
        Fixture::LineInSketch.build(&mut driver).expect("a line in a sketch");
        let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
        driver.take(&tool).expect("taken");
        driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 0.0 })).expect("the line clicked");
        let place = Point2 { x: 10.0, y: above };
        let pos = driver.aim(&Aim::Sheet(place)).expect("on screen");
        driver.move_to(pos);
        driver.click_aim(&Aim::Sheet(place)).expect("the place clicked");
        driver.enter().expect("Enter");
        driver.put_down().expect("put down");
        let label = painted_on_sheet(&mut driver).into_iter().find(|run| run.words == "40").expect("the label 40");
        let at = egui::pos2(label.left + 4.0, label.bottom - 4.0);
        driver.double_click(at).expect("the label double-clicked");
        driver.settle().expect("settled");
        let caption =
            driver.harness().held(|held| held.shown_fields().first().map(|f| held.derived.field_words(f))).flatten();
        let words = caption.map(|caption| driver.harness().say(&caption)).unwrap_or_default();
        let field = driver.field_at_geometry(&words).and_then(|node| node.bounds);
        driver.quit();
        let Some(field) = field else {
            faults.push(format!("{above} above: no box after the double click"));
            continue;
        };
        // the field stands on the row of the label, right of it: the caption of the field between them
        let on_the_row = (field.center().y - at.y).abs() < 20.0;
        let beside = field.left() > at.x && field.left() - at.x < 200.0;
        if !on_the_row || !beside {
            faults.push(format!("{above} above: the box at {field:?}, the label at {at:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE DIMENSION OF THE CIRCLE OF A POLYGON, DOUBLE-CLICKED, OPENS THE BOX OF THE POLYGON, as the released double click
/// on that dimension opened the box of the polygon, its sides, its size and its turn: a hexagon about (60, 0) with a
/// corner at (80, 0), the label of the dimension of its circle double-clicked with nothing in hand - the polygon tool
/// in hand editing the polygon itself. Red before: the dimension tool opened the plain box of a dimension.
#[test]
fn the_dimension_of_the_circle_of_a_polygon_double_clicked_opens_the_box_of_the_polygon() {
    let mut driver = start("polygon-dimension-reopened");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let polygon = driver.tool("sketch", code!("polygon")).expect("the polygon tool");
    driver.take(&polygon).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 60.0, y: 0.0 })).expect("the centre");
    driver.click_aim(&Aim::Sheet(Point2 { x: 80.0, y: 0.0 })).expect("a corner");
    driver.settle().expect("settled");
    driver.put_down().expect("put down");
    let caption = driver.harness().laid_over().into_iter().find_map(|element| match (element.role, element.shape) {
        (qymcad_pick::ElementRole::Dimension(_), qymcad_pick::HitShape::Label(label)) => Some(label.centre),
        (_, _) => None,
    });
    let caption = caption.expect("the caption of the dimension of the circle");
    driver.double_click(qymcad_ui::pos_of(caption)).expect("the caption double-clicked");
    driver.settle().expect("settled");
    let in_hand = driver.tool_in_hand().map(|id| id.tool.as_str().to_owned());
    let editing = driver.harness().held(|held| held.state.editing);
    driver.quit();
    assert_eq!(in_hand.as_deref(), Some("polygon"), "the tool in hand after the double click, editing {editing:?}");
    let figure = matches!(editing, Some(qymcad_tool::Editing::SketchItem(qymcad_doc::AnyId::Figure(_))));
    assert!(figure, "the polygon tool edits {editing:?}, not the polygon");
}

/// The number of dimensions of the open sketch.
pub(super) fn dimensions(driver: &mut qymcad_harness::Driver) -> usize {
    let sketch = super::open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            read.doc()
                .sketch(sketch)
                .map_or(0, |held| held.constraints.iter().filter(|c| c.dimension().is_some()).count())
        })
        .unwrap_or(0)
}

/// Whether the tool in hand holds a pick.
fn holds_a_pick(driver: &qymcad_harness::Driver) -> bool {
    driver.harness().held(|held| held.state.slots.values().any(|slot| !slot.values().is_empty())).unwrap_or(false)
}

/// ESC IN THE DIMENSION TOOL: the line picked and its label following the pointer, one Esc lets every pick go, the
/// tool still in hand; the line picked again and its label put, Esc lays no dimension. Reported behaviour:
/// the first Esc did nothing visible, the label's place refilled at the next move.
#[test]
fn esc_in_the_dimension_tool_lets_the_picks_go_at_once_and_lays_nothing() {
    let mut driver = start("dim-esc");
    Fixture::LineInSketch.build(&mut driver).expect("a line in a sketch");
    let before = dimensions(&mut driver);
    let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 0.0 })).expect("the line clicked");
    for step in 1..=6 {
        let pos = driver.aim(&Aim::Sheet(Point2 { x: 10.0, y: f64::from(step) })).expect("on screen");
        driver.move_to(pos);
    }
    driver.escape().expect("Esc");
    let pos = driver.aim(&Aim::Sheet(Point2 { x: 12.0, y: 7.0 })).expect("on screen");
    driver.move_to(pos);
    let held_after_esc = holds_a_pick(&driver);
    let in_hand = driver.tool_in_hand().is_some();
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 0.0 })).expect("the line clicked again");
    for step in 1..=6 {
        let pos = driver.aim(&Aim::Sheet(Point2 { x: 10.0, y: f64::from(step) })).expect("on screen");
        driver.move_to(pos);
    }
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 6.0 })).expect("the label put");
    driver.escape().expect("Esc in the box");
    driver.settle().expect("settled");
    // the tool put down: what stays is what was laid, not the preview of the pending revision
    driver.put_down().expect("put down");
    let after = dimensions(&mut driver);
    driver.quit();
    assert!(!held_after_esc && in_hand, "one Esc: picks held {held_after_esc}, the tool in hand {in_hand}");
    assert_eq!(after, before, "the label put and Esc: no dimension is laid");
}

/// A DIMENSION REOPENED BY ITS LABEL IS LET GO BY ONE ESC, the keyboard in its value or not, as the released box of a
/// dimension closed at the first Esc. Reported behaviour: after a dimension was edited, the dimension tool stayed in
/// hand and Esc had to be pressed again.
#[test]
fn a_dimension_reopened_by_its_label_is_let_go_by_one_esc() {
    let mut driver = start("dim-reopened-esc");
    Fixture::LineInSketch.build(&mut driver).expect("a line in a sketch");
    let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 0.0 })).expect("the line clicked");
    for step in 1..=10 {
        let pos = driver.aim(&Aim::Sheet(Point2 { x: 10.0, y: f64::from(step) })).expect("on screen");
        driver.move_to(pos);
    }
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 10.0 })).expect("the place clicked");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let label = painted_on_sheet(&mut driver).into_iter().find(|run| run.words == "40").expect("the label 40");
    driver.double_click(egui::pos2(label.left + 4.0, label.bottom - 4.0)).expect("the label double-clicked");
    driver.settle().expect("settled");
    let opened = driver.tool_in_hand().is_some();
    driver.escape().expect("one Esc");
    driver.settle().expect("settled");
    let left = driver.tool_in_hand().map(|id| id.tool.as_str().to_owned());
    driver.quit();
    assert!(opened, "the double click opened no box");
    assert_eq!(left, None, "the tool in hand after one Esc");
}

/// A REFERENCE DIMENSION REOPENED AND ENTERED AS IT STANDS IS LET GO: the top side of a sized rectangle dimensioned as
/// a reference, its label double-clicked and Enter pressed with nothing changed leaves the hand empty, as the released
/// box of a dimension closed at Enter. Reported behaviour: after a dimension was edited, the tool stayed in hand.
#[test]
fn a_reference_dimension_reopened_and_entered_unchanged_is_let_go() {
    let mut driver = start("dim-reference-enter");
    Fixture::SizedRectangleInSketch.build(&mut driver).expect("a sized rectangle");
    let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 30.0 })).expect("the top side clicked");
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 38.0 })).expect("the label put above");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let painted = painted_on_sheet(&mut driver);
    let words: Vec<String> = painted.iter().map(|run| run.words.clone()).collect();
    let label = painted.into_iter().filter(|run| run.words.contains("40")).min_by(|a, b| a.bottom.total_cmp(&b.bottom));
    let Some(label) = label else {
        driver.quit();
        panic!("no label of 40 among {words:?}");
    };
    driver.double_click(egui::pos2(label.left + 4.0, label.bottom - 4.0)).expect("the label double-clicked");
    driver.settle().expect("settled");
    let opened = driver.tool_in_hand().is_some();
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let left = driver.tool_in_hand().map(|id| id.tool.as_str().to_owned());
    driver.quit();
    assert!(opened, "the double click on {:?} opened no box", label.words);
    assert_eq!(left, None, "the tool in hand after Enter on the reference left as it stood");
}

/// Where a dimension is laid: the line clicked at `on`, the label put at `label`.
struct LaidAt {
    on: Point2,
    label: Point2,
}

/// A dimension laid with the dimension tool as `at` says, its value typed `value` and named `name` when one is given.
fn dimensioned(driver: &mut qymcad_harness::Driver, at: &LaidAt, value: &str, name: Option<&str>) {
    let LaidAt { on, label } = *at;
    let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(on)).expect("the line clicked");
    for step in 1..=8 {
        let toward = Point2 { x: on.x, y: on.y + (label.y - on.y) * f64::from(step) / 8.0 };
        let pos = driver.aim(&Aim::Sheet(toward)).expect("on screen");
        driver.move_to(pos);
    }
    driver.click_aim(&Aim::Sheet(label)).expect("the place clicked");
    let field = driver.harness().held(|held| held.shown_fields().first().map(|field| field.key.clone())).flatten();
    let field = field.expect("the box of the value");
    driver.type_field(&field, value).expect("the value typed");
    if let Some(name) = name {
        driver.name_field(&field, name).expect("the name typed");
    }
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
}

/// A DIMENSION WHOSE FORMULA READS A DRIVER TAKES A DRIVER OF ITS OWN: the line's dimension 30 named w, a second line's
/// dimension typed w*2; the second reopened by a double click on its label, named h and Enter - the document holds h,
/// the second dimension's name. Reported behaviour: a dimension whose value was a formula of another driver could not
/// be given a driver.
#[test]
fn a_dimension_whose_formula_reads_a_driver_takes_a_driver_of_its_own() {
    let mut driver = start("dim-driver-of-a-formula");
    Fixture::LineInSketch.build(&mut driver).expect("a line in a sketch");
    let line = driver.tool("sketch", code!("line")).expect("the line tool");
    let ends = vec![Aim::Sheet(Point2 { x: 0.0, y: 20.0 }), Aim::Sheet(Point2 { x: 30.0, y: 20.0 })];
    driver.use_tool(&qymcad_harness::ToolUse::drawn(line, ends)).expect("a second line");
    dimensioned(
        &mut driver,
        &LaidAt { on: Point2 { x: 10.0, y: 0.0 }, label: Point2 { x: 10.0, y: 8.0 } },
        "30",
        Some("w"),
    );
    dimensioned(
        &mut driver,
        &LaidAt { on: Point2 { x: 15.0, y: 20.0 }, label: Point2 { x: 15.0, y: 28.0 } },
        "w*2",
        None,
    );
    let names = |driver: &qymcad_harness::Driver| {
        driver
            .harness()
            .read(|read| read.doc().names().all().map(|given| given.name.as_str().to_owned()).collect::<Vec<_>>())
            .unwrap_or_default()
    };
    let before = names(&driver);
    let label = painted_on_sheet(&mut driver).into_iter().find(|run| run.words.ends_with("= 60"));
    let Some(label) = label else {
        let drawn: Vec<String> = painted_on_sheet(&mut driver).into_iter().map(|run| run.words).collect();
        driver.quit();
        panic!("GUARD: the second dimension reads 60: {drawn:?}, names {before:?}");
    };
    driver.double_click(egui::pos2(label.left + 4.0, label.bottom - 4.0)).expect("the label double-clicked");
    driver.settle().expect("settled");
    let field = driver.harness().held(|held| held.shown_fields().first().map(|field| field.key.clone())).flatten();
    let typed_h = field.map(|field| driver.name_field(&field, "h"));
    let entered = driver.enter();
    driver.settle().expect("settled");
    let after = names(&driver);
    let told = driver.harness().told().into_iter().map(|told| told.words).collect::<Vec<_>>();
    driver.quit();
    assert!(
        after.iter().any(|name| name == "h"),
        "named {typed_h:?}, Enter {entered:?}: names {before:?} -> {after:?}, said {told:?}"
    );
}
