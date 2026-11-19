//! ESC IN A CORNER TOOL: the set goes with the tool put down, and one step back lets go of the whole set and keeps the
//! tool for the next corner, as the released corner box did.

use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_tool::{Aim, code};

use super::corners::{ROUNDED_ARC, SQUARE, crossing_lines, cut, set_size};
use super::{chain, curve_count};
use crate::start;

/// ESC TAKES THE SET WITH THE TOOL: two sides of the square picked with the fillet in hand (the second with Shift),
/// then Esc pressed until the tool is down - nothing stays selected, nothing is cut.
#[test]
fn esc_takes_the_set_of_corners_with_the_tool() {
    let mut driver = start("corner-esc");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    chain(&mut driver, &SQUARE);
    let before = curve_count(&mut driver);
    let tool = driver.tool("sketch", code!("corner")).expect("the fillet");
    driver.take(&tool).expect("taken");
    let left = driver.aim(&Aim::Sheet(Point2 { x: 0.0, y: 25.0 })).expect("on screen");
    let bottom = driver.aim(&Aim::Sheet(Point2 { x: 20.0, y: 10.0 })).expect("on screen");
    driver.click(left).expect("the left side");
    driver.click_holding(bottom, egui::Modifiers::SHIFT).expect("the bottom with Shift");
    let mut presses = 0;
    while driver.tool_in_hand().is_some() && presses < 5 {
        driver.escape().expect("Esc");
        presses += 1;
    }
    let picked = driver.harness().read(|read| read.selection().items().len()).expect("the program runs");
    let down = driver.tool_in_hand().is_none();
    let after = curve_count(&mut driver);
    driver.quit();
    assert!(down, "five presses of Esc left the fillet in hand");
    assert_eq!(picked, 0, "the tool put down by Esc left {picked} items selected");
    assert_eq!(after, before, "Esc cut a corner");
}

/// Esc pressed while the tool in hand holds a set, at most five times: the sizes of the set before the first press and
/// after each.
fn step_back_sizes(driver: &mut Driver) -> Vec<usize> {
    let mut sizes = vec![set_size(driver)];
    while set_size(driver) > 0 && driver.tool_in_hand().is_some() && sizes.len() < 6 {
        driver.escape().expect("Esc");
        sizes.push(set_size(driver));
    }
    sizes
}

/// Whether the sizes of a set stepped back are its first size and then none: no curve let go alone.
fn whole_at_once(sizes: &[usize]) -> bool {
    sizes.last() == Some(&0) && sizes.iter().all(|size| *size == 0 || Some(size) == sizes.first())
}

/// ONE STEP BACK TAKES THE WHOLE SET AND LEAVES THE TOOL FOR THE NEXT CORNER: two sides of the square picked with the
/// fillet, then with the chamfer, in hand (the second with Shift), Esc pressed one at a time - the set goes from two
/// curves to none in one press, and a click on the left side then is taken into the set; the corner of a crossing
/// named by a click, following the pointer, let go by Esc - a click on a line is taken then, not spent fixing a corner
/// let go; a rounding reopened by a double click on its arc - its step back puts the tool down. Red before: a press
/// let go of the bottom only, the set held one curve.
#[test]
fn one_step_back_takes_the_whole_set_of_corners_and_leaves_the_tool() {
    let mut driver = start("corner-step-back");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    chain(&mut driver, &SQUARE);
    let left = driver.aim(&Aim::Sheet(Point2 { x: 0.0, y: 25.0 })).expect("on screen");
    let bottom = driver.aim(&Aim::Sheet(Point2 { x: 20.0, y: 10.0 })).expect("on screen");
    let mut faults = Vec::new();
    for code in [code!("corner"), code!("corner-chamfer")] {
        let tool = driver.tool("sketch", code.clone()).expect("the corner tool");
        driver.take(&tool).expect("taken");
        driver.click(left).expect("the left side");
        driver.click_holding(bottom, egui::Modifiers::SHIFT).expect("the bottom with Shift");
        let sizes = step_back_sizes(&mut driver);
        let held = driver.tool_in_hand().is_some();
        driver.click(left).expect("the left side again");
        let next = set_size(&driver);
        driver.put_down().expect("put down");
        if !whole_at_once(&sizes) || !held || next == 0 {
            faults.push(format!("{code:?}: the set after each Esc {sizes:?}, held {held}, next set {next}"));
        }
    }
    let rounded = [Point2 { x: 0.0, y: 25.0 }, Point2 { x: 20.0, y: 10.0 }];
    cut(&mut driver, &code!("corner"), None, &rounded, 8.0);
    driver.put_down().expect("put down");
    let on_arc = driver.aim(&Aim::Sheet(ROUNDED_ARC)).expect("the arc on screen");
    driver.double_click(on_arc).expect("a double click on the arc");
    let reopened = step_back_sizes(&mut driver);
    if driver.tool_in_hand().is_some() {
        faults.push(format!("the rounding reopened is still in hand after its step back: {reopened:?}"));
    }
    driver.quit();
    let mut driver = crossing_lines("corner-step-back-crossing");
    let tool = driver.tool("sketch", code!("corner")).expect("the fillet");
    driver.take(&tool).expect("taken");
    let crossing = driver.aim(&Aim::Sheet(Point2 { x: 0.0, y: 0.0 })).expect("the crossing on screen");
    driver.click(crossing + egui::vec2(6.0, -6.0)).expect("at the crossing");
    let sizes = step_back_sizes(&mut driver);
    driver.click_aim(&Aim::Sheet(Point2 { x: 15.0, y: 0.0 })).expect("the line along X");
    let next = set_size(&driver);
    driver.quit();
    if !whole_at_once(&sizes) || next == 0 {
        faults.push(format!("the corner of the crossing: the set after each Esc {sizes:?}, next set {next}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
