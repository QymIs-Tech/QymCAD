//! A TOOL OF THE SKETCH PUT DOWN BY ESC AND BY THE BUTTON ITS BAR ENDS WITH: what the status line says, tool by tool,
//! and a Cancel pressed while a box stands at the geometry closing the box and keeping the tool - against the released
//! window run through its own hand (the stand `the_words_of_the_released_window` of the released tree, 4.11).
//!
//! The released Close of the cutting tools, the corners and move / copy / rotate did nothing (the tool stayed in hand):
//! here Close puts them down and says what Esc says.

use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_phrase::{Key, key};
use qymcad_tool::{Aim, Code, code};

use crate::start;

/// How the tool is put down.
#[derive(Clone, Copy, Debug)]
enum End {
    /// Esc once.
    Esc,
    /// The button the bar ends with.
    Button,
}

/// A tool just taken on the rectangle, and the words the released status line said when Esc and when the button put it
/// down.
struct Down {
    /// The code of the tool.
    tool: &'static str,
    /// The words Esc says, if any.
    esc: Option<Key>,
    /// The words the button says, if any.
    button: Option<Key>,
}

/// The same words both ways.
const fn both(tool: &'static str, said: Option<Key>) -> Down {
    Down { tool, esc: said, button: said }
}

/// The button the bar ends with, pressed.
fn press_end(driver: &mut Driver) {
    let words = [key!("cmd-cancel-esc"), key!("cmd-close-esc")]
        .into_iter()
        .map(|key| driver.say(key))
        .find(|words| driver.widget(words).is_some())
        .expect("a button ends the bar");
    driver.press_words(&words).expect("pressed");
}

