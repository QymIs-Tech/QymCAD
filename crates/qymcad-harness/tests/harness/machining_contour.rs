//! THE TOOL "CUT CONTOUR" BY ITS RULES, from the click: the top of the copy of the block on its setup selected before
//! the command is taken at once and its path drawn before Enter, in the colour of a cut; Esc leaves nothing. Enter adds
//! the contour as one step - outside the top, four sides, or inside where "Inside" is ticked - its path standing in the
//! view at rest, and undo takes it back.
//! A part with no setup is said in words and Enter adds nothing.

use qymcad_cam::{CamSection, ContourSide, OperationKind};
use qymcad_harness::{Driver, Fixture};
use qymcad_phrase::key;
use qymcad_tool::{Aim, code};

use crate::machining::cam_section;

/// The pixels of the picture of the view near the colour of a cut of a toolpath.
fn cut_pixels(driver: &mut Driver) -> usize {
    let cut = crate::sketch::role_colour(driver, qymcad_scheme::Role::ToolpathCut);
    let picture = driver.picture(qymcad_harness::CHECK_PICTURE).expect("a picture of the view");
    let near = |a: u8, b: u8| a.abs_diff(b) <= 24;
    picture.pixels().iter().filter(|p| near(p.r, cut.r()) && near(p.g, cut.g()) && near(p.b, cut.b())).count()
}

/// The top of the copy of the block clicked, and "Cut contour" run.
fn contour_on_the_top(driver: &mut Driver) {
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    let run = qymcad_harness::RunOn { aim: &top, command: code!("contour"), ends: qymcad_harness::RunEnds::InHand };
    qymcad_harness::run_on(driver, run).expect("the command run on the top of the copy");
}

/// The contours the section holds: their sides and how many edges their chains run along.
fn contours(section: &CamSection) -> Vec<ContourSide> {
    section
        .operations()
        .map(|entry| match &entry.op.kind {
            OperationKind::Contour(contour) => {
                assert_eq!(contour.chain.edges.len(), 4, "the contour of the top of the block runs along four edges");
                contour.side
            }
        })
        .collect()
}

#[test]
fn the_top_selected_before_cut_contour_is_taken_at_once_drawn_before_enter_and_esc_leaves_nothing() {
    let mut driver = crate::start("machining-contour-preview");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    // the axis Z of the zero of the setup is a blue near the cut's: the path is what the tool adds to it
    let before = cut_pixels(&mut driver);
    contour_on_the_top(&mut driver);
    let drawn = cut_pixels(&mut driver);
    assert!(drawn > before + 50, "the path of the contour is not drawn before Enter: {drawn} pixels, {before} before");
    driver.escape().expect("Esc lets the picks go");
    driver.settle().expect("the program comes to rest");
    driver.escape().expect("Esc puts the tool down");
    driver.settle().expect("the program comes to rest");
    assert!(contours(&cam_section(&driver)).is_empty(), "Esc made a contour");
    assert_eq!(cut_pixels(&mut driver), before, "the path stays drawn after Esc");
    driver.quit();
}

#[test]
fn enter_adds_the_contour_outside_or_inside_as_one_step_and_undo_takes_it_back() {
    for side in [ContourSide::Outside, ContourSide::Inside] {
        let mut driver = crate::start("machining-contour-enter");
        Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
        let steps = driver.undo_steps().expect("the steps");
        let before = cut_pixels(&mut driver);
        contour_on_the_top(&mut driver);
        if side == ContourSide::Inside {
            driver.press(key!("cam-contour-inside")).expect("Inside ticked");
            driver.settle().expect("the program comes to rest");
        }
        driver.enter().expect("Enter");
        driver.settle().expect("the program comes to rest");
        assert_eq!(contours(&cam_section(&driver)), vec![side], "{side:?}: one contour on that side");
        assert_eq!(driver.undo_steps().expect("the steps"), steps + 1, "{side:?}: one step");
        // the path of the contour stands in the view at rest, the tool put down
        let at_rest = cut_pixels(&mut driver);
        assert!(at_rest > before + 50, "{side:?}: the path is not drawn at rest: {at_rest} pixels, {before} before");
        driver.undo().expect("undo");
        driver.settle().expect("the program comes to rest");
        assert!(contours(&cam_section(&driver)).is_empty(), "{side:?}: undo left the contour");
        assert_eq!(cut_pixels(&mut driver), before, "{side:?}: the path stays drawn after undo");
        driver.quit();
    }
}

#[test]
fn a_part_with_no_setup_is_said_and_enter_adds_nothing() {
    let mut driver = crate::start("machining-contour-no-setup");
    Fixture::BlockInMachining.build(&mut driver).expect("the block brought in");
    contour_on_the_top(&mut driver);
    let said = driver.say(key!("cam-contour-no-setup"));
    assert!(!driver.widgets(&said).is_empty(), "the part with no setup is not said on the window");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    assert!(contours(&cam_section(&driver)).is_empty(), "a contour was made with no setup");
    driver.quit();
}

/// The cutter of the one contour the section holds, mm.
fn cutter_of_the_contour(driver: &Driver) -> Option<f64> {
    let section = cam_section(driver);
    let entry = section.operations().next()?;
    let OperationKind::Contour(contour) = &entry.op.kind;
    Some(contour.cutter.size.diameter.mm)
}

