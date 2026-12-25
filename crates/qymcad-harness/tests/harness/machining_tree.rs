//! WHAT THE PLAN SHOWS OF ITS ROWS, from the click: a row selected stays so, its path stands bright over the others set
//! aside, its time is the one the simulation gives it, and the plan at rest computes nothing: no path, no key of one,
//! and the points of the paths shown are the ones the paths hold, copied for no frame.

use std::sync::Arc;

use qymcad_harness::{Driver, Fixture, plan_row_words};
use qymcad_math::work::{WorkKind, done_here};
use qymcad_math::{Point3, tol};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_raster::{Overlay, OverlayRole};
use qymcad_scheme::Role;
use qymcad_tool::code;

use crate::machining::cut_pixels;

/// The block on its setup with a contour and a pocket on its top, nothing in hand and nothing selected.
pub(crate) fn two_operations(name: &str) -> Driver {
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
    let none_aside = driver.pixels_of(&[Role::ToolpathAside]).expect("a picture of the view");
    let contour = plan_row_words(&driver, key!("cam-plan-contour-row"), 1);
    driver.press_words(&contour).expect("the row clicked");
    driver.settle().expect("the program comes to rest");
    driver.frames_seen(5, |_| {});
    let held = lit(&driver, &contour);
    let one = cut_pixels(&mut driver);
    let aside = driver.pixels_of(&[Role::ToolpathAside]).expect("a picture of the view");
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

/// THE TIME OF THE ROWS IS THE TIME THE SIMULATION PLAYS: that of the setup is its whole run, said in its column or,
/// where the column gave its room to the names, under the pointer at the row.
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
    // in its column, or under the pointer at the row where the column gave its room to the names of a narrow panel -
    // the panel of this window: its list 244 points, the names 166, the cells 29 and 21, the marks 24, the buttons 32
    let in_column = driver.widget(&words).is_some();
    let setup = plan_row_words(&driver, key!("cam-plan-setup-row"), 1);
    let row = driver.place_of(&setup).expect("the row of the setup");
    driver.rest_over(row);
    let under_pointer = driver.widget(&words).is_some();
    driver.quit();
    assert!(in_column || under_pointer, "the row of the setup does not say {words}");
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

/// The points of every run of a path the view shows now, in the order they are laid.
pub(crate) fn path_points(driver: &Driver) -> Vec<Arc<[Point3]>> {
    points_of_paths(driver.harness().marks_laid_over())
}

/// The points of every run of a path among `marks`, in the order they are laid: those at rest ([`path_points`]) and
/// those a tool in hand draws alike, the arcs laid within one sag.
pub(crate) fn points_of_paths(marks: Vec<Overlay>) -> Vec<Arc<[Point3]>> {
    runs_of_paths(marks).iter().filter_map(|run| run.line_points(tol::SAG_MAX)).map(Arc::from).collect()
}

/// The runs of a path among `marks`, in the order they are laid: a polyline each, or a line with exact arcs in it.
pub(crate) fn runs_of_paths(marks: Vec<Overlay>) -> Vec<Overlay> {
    let of_a_path = |mark: &Overlay| {
        let (Overlay::Lines { role, .. } | Overlay::Curves { role, .. }) = mark else { return false };
        matches!(role, OverlayRole::PathCut | OverlayRole::PathRapid | OverlayRole::PathLead | OverlayRole::PathPlunge)
    };
    marks.into_iter().filter(of_a_path).collect()
}

/// Two runs drawn, one of a frame and one of a later.
struct Frames<'a> {
    before: &'a Overlay,
    after: &'a Overlay,
}

impl Frames<'_> {
    /// Whether the two are drawn from the very same points and arcs, none copied.
    fn shared(&self) -> bool {
        match (self.before, self.after) {
            (Overlay::Lines { points, .. }, Overlay::Lines { points: later, .. }) => Arc::ptr_eq(points, later),
            (Overlay::Curves { line, .. }, Overlay::Curves { line: later, .. }) => Arc::ptr_eq(line, later),
            _ => false,
        }
    }
}

