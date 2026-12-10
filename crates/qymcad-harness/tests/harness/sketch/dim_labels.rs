//! THE LABELS OF DIMENSIONS, as the sketch letters them: the formula shown once the settings ask for it, the words of
//! a vertical dimension along its line or level, and the size of their letters.

use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_tool::{Aim, code};

use super::words_drawn;
use crate::settings_pages::{Side, press_at};
use crate::start;

/// THE FORMULA OF A DIMENSION SHOWS ON ITS LABEL ONCE THE SETTINGS ASK FOR IT: the line's dimension typed as the
/// formula 2*15 is labelled fx = 30 - set by a formula, apart from a value typed; "Show the formula" ticked on the
/// Sketch's page, the label reads 2*15 = 30 (`dim_caption`: the name, the formula, the value). Reported behaviour: a
/// dimension a driver set looked no different from one typed.
#[test]
fn the_formula_of_a_dimension_shows_on_its_label_once_the_settings_ask_for_it() {
    let mut driver = start("dim-formula-label");
    Fixture::LineInSketch.build(&mut driver).expect("a line in a sketch");
    let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 0.0 })).expect("the line clicked");
    for step in 1..=10 {
        let pos = driver.aim(&Aim::Sheet(Point2 { x: 10.0, y: f64::from(step) })).expect("on screen");
        driver.move_to(pos);
    }
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 10.0 })).expect("the place clicked");
    let field = driver.harness().held(|held| held.shown_fields().first().map(|field| field.key.clone())).flatten();
    driver.type_field(&field.expect("the box of the value"), "2*15").expect("the formula typed");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let plain = words_drawn(&driver);
    let row = driver.say(qymcad_phrase::key!("settings-dim-formula"));
    driver.settings_page(qymcad_phrase::key!("wb-sketch")).expect("the page of the sketch");
    press_at(&mut driver, &row, Side::Settings).expect("the row of the formula is ticked");
    driver.close_settings_if_open().expect("the settings closed");
    let asked = words_drawn(&driver);
    driver.quit();
    assert!(plain.iter().any(|words| words == "fx = 30"), "the label of 2*15 reads fx = 30 at first: {plain:?}");
    assert!(asked.iter().any(|words| words == "2*15 = 30"), "the formula asked for, the label reads: {asked:?}");
}

/// The turn of the words `words` the last frame painted over the sheet, radians; `None` when no run of words reads so
/// there (a panel beside the view may show the same number).
fn turn_of(driver: &mut Driver, words: &str) -> Option<f32> {
    super::painted_on_sheet(driver).into_iter().find(|run| run.words == words).map(|run| run.angle)
}

/// A VERTICAL DIMENSION IS WRITTEN ALONG ITS LINE AND LEVEL ONCE THE SETTINGS ASK FOR IT: the height of the sized
/// rectangle, 30, is written turned along its upright line; "Level" chosen for the text of dimensions on the Sketch's
/// page, it is written level, as the released settings turned it (`dim_text`). Red before: the turn was along the line
/// whatever the settings held.
#[test]
fn a_vertical_dimension_is_written_along_its_line_and_level_once_asked() {
    let mut driver = start("dim-text-level");
    Fixture::SizedRectangleInSketch.build(&mut driver).expect("a sized rectangle in a sketch");
    let along = turn_of(&mut driver, "30");
    let level = driver.say(qymcad_phrase::key!("settings-dim-text-level"));
    driver.settings_page(qymcad_phrase::key!("wb-sketch")).expect("the page of the sketch");
    let window = driver.settings_window().expect("the settings window");
    let button =
        driver.widgets(&level).into_iter().find_map(|node| node.bounds.filter(|at| window.contains(at.center())));
    driver.click(button.expect("the variant Level on the page").center()).expect("Level chosen");
    driver.settle().expect("the program comes to rest");
    driver.close_settings_if_open().expect("the settings closed");
    let asked = turn_of(&mut driver, "30");
    driver.quit();
    assert!(along.is_some_and(|turn| turn.abs() > 1.0), "the height is not written along its upright line: {along:?}");
    assert_eq!(asked, Some(0.0), "Level asked for, the height is turned {asked:?}");
}

/// THE SIZE OF THE LABELS OF DIMENSIONS IS THE SETTINGS': the width of the sized rectangle, 40, is lettered at 13
/// points by factory; the plus beside the size on the Sketch's page pressed six times, it is lettered at 19, as the
/// released label grew with it (`dim_font`). Red before: the labels stood at 13 whatever the settings held.
#[test]
fn the_labels_of_dimensions_are_lettered_at_the_size_the_settings_give() {
    let mut driver = start("dim-font-size");
    Fixture::SizedRectangleInSketch.build(&mut driver).expect("a sized rectangle in a sketch");
    let size_of = |driver: &mut Driver| {
        super::painted_on_sheet(driver).into_iter().find(|run| run.words == "40").map(|run| run.size)
    };
    let first = size_of(&mut driver);
    driver.settings_page(qymcad_phrase::key!("wb-sketch")).expect("the page of the sketch");
    for _ in 0..6 {
        let plus = driver.widgets(egui_phosphor::regular::PLUS).into_iter().rev().find_map(|node| node.bounds);
        driver.click(plus.expect("the plus of the size").center()).expect("the plus pressed");
        driver.settle().expect("the program comes to rest");
    }
    driver.close_settings_if_open().expect("the settings closed");
    let grown = size_of(&mut driver);
    driver.quit();
    assert_eq!((first, grown), (Some(13.0), Some(19.0)), "the label at first and after six presses of the plus");
}