/// A CONTOUR IS REOPENED FROM ITS ROW OF THE PLAN, CHANGED AS ONE STEP, AND TAKEN OUT BY ITS CROSS: the contour of the
/// top made, its row "Contour 1" double-clicked - "Cut contour" in hand on it - the cutter typed 4 and Enter: the one
/// contour has the cutter 4, one step more; the cross of its row takes it out, and undo brings it back.
#[test]
fn a_contour_is_reopened_from_its_row_changed_in_one_step_and_taken_out_by_its_cross() {
    let mut driver = crate::start("machining-contour-reopened");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    contour_on_the_top(&mut driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    assert_eq!(cutter_of_the_contour(&driver), Some(6.0), "GUARD: the contour is made with the cutter of 6");
    let row = driver.harness().say(
        &qymcad_phrase::Phrase::new(key!("cam-plan-contour-row")).with("number", qymcad_phrase::Arg::count(1_u32)),
    );
    driver.double_click_words(&row).expect("the row of the contour double-clicked");
    driver.settle().expect("the program comes to rest");
    let steps = driver.undo_steps().expect("the steps");
    driver.type_field(&qymcad_tool::FieldKey::of(code!("diameter")), "4").expect("the cutter typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    assert_eq!(contours(&cam_section(&driver)).len(), 1, "the contour reopened was made again, not changed");
    assert_eq!(cutter_of_the_contour(&driver), Some(4.0), "the cutter typed is not the contour's");
    assert_eq!(driver.undo_steps().expect("the steps"), steps + 1, "the change is not one step");
    let at = driver.widgets(&row).into_iter().find_map(|node| node.bounds).expect("the row of the contour").center();
    let cross = crate::button_on_row(&driver, at, egui_phosphor::regular::X).expect("the cross of the row");
    driver.click(cross).expect("the cross clicked");
    driver.settle().expect("the program comes to rest");
    assert!(contours(&cam_section(&driver)).is_empty(), "the cross left the contour");
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(contours(&cam_section(&driver)).len(), 1, "undo did not bring the contour back");
    driver.quit();
}

/// THE PROGRAM OF A CONTOUR IS WRITTEN FROM ITS ROW: the contour of the top made, the button of its row "Contour 1"
/// pressed - the chooser offers `01_Contour 1` with the extension of the setup's controller - and the file chosen
/// answered: the file holds a program of G-code that changes the cutter in, starts the spindle and cuts, and it is
/// said written.
#[test]
fn the_program_of_a_contour_is_written_from_its_row_into_the_file_chosen() {
    let mut driver = crate::start("machining-contour-written");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    contour_on_the_top(&mut driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let row = qymcad_phrase::Phrase::new(key!("cam-plan-contour-row")).with("number", qymcad_phrase::Arg::count(1_u32));
    let row = driver.harness().say(&row);
    let at = driver.widgets(&row).into_iter().find_map(|node| node.bounds).expect("the row of the contour").center();
    let write =
        crate::button_on_row(&driver, at, egui_phosphor::regular::FILE_ARROW_DOWN).expect("the button of the row");
    driver.click(write).expect("the button pressed");
    driver.settle().expect("the program comes to rest");
    let offered = driver.harness().os().asked().last().and_then(|ask| ask.file_name.clone());
    let offered = offered.expect("the chooser offered no name");
    assert!(offered.starts_with(&format!("01_{row}.")), "the chooser offered {offered}");
    let to = driver.home().file(&format!("programs/{offered}"));
    std::fs::create_dir_all(to.parent().expect("a folder")).expect("the folder of the programs");
    let said = driver.harness().told_count();
    driver.answer_file(&to).expect("the chooser answered");
    let program = std::fs::read_to_string(&to).expect("the program is written");
    for word in ["T1", "M3", "G1"] {
        assert!(program.contains(word), "the program has no {word}:\n{program}");
    }
    let kind = driver.say(key!("cam-gcode-file"));
    assert!(
        driver.harness().words_since(said).iter().any(|words| words.contains(&kind)),
        "the program is not said written"
    );
    driver.quit();
}

/// THE PATH OF AN OPERATION AT REST IS COMPUTED ONCE, NOT EVERY FRAME: the contour of the top made, its path is derived
/// by a job once and stands in the view; ten frames more draw it and compute nothing.
#[test]
fn the_path_of_a_contour_at_rest_is_computed_once_and_not_every_frame() {
    let mut driver = crate::start("machining-contour-once");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let before = cut_pixels(&mut driver);
    contour_on_the_top(&mut driver);
    let made = qymcad_math::work::done_here();
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let derived = |since| qymcad_math::work::done_here().since(since).of(qymcad_math::work::WorkKind::Derived);
    assert_eq!(derived(made), 1, "the path at rest is not derived once after Enter");
    let rest = qymcad_math::work::done_here();
    driver.frames_seen(10, |_| {});
    assert_eq!(derived(rest), 0, "the path at rest is derived again over ten frames");
    let at_rest = cut_pixels(&mut driver);
    assert!(at_rest > before + 50, "the path is not drawn at rest: {at_rest} pixels, {before} before");
    driver.quit();
}
