//! WHAT THE PLAN SHOWS OF ITS ROWS, from the click: a row selected stays so, its path stands bright over the others set
//! aside, its time is the one the simulation gives it, and the plan at rest computes nothing.

use qymcad_harness::{Driver, Fixture, plan_row_words};
use qymcad_math::work::{WorkKind, done_here};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_scheme::Role;
use qymcad_tool::code;

use crate::machining::{cut_pixels, pixels_of};

/// The block on its setup with a contour and a pocket on its top, nothing in hand and nothing selected.
fn two_operations(name: &str) -> Driver {
    let mut driver = crate::start(name);
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    for command in [code!("contour"), code!("pocket")] {
        crate::applied_on_top(&mut driver, command);
    }
    driver.put_down().expect("nothing in hand");
    driver.clear_selection().expect("nothing selected");
    driver.settle().expect("the program comes to rest");
    driver
}

/// Whether the row of `words` is drawn selected.
fn lit(driver: &Driver, words: &str) -> bool {
    driver.widgets(words).iter().any(|node| node.ticked == Some(qymcad_settings::Switched::On))
}

/// A ROW CLICKED IS SELECTED AND STAYS SO, ITS PATH ALONE BRIGHT: the pocket clicked, the contour's path is drawn
/// aside; nothing selected, both stand bright again.
#[test]
fn the_path_of_the_operation_selected_is_bright_and_the_others_stand_aside() {
    let mut driver = two_operations("machining-tree-bright");
    let both = cut_pixels(&mut driver);
    let none_aside = pixels_of(&mut driver, &[Role::ToolpathAside]);
    let contour = plan_row_words(&driver, key!("cam-plan-contour-row"), 1);
    driver.press_words(&contour).expect("the row clicked");
    driver.settle().expect("the program comes to rest");
    driver.frames_seen(5, |_| {});
    let held = lit(&driver, &contour);
    let one = cut_pixels(&mut driver);
    let aside = pixels_of(&mut driver, &[Role::ToolpathAside]);
    driver.clear_selection().expect("nothing selected");
    driver.settle().expect("the program comes to rest");
    let again = cut_pixels(&mut driver);
    driver.quit();
    assert!(held, "the row clicked is not selected over the next frames");
    assert!(
        one > 50 && one + 50 < both,
        "the path of the pocket is not set aside: {one} pixels of a cut, {both} of both"
    );
    assert!(aside > none_aside + 50, "no path stands aside: {aside} pixels, {none_aside} with none selected");
    assert_eq!(again, both, "the paths do not come back bright");
}

/// THE TIME OF THE ROWS IS THE TIME THE SIMULATION PLAYS: that of the setup is its whole run.
#[test]
fn the_time_of_a_setup_is_the_time_its_simulation_plays() {
    let mut driver = two_operations("machining-tree-time");
    driver.run_named(qymcad::harness::MACHINING, code!("simulate")).expect("the command pressed");
    driver.settle().expect("the program comes to rest");
    driver.press_words(&driver.say(key!("cam-sim-to-end"))).expect("to the end");
    driver.settle().expect("the program comes to rest");
    let total = crate::number_in_hand(&driver, code!("time"));
    let total = std::time::Duration::from_secs_f64(total.expect("the time of the run"));
    let words = driver.harness().say(&Phrase::new(key!("cam-cell-time")).with("time", Arg::Clock(total)));
    let shown = driver.widget(&words).is_some();
    driver.quit();
    assert!(shown, "no row of the plan says {words}");
}

/// THE PLAN AT REST COMPUTES NOTHING: over ten frames no path and no time is derived again.
#[test]
fn the_plan_at_rest_derives_nothing_over_ten_frames() {
    let mut driver = two_operations("machining-tree-rest");
    let rest = done_here();
    driver.frames_seen(10, |_| {});
    let derived = done_here().since(rest).of(WorkKind::Derived);
    driver.quit();
    assert_eq!(derived, 0);
}