/// THE SIZES TYPED FOR A RECTANGLE STAND OUTSIDE IT: the rectangle drawn from the origin to (40, 30), 55 and 35 typed
/// for its width and height and Enter - the labels 55 and 35 stand off the rectangle, not on its inside. The released
/// program stood a dimension to the right of the way from its first point to its second, and the corners of a
/// rectangle go round anticlockwise (`dimension_rect`). Reported behaviour: the sizes typed landed inside the shape.
#[test]
fn the_sizes_typed_for_a_rectangle_stand_outside_it() {
    let mut driver = start("rect-sizes-outside");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let tool = driver.tool("sketch", code!("rect")).expect("the rectangle tool");
    driver.take(&tool).expect("taken");
    for at in [Point2 { x: 0.0, y: 0.0 }, Point2 { x: 40.0, y: 30.0 }] {
        driver.click_aim(&Aim::Sheet(at)).expect("a corner");
    }
    driver.type_field(&qymcad_tool::FieldKey::of(code!("width")), "55").expect("the width typed");
    driver.type_field(&qymcad_tool::FieldKey::of(code!("height")), "35").expect("the height typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.put_down().expect("put down");
    let low = driver.aim(&Aim::Sheet(Point2 { x: 0.0, y: 0.0 })).expect("a corner on screen");
    let high = driver.aim(&Aim::Sheet(Point2 { x: 55.0, y: 35.0 })).expect("a corner on screen");
    let inside = egui::Rect::from_two_pos(low, high).shrink(2.0);
    let labels: Vec<super::Painted> =
        super::painted_on_sheet(&mut driver).into_iter().filter(|run| run.words == "55" || run.words == "35").collect();
    driver.quit();
    assert_eq!(
        labels.len(),
        2,
        "both sizes are labelled: {:?}",
        labels.iter().map(|run| &run.words).collect::<Vec<_>>()
    );
    for run in &labels {
        let at = egui::pos2(run.left, run.bottom);
        assert!(!inside.contains(at), "the label {} stands at {at:?}, inside the rectangle {inside:?}", run.words);
    }
}

/// THE SIZES OF A RECTANGLE BY THREE POINTS ARE ASKED AND STAND OUTSIDE IT, whichever way its corners go round: drawn
/// from (0, 0) to (20, -20) and then (30, -10) (its corners going round clockwise, turned 45 deg), its box offers its
/// width and height; 30 and 15 typed and Enter, the labels stand outside the rectangle. Reported behaviour: a
/// rectangle by three points opened no box, and its sizes stood inside it.
#[test]
fn the_sizes_of_a_rectangle_by_three_points_are_asked_and_stand_outside_it() {
    let mut driver = start("rect-three-sizes-outside");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let tool = driver.tool("sketch", code!("rect")).expect("the rectangle tool");
    driver.take(&tool).expect("taken");
    let three = qymcad_tool::ModeIs {
        group: qymcad_tool::ModeKey::of(code!("mode")),
        choice: qymcad_tool::ChoiceKey::new("three-points").expect("a way"),
    };
    driver.set_mode(&three).expect("by three points");
    for at in [Point2 { x: 0.0, y: 30.0 }, Point2 { x: 20.0, y: 10.0 }, Point2 { x: 30.0, y: 20.0 }] {
        driver.click_aim(&Aim::Sheet(at)).expect("a point");
    }
    driver.settle().expect("settled");
    let width = qymcad_tool::FieldKey::of(code!("width"));
    let offered = driver.harness().held(|held| held.shown_fields().iter().any(|f| f.key == width)).unwrap_or(false);
    if !offered {
        driver.quit();
        panic!("a rectangle by three points opens no box of its sizes");
    }
    driver.type_field(&width, "30").expect("the width typed");
    driver.type_field(&qymcad_tool::FieldKey::of(code!("height")), "15").expect("the height typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.put_down().expect("put down");
    let sketch = super::open_sketch(&mut driver);
    let corners: Vec<Point2> = driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch)?;
            held.figures.iter().find_map(|f| match &f.shape {
                qymcad_doc::FigureShape::Rectangle(frame) => {
                    [frame.corners.first, frame.corners.second, frame.corners.third, frame.corners.fourth]
                        .iter()
                        .map(|c| held.point_at(*c))
                        .collect::<Option<Vec<Point2>>>()
                }
                qymcad_doc::FigureShape::Polygon(_) | qymcad_doc::FigureShape::Slot => None,
            })
        })
        .flatten()
        .expect("the rectangle");
    let screen: Vec<egui::Pos2> =
        corners.iter().map(|c| driver.aim(&Aim::Sheet(*c)).expect("a corner on screen")).collect();
    let labels: Vec<egui::Pos2> = driver
        .harness()
        .laid_over()
        .into_iter()
        .filter_map(|element| match (element.role, element.shape) {
            (qymcad_pick::ElementRole::Dimension(_), qymcad_pick::HitShape::Label(label)) => {
                Some(qymcad_ui::pos_of(label.centre))
            }
            (_, _) => None,
        })
        .collect();
    driver.quit();
    // inside a convex outline: on the same side of every side
    let inside = |p: egui::Pos2| {
        let sides: Vec<f32> = (0..4)
            .map(|i| {
                let (a, b) = (screen[i], screen[(i + 1) % 4]);
                (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
            })
            .collect();
        sides.iter().all(|s| *s > 0.0) || sides.iter().all(|s| *s < 0.0)
    };
    assert_eq!(labels.len(), 2, "both sizes are labelled");
    assert!(labels.iter().all(|label| !inside(*label)), "a label inside the rectangle: {labels:?} in {screen:?}");
}
