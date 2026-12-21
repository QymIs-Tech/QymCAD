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

/// The bounds of the lowest widget showing `words`: the row of the plan, under the path bar that may name a part too.
fn lowest(driver: &Driver, words: &str) -> egui::Rect {
    let shown = driver.widgets(words).into_iter().filter_map(|node| node.bounds);
    shown.max_by(|a, b| a.top().total_cmp(&b.top())).expect("the row is shown")
}

/// The tick before the words of the row of the plan showing `words` pressed, the program come to rest.
fn tick_pressed(driver: &mut Driver, words: &str) {
    let line = lowest(driver, words);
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
    let mut driver = crate::start("machining-tree-ticks");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    driver.settle().expect("the program comes to rest");
    // what stands near the colour of a cut with no path at all: the stock and the zero of the setup
    let bare = cut_pixels(&mut driver);
    for command in [code!("contour"), code!("pocket")] {
        crate::applied_on_top(&mut driver, command);
    }
    driver.put_down().expect("nothing in hand");
    driver.clear_selection().expect("nothing selected");
    driver.settle().expect("the program comes to rest");
    let both = cut_pixels(&mut driver);
    let first = crate::view_picture(&mut driver);
    let setup = plan_row_words(&driver, key!("cam-plan-setup-row"), 1);
    let contour = plan_row_words(&driver, key!("cam-plan-contour-row"), 1);
    // the operations of a plan are numbered through it: the pocket is the second
    let pocket = plan_row_words(&driver, key!("cam-plan-pocket-row"), 2);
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
    assert!(none <= bare + 10, "a path stands with both operations unticked: {none} pixels, {bare} with no path");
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

/// The words of the rows of the parts of the plan, in the order of their ids: the order they were brought in.
fn part_rows(driver: &Driver) -> Vec<String> {
    let section = qymcad_harness::machining_section(driver).expect("the section of the Machining");
    let name = |component| {
        let record = qymcad_doc::AnyId::Component(component);
        driver.harness().read(|read| qymcad_doc::display_name(&read.doc(), record)).expect("the program runs")
    };
    let row = |component| Phrase::new(key!("cam-plan-part-row")).with("name", Arg::from(name(component)));
    section.parts().map(|entry| driver.harness().say(&row(entry.part.source.component))).collect()
}

/// THE PLAN STANDS AS THE TREE OF THE CAD, A FOLDER OF THE PARTS OVER A FOLDER OF THE SETUPS, AND EVERY TICK HIDES
/// WHAT IT STANDS FOR: two blocks brought in, the second set up first, so "Setup 1" is the second block's; the plan
/// stands as "Parts (2)" over both parts, then "Setups (2)" over "Setup 1" and "Setup 2". The tick of the first part
/// takes its copy out of the view; the tick of "Setup 1" its stock and its zero, the copies staying; the tick of the
/// folder of the parts takes both copies, the camera standing still; ticked back, the view is the one it was. Red
/// before: the parts and setups had no folder, and a part row had no tick.
#[test]
fn the_plan_has_a_folder_of_parts_over_one_of_setups_and_every_tick_hides_what_it_stands_for() {
    let mut driver = crate::start("machining-tree-branches");
    let tops = crate::machining::two_blocks_brought_in(&mut driver);
    for top in [&tops[1], &tops[0]] {
        let run = qymcad_harness::RunOn { aim: top, command: code!("setup"), ends: qymcad_harness::RunEnds::Applied };
        qymcad_harness::run_on(&mut driver, run).expect("a setup made");
    }
    driver.clear_selection().expect("nothing selected");
    driver.settle().expect("the program comes to rest");
    let parts = part_rows(&driver);
    let [first_part, second_part] = parts.as_slice() else { panic!("GUARD: two parts, {parts:?}") };
    let second_setup = plan_row_words(&driver, key!("cam-plan-setup-row"), 1);
    let first_setup = plan_row_words(&driver, key!("cam-plan-setup-row"), 2);
    let folder = |driver: &Driver, words| driver.harness().say(&Phrase::new(words).with("n", Arg::count(2)));
    let parts_folder = folder(&driver, key!("cam-plan-parts-folder"));
    let setups_folder = folder(&driver, key!("cam-plan-setups-folder"));
    let order = [&parts_folder, first_part, second_part, &setups_folder, &second_setup, &first_setup];
    let tops_of: Vec<f32> = order.iter().map(|words| lowest(&driver, words).top()).collect();
    let first = crate::view_picture(&mut driver);
    tick_pressed(&mut driver, first_part);
    let no_first = crate::view_picture(&mut driver);
    tick_pressed(&mut driver, first_part);
    tick_pressed(&mut driver, &second_setup);
    let no_second = crate::view_picture(&mut driver);
    tick_pressed(&mut driver, &second_setup);
    let camera = driver.view().expect("the view").camera;
    tick_pressed(&mut driver, &parts_folder);
    let no_parts = crate::view_picture(&mut driver);
    let camera_hidden = driver.view().expect("the view").camera;
    tick_pressed(&mut driver, &parts_folder);
    let back = crate::view_picture(&mut driver);
    let camera_back = driver.view().expect("the view").camera;
    driver.quit();
    assert!(
        tops_of.windows(2).all(|pair| pair[0] < pair[1]),
        "the plan does not stand as the parts over the setups: {order:?} at {tops_of:?}"
    );
    let gone = crate::pictures_apart(qymcad_harness::Against { want: &first, got: &no_first });
    assert!(gone > crate::SAME_SHARE, "the first part unticked stays in the view: {gone} of the pixels moved");
    let gone = crate::pictures_apart(qymcad_harness::Against { want: &first, got: &no_second });
    assert!(gone > crate::SAME_SHARE, "the stock of the setup stays with it unticked: {gone} moved");
    assert_eq!(camera_hidden, camera, "every part unticked moved the camera");
    assert_eq!(camera_back, camera, "every part ticked back moved the camera");
    let more = crate::pictures_apart(qymcad_harness::Against { want: &no_first, got: &no_parts });
    assert!(more > crate::SAME_SHARE, "the folder of the parts unticked leaves the second part: {more} moved");
    let apart = crate::pictures_apart(qymcad_harness::Against { want: &first, got: &back });
    assert!(apart <= crate::SAME_SHARE, "the view ticked back is not the one it was: {apart} of the pixels differ");
}