/// THE PATHS SHOWN ARE COPIED AND KEYED FOR NO FRAME: at rest, over ten frames, no key of a path is worked out, the
/// points of every run of a path are the very ones of the frame before, and the points carried from their frame to the
/// world are fewer than the paths have.
#[test]
fn the_plan_at_rest_copies_no_point_of_a_path_and_works_out_no_key() {
    let mut driver = two_operations("machining-tree-rest-copies");
    let count: usize = path_points(&driver).iter().map(|points| points.len()).sum();
    let shown = runs_of_paths(driver.harness().marks_laid_over());
    let rest = done_here();
    driver.frames_seen(10, |_| {});
    let work = done_here().since(rest);
    let again = runs_of_paths(driver.harness().marks_laid_over());
    driver.quit();
    assert!(count > 0, "GUARD: no path is shown");
    assert_eq!(work.of(WorkKind::PathKeyed), 0, "keys of paths worked out at rest");
    assert_eq!(shown.len(), again.len(), "GUARD: other runs are shown at rest");
    let shared = shown.iter().zip(&again).filter(|pair| Frames { before: pair.0, after: pair.1 }.shared()).count();
    assert_eq!(shared, shown.len(), "the points of a path are copied for a frame");
    assert_eq!(work.of(WorkKind::CurveDrawn), 0, "arcs of the paths laid again at rest");
    let carried = work.of(WorkKind::PointCarried);
    assert!(carried < u64::try_from(count).expect("a count"), "{carried} points carried in ten frames of {count}");
}

