//! THE TOOL "PATTERN", from the click: the row of a contour selected in the plan, "Pattern" taken - the contour in
//! hand at once; "In a row" chosen, 3 typed as the count and a step typed - the path is drawn at every copy before
//! Enter, more of it than the contour alone; Enter keeps the copies on the contour as one step, which undo takes back
//! and redo lays again. A count below two is refused in words and Enter changes nothing.

use qymcad_cam::OpCopies;
use qymcad_doc::{PatternNumbers, RowNumbers};
use qymcad_harness::{Driver, plan_row_words};
use qymcad_math::Vec2;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{ChoiceKey, FieldKey, ModeIs, ModeKey, code};

use crate::machining::{cam_section, cut_pixels, enter};

/// The most copies the law of the copies takes, as its words say it (`MOST_COPIES` of `qymcad-cam`'s `copies.rs`).
const MOST_COPIES: u32 = 2_000;
/// The step of the copies along X typed, mm: past the 40 the block is wide, so no copy of the path lies on another.
const STEP_X: f64 = 45.0;
/// The cut pixels each more copy adds before Enter, in tenths of the one contour, at least: the ends of a copy are seen
/// at another slant than those of the contour - 5 tenths is asked of each.
const MORE_TENTHS: usize = 5;
/// The lines the wheel is turned to zoom out before the path is measured: the view the Machining opens on is framed on
/// the block, and the third copy, 90 mm along X, stood past its edge; 4 lines still left it half cut off.
const ZOOMED_OUT: f32 = -10.0;

/// The copies every operation of the section is cut at, in the order of the plan.
fn copies(driver: &Driver) -> Vec<OpCopies> {
    cam_section(driver).operations().map(|entry| entry.op.copies).collect()
}

/// The row of the contour selected by a click and "Pattern" taken: the contour is in hand at once.
fn pattern_taken(driver: &mut Driver) {
    let row = plan_row_words(driver, key!("cam-plan-contour-row"), 1);
    driver.press_words(&row).expect("the row of the contour clicked");
    driver.settle().expect("the program comes to rest");
    driver.run_named(qymcad::harness::MACHINING, code!("pattern")).expect("Pattern taken");
    driver.settle().expect("the program comes to rest");
    assert_eq!(driver.held_count("operation"), 1, "the contour selected is not taken at once");
}

/// "In a row" chosen on the bar, `count` and the step along X typed.
fn in_a_row(driver: &mut Driver, count: &str) {
    let row = ModeIs { group: ModeKey::of(code!("copies")), choice: ChoiceKey::of(code!("row")) };
    driver.set_mode(&row).expect("In a row");
    driver.type_field(&FieldKey::of(code!("count")), count).expect("the count typed");
    driver.type_field(&FieldKey::of(code!("step-x")), &format!("{STEP_X}")).expect("the step typed");
    driver.type_field(&FieldKey::of(code!("step-y")), "0").expect("the step along Y typed");
    driver.settle().expect("the program comes to rest");
}

/// THE CONTOUR CUT AT THREE COPIES IN A ROW: before the tool the path shows once; in hand with 2 and then 3 typed each
/// more copy adds at least [`MORE_TENTHS`] tenths of the one contour, the section still unchanged; Enter is one step - the contour is cut at three
/// copies a step apart along X; undo takes the copies off, redo lays them again.
#[test]
fn a_contour_patterned_three_times_in_a_row_is_drawn_three_times_and_kept_as_one_step() {
    let mut driver = crate::contour_on_the_block("machining-pattern");
    driver.clear_selection().expect("nothing selected");
    // the view the Machining opens on is framed on the block: zoomed out, as a person does, so every copy is in it
    let origin = driver.on_screen(qymcad_math::Point3::ORIGIN).expect("the origin on screen");
    driver.wheel(origin, ZOOMED_OUT).expect("zoomed out");
    let once = cut_pixels(&mut driver);
    assert!(once > 0, "GUARD: the path of the contour is drawn");
    pattern_taken(&mut driver);
    assert_eq!(copies(&driver), vec![OpCopies::One], "GUARD: the contour is cut once");
    in_a_row(&mut driver, "2");
    let twice = cut_pixels(&mut driver);
    in_a_row(&mut driver, "3");
    let thrice = cut_pixels(&mut driver);
    let more = once * MORE_TENTHS;
    assert!(twice * 10 >= once * 10 + more, "the second copy is not drawn before Enter: {twice} pixels against {once}");
    assert!(
        thrice * 10 >= twice * 10 + more,
        "the third copy is not drawn before Enter: {thrice} pixels against {twice}"
    );
    assert_eq!(copies(&driver), vec![OpCopies::One], "the preview changed the section");

    let steps = crate::undo_steps(&driver);
    enter(&mut driver);
    assert_eq!(crate::undo_steps(&driver), steps + 1, "the copies are not one step");
    let three = OpCopies::Laid(PatternNumbers::Linear {
        first: RowNumbers { count: 3, step: Vec2 { x: STEP_X, y: 0.0 } },
        second: None,
    });
    assert_eq!(copies(&driver), vec![three], "the contour is not cut at three copies in a row");
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(copies(&driver), vec![OpCopies::One], "undo does not take the copies off");
    driver.redo().expect("redo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(copies(&driver), vec![three], "redo does not lay the copies again");
    driver.quit();
}

/// A COUNT BELOW TWO IS NO PATTERN: 1 typed - the law of the copies is said on the bar; Enter writes no step and the
/// contour is still cut once.
#[test]
fn a_pattern_of_one_copy_is_refused_in_words_and_enter_changes_nothing() {
    let mut driver = crate::contour_on_the_block("machining-pattern-one");
    driver.clear_selection().expect("nothing selected");
    pattern_taken(&mut driver);
    in_a_row(&mut driver, "1");
    let law = Phrase::new(key!("cam-copies-bad")).with("most", Arg::count(MOST_COPIES));
    let law = driver.harness().say(&law);
    assert!(!driver.widgets(&law).is_empty(), "the law of the copies is not said: `{law}`");
    let steps = crate::undo_steps(&driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    assert_eq!(crate::undo_steps(&driver), steps, "a refused pattern wrote a step");
    assert_eq!(copies(&driver), vec![OpCopies::One], "a refused pattern changed the contour");
    driver.quit();
}
