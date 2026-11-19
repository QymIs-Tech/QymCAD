//! SHIFT WITH THE LEFT BUTTON DRAWS THE BOX AND THE SHEET STAYS PUT, through the window with the program's own layout:
//! a left drag with Shift on empty sheet takes into the selection what the box holds and the view of the sheet does not
//! move; Shift with the middle or the right button still moves the sheet.

use qymcad_curve2::Segment2;
use qymcad_doc::{AnyId, ItemRef};
use qymcad_harness::{Button, DragPath, Fixture};
use qymcad_math::{Point2, Point3};

use crate::start;

/// The lines of the open sketch the selection holds.
fn lines_picked(driver: &qymcad_harness::Driver) -> usize {
    driver
        .harness()
        .read(|read| {
            read.selection()
                .items()
                .iter()
                .filter(|picked| matches!(picked.item, ItemRef::Record(AnyId::Entity(_))))
                .count()
        })
        .expect("the program runs")
}

/// A drag from below left of the two lines of [`Fixture::TwoLinesInSketch`] to above right of both.
fn box_over_two_lines(driver: &mut qymcad_harness::Driver, button: Button) -> DragPath {
    let from = driver.sheet_on_screen(Point2 { x: -5.0, y: -5.0 }).expect("a sketch").expect("in view");
    let to = driver.sheet_on_screen(Point2 { x: 35.0, y: 25.0 }).expect("a sketch").expect("in view");
    DragPath { from, to, button, steps: None }
}

/// Reported behaviour: Shift with a left drag drew the selection box and moved the sheet under the pointer at once.
#[test]
fn shift_with_the_left_button_draws_a_box_and_only_the_other_buttons_move_the_sheet() {
    let mut faults = Vec::new();
    for button in [Button::Primary, Button::Middle, Button::Secondary] {
        let mut driver = start(&format!("a-shift-box-leaves-the-sheet-still-{button:?}"));
        Fixture::TwoLinesInSketch.build(&mut driver).expect("two lines in a sketch");
        driver.escape().expect("nothing in hand");
        let origin = driver.on_screen(Point3 { x: 0.0, y: 0.0, z: 0.0 });
        let path = box_over_two_lines(&mut driver, button);
        driver.drag_holding(&path, egui::Modifiers::SHIFT).expect("the drag");
        let moved = driver.on_screen(Point3 { x: 0.0, y: 0.0, z: 0.0 }) != origin;
        match button {
            Button::Primary if moved => faults.push("Shift and the left button moved the sheet".to_owned()),
            Button::Primary if lines_picked(&driver) != 2 => {
                faults.push(format!("the box held two lines and picked {}", lines_picked(&driver)));
            }
            Button::Middle | Button::Secondary if !moved => {
                faults.push(format!("Shift and the {button:?} button did not move the sheet"));
            }
            Button::Primary | Button::Middle | Button::Secondary => {}
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A BOX DRAWN FROM THE LEFT TAKES WHAT IT HOLDS WHOLE, FROM THE RIGHT WHAT IT TOUCHES: over the two lines of
/// [`Fixture::TwoLinesInSketch`] (along X to (30, 0), and at 45 deg to (21.21, 21.21)) a box from (-5, -5) to (35, 5)
/// holds the first line whole and crosses the second - drawn left to right it picks one line, right to left both.
/// Coverage of an equal
/// outcome.
#[test]
fn a_box_from_the_left_takes_what_it_holds_whole_and_from_the_right_what_it_touches() {
    let mut picked = Vec::new();
    let left = Point2 { x: -5.0, y: -5.0 };
    let right = Point2 { x: 35.0, y: 5.0 };
    for drawn in [Segment2 { from: left, to: right }, Segment2 { from: right, to: left }] {
        let mut driver = start(&format!("a-box-from-{}", if drawn.from.x < drawn.to.x { "left" } else { "right" }));
        Fixture::TwoLinesInSketch.build(&mut driver).expect("two lines in a sketch");
        driver.escape().expect("nothing in hand");
        let from = driver.sheet_on_screen(drawn.from).expect("a sketch").expect("in view");
        let to = driver.sheet_on_screen(drawn.to).expect("a sketch").expect("in view");
        let path = DragPath { from, to, button: Button::Primary, steps: None };
        driver.drag_holding(&path, egui::Modifiers::SHIFT).expect("the drag");
        picked.push(lines_picked(&driver));
        driver.quit();
    }
    assert_eq!(picked, vec![1, 2], "lines picked by a box from the left, then from the right");
}
