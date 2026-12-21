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

/// The tick before the words of the row of the plan showing `words` pressed, the program come to rest.
fn tick_pressed(driver: &mut Driver, words: &str) {
    let line = driver.widget(words).and_then(|node| node.bounds).expect("the row is shown");
    let tick = crate::tick_left_of(driver, line).and_then(|node| node.bounds).expect("the row has a tick");
    driver.click(tick.center()).expect("the tick pressed");
    driver.settle().expect("the program comes to rest");
}

/// THE TICKS OF THE PLAN SHOW AND HIDE WHAT THE VIEW DRAWS: the tick of the setup taken off alone hides every path of
/// it, and ticked back shows them; the tick of the pocket hides its path alone; that of the contour too, no path
/// stands; that of the setup then takes its stock and its zero away; all ticked back, the view is the one it was. Red
/// before: the rows of the plan had no tick.
#[test]
fn the_ticks_of_the_plan_hide_a_path_alone_or_a_setup_with_its_stock_and_zero() {
    let mut driver = two_operations("machining-tree-ticks");
    let both = cut_pixels(&mut driver);
    let first = crate::view_picture(&mut driver);
    let setup = plan_row_words(&driver, key!("cam-plan-setup-row"), 1);
    let contour = plan_row_words(&driver, key!("cam-plan-contour-row"), 1);
    let pocket = plan_row_words(&driver, key!("cam-plan-pocket-row"), 1);
    tick_pressed(&mut driver, &setup);
    let under_setup = cut_pixels(&mut driver);
    tick_pressed(&mut driver, &setup);
    let setup_back = cut_pixels(&mut driver);
    tick_pressed(&mut driver, &pocket);
    let one = cut_pixels(&mut driver);
    tick_pressed(&mut driver, &contour);
    let none = cut_pixels(&mut driver);
    let no_paths = crate::view_picture(&mut driver);
    tick_pressed(&mut driver, &setup);
    let no_setup = crate::view_picture(&mut driver);
    for words in [&setup, &contour, &pocket] {
        tick_pressed(&mut driver, words);
    }
    let again = cut_pixels(&mut driver);
    let back = crate::view_picture(&mut driver);
    driver.quit();
    assert!(under_setup < 10, "a path stands with its setup unticked: {under_setup} pixels");
    assert_eq!(setup_back, both, "the paths do not come back with the tick of their setup");
    assert!(
        one > 50 && one + 50 < both,
        "the pocket's path is not hidden alone: {one} pixels of a cut, {both} of both"
    );
    assert!(none < 10, "a path stands with both operations unticked: {none} pixels");
    let gone = crate::pictures_apart(qymcad_harness::Against { want: &no_paths, got: &no_setup });
    assert!(
        gone > crate::SAME_SHARE,
        "the stock and the zero stay with the setup unticked: {gone} of the pixels moved"
    );
    assert_eq!(again, both, "the paths do not come back with their ticks");
    let apart = crate::pictures_apart(qymcad_harness::Against { want: &first, got: &back });
    assert!(apart <= crate::SAME_SHARE, "the view ticked back is not the one it was: {apart} of the pixels differ");
}

/// THE TOOL IN HAND COMPUTES ITS PATH ONLY AS A JOB, ONCE: a pocket taken on the top of the block and left in hand
/// draws its path, every path computed came as a job that landed - its preview and its check before Enter read the
/// one path - and ten frames after it at rest compute and derive nothing, so no two drafts let each other go. Red
/// before: the preview and the check each computed the path on the window's thread at every refresh.
#[test]
fn the_path_of_the_tool_in_hand_is_computed_as_a_job_and_never_on_the_window() {
    let mut driver = two_operations("machining-tree-draft-path");
    let rest = done_here();
    let aim = qymcad_tool::Aim::Face(qymcad_tool::kit::BLOCK.top());
    let run = qymcad_harness::RunOn { aim: &aim, command: code!("pocket"), ends: qymcad_harness::RunEnds::InHand };
    qymcad_harness::run_on(&mut driver, run).expect("the pocket in hand on the top of the block");
    driver.settle().expect("the program comes to rest");
    let landed = done_here();
    driver.frames_seen(10, |_| {});
    let quiet = done_here().since(landed);
    let done = landed.since(rest);
    let drawn = cut_pixels(&mut driver);
    driver.quit();
    let computed = done.of(WorkKind::PathComputed);
    let jobs = done.of(WorkKind::Derived);
    assert!(drawn > 50, "the pocket in hand draws no path: {drawn} pixels of a cut");
    assert!(computed <= jobs, "{computed} paths computed for {jobs} jobs landed: a path was computed on the window");
    let again = quiet.of(WorkKind::PathComputed) + quiet.of(WorkKind::Derived);
    assert_eq!(again, 0, "the tool in hand at rest computes or derives again over ten frames");
}