/// A STEP KEYS EACH PATH OF THE PLAN IT LEAVES ONCE AT MOST: the last operation undone and done again, one operation
/// and then two stand - three keys at most, twice as many let through for a step the window answers in two revisions,
/// and none for a plan read before.
#[test]
fn a_step_works_out_the_key_of_each_path_of_the_plan_no_more_than_twice() {
    let start = done_here();
    let mut driver = two_operations("machining-tree-keys");
    let before = done_here();
    driver.undo().expect("undone");
    driver.settle().expect("the program comes to rest");
    let one = path_points(&driver).len();
    driver.redo().expect("done again");
    driver.settle().expect("the program comes to rest");
    let two = path_points(&driver).len();
    let keyed = done_here().since(before).of(WorkKind::PathKeyed);
    driver.quit();
    assert!(one > 0 && two > one, "GUARD: {one} runs shown with the pocket undone, {two} with it done again");
    assert!(before.since(start).of(WorkKind::PathKeyed) > 0, "GUARD: the keys worked out are not counted");
    assert!(keyed <= 6, "{keyed} keys worked out for three paths");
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
    driver.press_row_tick(&setup).expect("the tick pressed");
    let under_setup = cut_pixels(&mut driver);
    driver.press_row_tick(&setup).expect("the tick pressed");
    let setup_back = cut_pixels(&mut driver);
    driver.press_row_tick(&pocket).expect("the tick pressed");
    let one = cut_pixels(&mut driver);
    driver.press_row_tick(&contour).expect("the tick pressed");
    let none = cut_pixels(&mut driver);
    let no_paths = crate::view_picture(&mut driver);
    driver.press_row_tick(&setup).expect("the tick pressed");
    let no_setup = crate::view_picture(&mut driver);
    for words in [&setup, &contour, &pocket] {
        driver.press_row_tick(words).expect("the tick pressed");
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
    let parts = crate::machining::part_rows(&driver);
    let [first_part, second_part] = parts.as_slice() else { panic!("GUARD: two parts, {parts:?}") };
    let second_setup = plan_row_words(&driver, key!("cam-plan-setup-row"), 1);
    let first_setup = plan_row_words(&driver, key!("cam-plan-setup-row"), 2);
    let folder = |driver: &Driver, words| driver.harness().say(&Phrase::new(words).with("n", Arg::count(2)));
    let parts_folder = folder(&driver, key!("cam-plan-parts-folder"));
    let setups_folder = folder(&driver, key!("cam-plan-setups-folder"));
    let order = [&parts_folder, first_part, second_part, &setups_folder, &second_setup, &first_setup];
    let tops_of: Vec<f32> =
        order.iter().map(|words| driver.lowest_widget(words).expect("the row is shown").top()).collect();
    let first = crate::view_picture(&mut driver);
    driver.press_row_tick(first_part).expect("the tick pressed");
    let no_first = crate::view_picture(&mut driver);
    driver.press_row_tick(first_part).expect("the tick pressed");
    driver.press_row_tick(&second_setup).expect("the tick pressed");
    let no_second = crate::view_picture(&mut driver);
    driver.press_row_tick(&second_setup).expect("the tick pressed");
    // a tick of a row of a setup not active makes that setup active: the folder is turned and turned back over the
    // view as these ticks left it
    let before_folder = crate::view_picture(&mut driver);
    let camera = driver.view().expect("the view").camera;
    driver.press_row_tick(&parts_folder).expect("the tick pressed");
    let no_parts = crate::view_picture(&mut driver);
    let camera_hidden = driver.view().expect("the view").camera;
    driver.press_row_tick(&parts_folder).expect("the tick pressed");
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
    let gone = crate::pictures_apart(qymcad_harness::Against { want: &before_folder, got: &no_second });
    assert!(gone > crate::SAME_SHARE, "the tick of the setup taken off and put back changes nothing: {gone} moved");
    let apart = crate::pictures_apart(qymcad_harness::Against { want: &before_folder, got: &back });
    assert!(apart <= crate::SAME_SHARE, "the view ticked back is not the one it was: {apart} of the pixels differ");
}

/// A TICK PUT BACK MOVES NO CAMERA after the table was looked at whole over parts hidden: every part unticked, the
/// machine tool taken - the view goes onto the whole table - and given up, then the parts ticked back.
#[test]
fn parts_ticked_back_after_the_machine_was_looked_at_move_no_camera() {
    let mut driver = crate::start("machining-tree-machine-looked-at");
    let tops = crate::machining::two_blocks_brought_in(&mut driver);
    let run = qymcad_harness::RunOn { aim: &tops[0], command: code!("setup"), ends: qymcad_harness::RunEnds::Applied };
    qymcad_harness::run_on(&mut driver, run).expect("a setup made");
    driver.clear_selection().expect("nothing selected");
    driver.settle().expect("the program comes to rest");
    let shown = crate::view_picture(&mut driver);
    let folder = driver.harness().say(&Phrase::new(key!("cam-plan-parts-folder")).with("n", Arg::count(2)));
    driver.press_row_tick(&folder).expect("the tick pressed");
    driver.settle().expect("the program comes to rest");
    let hidden = driver.view().expect("the view").camera;
    let no_parts = crate::view_picture(&mut driver);
    driver.run_named(qymcad::harness::MACHINING, code!("machine")).expect("the tool taken");
    driver.set_mode(&crate::machining::machine("typical-hobby")).expect("a machine chosen");
    driver.settle().expect("the program comes to rest");
    let whole = driver.view().expect("the view").camera;
    driver.put_down().expect("the tool given up");
    driver.settle().expect("the program comes to rest");
    let before = driver.view().expect("the view").camera;
    driver.press_row_tick(&folder).expect("the tick pressed");
    driver.settle().expect("the program comes to rest");
    let after = driver.view().expect("the view").camera;
    let back = crate::view_picture(&mut driver);
    driver.quit();
    let gone = crate::pictures_apart(qymcad_harness::Against { want: &shown, got: &no_parts });
    assert!(gone > crate::SAME_SHARE, "GUARD: the parts unticked stay in the view: {gone} of the pixels moved");
    let came = crate::pictures_apart(qymcad_harness::Against { want: &no_parts, got: &back });
    assert!(came > crate::SAME_SHARE, "GUARD: the parts ticked back are not in the view: {came} moved");
    assert_ne!(whole, hidden, "GUARD: the machine tool does not look at the table whole");
    assert_eq!(after, before, "the parts ticked back moved the camera");
}

/// PARTS TICKED OFF AND BACK ONE BY ONE MOVE NO CAMERA with no setup made and no machine of a known table: the plate is
/// laid round the parts left in the view, so it changes with every tick, and the view stands still over it, read in the
/// frame of the plate it is seated in ([`qymcad_view::Camera::in_level`]). Each tick takes its part out of the view
/// or brings it back.
#[test]
fn parts_ticked_off_and_back_one_by_one_move_no_camera() {
    let mut driver = crate::start("machining-tree-one-by-one");
    let _tops = crate::machining::two_blocks_brought_in(&mut driver);
    driver.clear_selection().expect("nothing selected");
    driver.settle().expect("the program comes to rest");
    let parts = crate::machining::part_rows(&driver);
    let [first, second] = parts.as_slice() else { panic!("GUARD: two parts, {parts:?}") };
    let over_plate = |driver: &mut Driver| driver.view().expect("the view").camera.in_level();
    let camera = over_plate(&mut driver);
    let mut faults = Vec::new();
    for (row, left) in [first, second, first, second].into_iter().zip([1, 0, 1, 2]) {
        driver.press_row_tick(row).expect("the tick pressed");
        driver.settle().expect("the program comes to rest");
        let stands = over_plate(&mut driver);
        let slid = stands.target.distance(camera.target);
        if slid > tol::WELD.mm || stands.scale != camera.scale || stands.orbit != camera.orbit {
            faults.push(format!(
                "{left} parts left: the camera moved by {slid} mm, from {:?} to {:?}",
                camera.scale, stands.scale
            ));
        }
        let seen = crate::machining::spread(&crate::machining::laid(&mut driver)).copies.len();
        if seen != left {
            faults.push(format!("{left} parts left: {seen} copies in the view"));
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}
