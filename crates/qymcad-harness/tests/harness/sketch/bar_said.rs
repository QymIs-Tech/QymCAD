//! THE BAR OF A SKETCH in the small things the frame of a tool must not lose: the count of what is selected stands at
//! the end of the bar, and Esc with Shift held puts the tool down as Esc does.
//!
//! Its `the_way_chosen_again_starts_the_drawing_anew` is held by the harness
//! (`sketch/shapes.rs::a_way_of_drawing_chosen_lets_go_of_the_points_clicked_before`, the row "rect corners").

use qymcad_harness::SCREEN;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::code;

use super::kit::empty_sketch;

/// How far across the window the count must reach: its right edge in the last fifth, right of the hints of the bar.
const AT_THE_END: f32 = 0.8;

/// THE COUNT OF WHAT IS SELECTED STANDS AT THE END OF THE BAR: in an open sketch with nothing selected, the words
/// "Selected: 0" end past four fifths of the window's width.
#[test]
fn the_count_of_the_selected_stands_at_the_end_of_the_bar() {
    let driver = empty_sketch("bar-count-at-end");
    let words = driver.harness().say(&Phrase::new(key!("opt-selected-n")).with("n", Arg::Count(0)));
    let ends: Vec<f32> = driver.widgets(&words).iter().filter_map(|node| node.bounds).map(|rect| rect.max.x).collect();
    driver.quit();
    let end = ends.iter().copied().fold(f32::MIN, f32::max);
    assert!(!ends.is_empty(), "the bar counts nothing selected: no {words:?} on screen");
    assert!(
        end > SCREEN.width * AT_THE_END,
        "the count of the selected ends at x {end} of {}, not at the end of the bar",
        SCREEN.width
    );
}

/// ESC WITH SHIFT HELD PUTS THE TOOL DOWN AS ESC DOES: the line tool taken, Shift+Esc - nothing in hand.
#[test]
fn esc_with_shift_held_puts_the_tool_down() {
    let mut driver = empty_sketch("bar-shift-esc");
    let line = driver.tool("sketch", code!("line")).expect("the line tool");
    driver.take(&line).expect("taken");
    let taken = driver.tool_in_hand();
    driver.key_with(egui::Key::Escape, egui::Modifiers::SHIFT).expect("Shift+Esc");
    let left = driver.tool_in_hand();
    driver.quit();
    assert!(taken.is_some(), "setup: the line is not in hand");
    assert_eq!(left, None, "Shift+Esc left the line in hand");
}