/// Every tool of `rows` taken on the rectangle and put down by Esc and by the button: what the status line was told.
fn put_down_says(rows: &[Down]) {
    let mut wrong = Vec::new();
    for row in rows {
        for end in [End::Esc, End::Button] {
            let mut driver = start(&format!("put-down-{}-{end:?}", row.tool));
            Fixture::RectangleInSketch.build(&mut driver).expect("the fixture");
            let tool = driver.tool("sketch", Code::new(row.tool).expect("a code")).expect("the tool");
            driver.take(&tool).expect("taken");
            driver.settle().expect("settled");
            let before = driver.harness().told_count();
            let want = match end {
                End::Esc => {
                    driver.escape().expect("Esc");
                    row.esc
                }
                End::Button => {
                    press_end(&mut driver);
                    row.button
                }
            };
            driver.settle().expect("settled");
            let want: Vec<String> = want.into_iter().map(|key| driver.say(key)).collect();
            let told = driver.harness().words_since(before);
            if told != want || driver.tool_in_hand().is_some() {
                let held = driver.tool_in_hand().is_some();
                wrong.push(format!("{} by {end:?}: told {told:?}, wanted {want:?}, still in hand {held}", row.tool));
            }
            driver.quit();
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The words of a drawing or a dimension tool put down.
const RELEASED: Option<Key> = Some(key!("in-tool-released"));

#[test]
fn every_drawing_tool_of_lines_put_down_says_the_tool_is_put_down() {
    let released = RELEASED;
    put_down_says(&[
        both("line", released),
        both("rect", released),
        both("circle", released),
        both("arc", released),
        both("point", released),
    ]);
}

#[test]
fn every_drawing_tool_of_figures_put_down_says_the_tool_is_put_down() {
    let released = RELEASED;
    put_down_says(&[
        both("polygon", released),
        both("slot", released),
        both("ellipse", released),
        both("spline", released),
        both("text", released),
    ]);
}

#[test]
fn every_dimension_tool_put_down_says_the_tool_is_put_down() {
    let released = RELEASED;
    put_down_says(&[both("dim", released), both("dim-angle", released), both("dim-radius", released)]);
}

#[test]
fn every_cutting_and_corner_tool_put_down_says_what_the_released_window_said() {
    put_down_says(&[
        both("measure", Some(key!("in-measure-cancelled"))),
        both("trim", None),
        both("extend", None),
        both("break", None),
        both("corner", Some(key!("in-selection-cleared"))),
        both("corner-chamfer", Some(key!("in-selection-cleared"))),
    ]);
}

#[test]
fn every_tool_of_a_selection_put_down_says_what_the_released_window_said() {
    put_down_says(&[
        both("fillet-all", Some(key!("in-fillet-all-cancelled"))),
        Down { tool: "offset", esc: None, button: Some(key!("in-modify-cancelled")) },
        Down { tool: "mirror", esc: None, button: Some(key!("in-modify-cancelled")) },
        Down { tool: "delete", esc: None, button: Some(key!("in-modify-cancelled")) },
    ]);
}

#[test]
fn every_pattern_and_moving_tool_put_down_says_what_the_released_window_said() {
    put_down_says(&[
        both("pattern-linear", Some(key!("in-array-cancelled"))),
        both("pattern-circular", Some(key!("in-array-cancelled"))),
        both("move", Some(key!("in-move-cancelled"))),
        both("copy", Some(key!("in-move-cancelled"))),
        both("rotate", Some(key!("in-move-cancelled"))),
    ]);
}

/// A box standing at the geometry and how it was reached: the tool and its clicks on the rectangle's sheet.
struct Boxed {
    /// The code of the tool.
    tool: &'static str,
    /// The clicks.
    clicks: &'static [Point2],
}

#[test]
fn cancel_with_a_box_standing_closes_the_box_and_keeps_the_tool() {
    let rows = [
        Boxed { tool: "circle", clicks: &[Point2 { x: 70.0, y: 10.0 }, Point2 { x: 80.0, y: 10.0 }] },
        Boxed { tool: "fillet-all", clicks: &[Point2 { x: 10.0, y: 0.0 }] },
        Boxed { tool: "dim", clicks: &[Point2 { x: 10.0, y: 0.0 }, Point2 { x: 10.0, y: -8.0 }] },
    ];
    let cancel = |driver: &Driver| driver.say(key!("cmd-cancel-esc"));
    let mut wrong = Vec::new();
    for row in rows {
        let mut driver = start(&format!("cancel-box-{}", row.tool));
        Fixture::RectangleInSketch.build(&mut driver).expect("the fixture");
        let tool = driver.tool("sketch", Code::new(row.tool).expect("a code")).expect("the tool");
        driver.take(&tool).expect("taken");
        for at in row.clicks {
            driver.click_aim(&Aim::Sheet(*at)).expect("clicked");
        }
        driver.settle().expect("settled");
        let words = cancel(&driver);
        if driver.widget(&words).is_none() {
            wrong.push(format!("{}: no box with Cancel stands after its clicks", row.tool));
            driver.quit();
            continue;
        }
        driver.press_words(&words).expect("Cancel pressed");
        driver.settle().expect("settled");
        let held = driver.tool_in_hand().is_some();
        let boxed = driver.widget(&words).is_some();
        if !held || boxed {
            wrong.push(format!("{}: after Cancel still in hand {held}, the box still stands {boxed}", row.tool));
        }
        driver.quit();
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The turn of a picked line, its centre clicked so the box of its angle stands: Cancel there puts the turn down saying
/// nothing, Esc steps back to the centre and keeps it, as the released popup of the angle did (stand
/// `the_words_of_the_released_window`, rotate `SideThenPlace`: Button "cmd-cancel-esc" armed None, words unchanged; Esc
/// once armed `Move(Rotate)`). Red before: Cancel took Esc's step back and the turn stayed in hand.
#[test]
fn cancel_of_the_box_of_a_turn_puts_it_down_saying_nothing_and_esc_keeps_it() {
    let mut wrong = Vec::new();
    for end in [End::Button, End::Esc] {
        let mut driver = start(&format!("turn-box-{end:?}"));
        Fixture::LineAndAxisPicked.build(&mut driver).expect("the fixture");
        let tool = driver.tool("sketch", Code::new("rotate").expect("a code")).expect("the tool");
        driver.take(&tool).expect("taken");
        driver.click_aim(&Aim::Sheet(Point2 { x: 0.0, y: 0.0 })).expect("the centre clicked");
        driver.settle().expect("settled");
        let cancel = driver.say(key!("cmd-cancel-esc"));
        if driver.widget(&cancel).is_none() {
            wrong.push(format!("{end:?}: no box with Cancel stands after the centre"));
            driver.quit();
            continue;
        }
        let before = driver.harness().told_count();
        match end {
            End::Button => driver.press_words(&cancel).expect("Cancel pressed"),
            End::Esc => driver.key(egui::Key::Escape).expect("Esc"),
        }
        driver.settle().expect("settled");
        let held = driver.tool_in_hand().is_some();
        let told = driver.harness().words_since(before);
        let wanted_held = matches!(end, End::Esc);
        if held != wanted_held || !told.is_empty() {
            wrong.push(format!("{end:?}: in hand {held} (wanted {wanted_held}), told {told:?} (wanted nothing)"));
        }
        driver.quit();
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// THE POINTS OF A CLOSED SKETCH ARE NOT DRAWN IN 3D: the sketch left, opened again and left as it was, the 3D view is
/// drawn; opened again, a point put alone at (40, 40) and left, the view is drawn the same. The released 3D view drew a
/// closed sketch by its contours alone, no point and no origin (`render.rs`). Reported behaviour: the points of the
/// sketch stood in the 3D view.
#[test]
fn the_points_of_a_closed_sketch_are_not_drawn_in_3d() {
    const LOOK: qymcad_raster::PixelSize = qymcad_raster::PixelSize { width: 480, height: 360 };
    let mut driver = start("closed-sketch-points");
    Fixture::LineInSketch.build(&mut driver).expect("a line in a sketch");
    let sketch = driver.last_node(Some(qymcad_doc::FeatureCode::Sketch)).expect("the sketch");
    driver.leave_context().expect("the sketch left");
    driver.open_row(sketch).expect("the sketch opened");
    driver.leave_context().expect("the sketch left as it was");
    let before = driver.picture(LOOK).expect("the view drawn");
    driver.open_row(sketch).expect("the sketch opened");
    let point = driver.tool("sketch", code!("point")).expect("the point tool");
    driver.take(&point).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 40.0, y: 40.0 })).expect("the point put");
    driver.put_down().expect("put down");
    driver.leave_context().expect("the sketch left");
    let after = driver.picture(LOOK).expect("the view drawn");
    driver.quit();
    let differ = before.pixels().iter().zip(after.pixels()).filter(|(a, b)| a != b).count();
    assert_eq!(differ, 0, "the point put in the closed sketch changed {differ} pixels of the 3D view");
}

/// CANCEL OF A PATTERN WITH A PICK MADE PUTS IT DOWN, SAYING SO, AND ESC STEPS BACK A PICK, as the released pattern's
/// Cancel put the pattern down at once ("in-array-cancelled") while Esc stepped back: the bottom side of the rectangle
/// clicked with each pattern in hand, Cancel - the tool down and the words said; the same pick and Esc - the tool still
/// in hand. Reported behaviour: Cancel let the pick go and kept the pattern in hand.
#[test]
fn cancel_of_a_pattern_with_a_pick_puts_it_down_saying_so_and_esc_steps_back() {
    let mut wrong = Vec::new();
    for tool in ["pattern-linear", "pattern-circular"] {
        for end in [End::Button, End::Esc] {
            let mut driver = start(&format!("cancel-{tool}-{end:?}"));
            Fixture::RectangleInSketch.build(&mut driver).expect("the fixture");
            let id = driver.tool("sketch", Code::new(tool).expect("a code")).expect("the tool");
            driver.take(&id).expect("taken");
            driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 0.0 })).expect("the bottom side");
            driver.settle().expect("settled");
            let before = driver.harness().told_count();
            match end {
                End::Button => {
                    let words = driver.say(key!("cmd-cancel-esc"));
                    driver.press_words(&words).expect("Cancel pressed");
                }
                End::Esc => driver.escape().expect("Esc"),
            }
            driver.settle().expect("settled");
            let told = driver.harness().words_since(before);
            let held = driver.tool_in_hand().is_some();
            let cancelled = driver.say(key!("in-array-cancelled"));
            driver.quit();
            let right = match end {
                End::Button => !held && told == vec![cancelled],
                End::Esc => held,
            };
            if !right {
                wrong.push(format!("{tool} by {end:?}: still in hand {held}, told {told:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
