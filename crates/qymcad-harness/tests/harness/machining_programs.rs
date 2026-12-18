//! THE WINDOW "PROGRAMS", from the click: "Write programs" on the bar opens it on the program of the active setup;
//! with no folder the program says so, "Choose folder" puts up the chooser of a folder beside the saved project and
//! keeps it as one step; the files are then not written yet, "Write" writes one for each operation and they stand
//! written; an operation changed makes its file out of date, "Write all" writes it again and leaves the other as it
//! was; the folder is kept in the project, saved and opened again.

use std::path::{Path, PathBuf};

use qymcad_harness::{Driver, Fixture, ProgramsInto, plan_row_words};
use qymcad_home::Chooser;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{FieldKey, code};

use crate::machining::{cam_section, enter, reopened};

/// The name of the folder of programs beside the project.
pub(crate) const NC: &str = "NC";

/// THE BLOCK ON ITS SETUP WITH TWO CONTOURS ROUND ITS TOP, saved as a project of its own folder: the folder of the
/// project, where the programs are kept beside.
pub(crate) fn two_contours_saved(driver: &mut Driver) -> PathBuf {
    Fixture::BlockOnSetup.build(driver).expect("the block on its setup");
    crate::applied_on_top(driver, code!("contour"));
    crate::applied_on_top(driver, code!("contour"));
    project_saved(driver)
}

/// THE PROJECT SAVED as `block.qcad` in a folder of its own, an empty folder of programs [`NC`] made beside it: the
/// folder of the project.
pub(crate) fn project_saved(driver: &mut Driver) -> PathBuf {
    let project = driver.home().file("project/block.qcad");
    let folder = project.parent().expect("the folder of the project").to_path_buf();
    std::fs::create_dir_all(folder.join(NC)).expect("the folders of the project");
    driver.save_as(&project).expect("saved");
    folder
}

/// THE PROGRAMS OF THE SETUP STANDING `place`-th IN THE PLAN WRITTEN AS A PERSON WRITES THEM: the project saved beside
/// its folder of programs ([`project_saved`]), then "Write the program" of the setup's row and "Write" in the window
/// ([`qymcad_harness::programs_written`]). The files written, in order.
pub(crate) fn setup_written(driver: &mut Driver, place: u32) -> Vec<PathBuf> {
    let folder = project_saved(driver).join(NC);
    let into = ProgramsInto { setup: place, folder: &folder };
    let names = qymcad_harness::programs_written(driver, into).expect("the programs of the setup written");
    names.iter().map(|name| folder.join(name)).collect()
}

/// The window "Programs" opened by "Write programs" on the bar.
pub(crate) fn programs_opened(driver: &mut Driver) {
    driver.run_named(qymcad::harness::MACHINING, code!("write")).expect("Write programs");
    driver.settle().expect("the program comes to rest");
    let title = driver.say(key!("cam-programs-title"));
    assert!(driver.window(&title).is_some(), "\"Write programs\" does not open the window of the programs");
}

/// The window "Programs" closed by its cross.
pub(crate) fn programs_closed(driver: &mut Driver) {
    let title = driver.say(key!("cam-programs-title"));
    crate::windows::close_window(driver, &title);
}

/// THE WORDS OF THE ROW OF THE FIRST PROGRAM in the tree: its setup and the O-number of its first file, as the plan
/// numbers a setup written whole.
fn program_row(driver: &Driver) -> String {
    let plans = cam_section(driver).program_plans();
    let first = plans.first().and_then(|plan| plan.files.first()).and_then(|file| file.number);
    let setup = plan_row_words(driver, key!("cam-plan-setup-row"), 1);
    let row = Phrase::new(key!("cam-program-row"))
        .with("setup", Arg::Text(setup))
        .with("number", Arg::count(first.expect("the O-number of the first file")));
    driver.harness().say(&row)
}

/// A row of the window by the words it shows, and what its mark of the state should say.
#[derive(Clone, Copy)]
struct RowLine<'a> {
    row: &'a str,
    says: &'a str,
}

/// WHETHER THE MARK OF THE STATE ON THE LINE OF THE ROW SHOWING `row` - right of its words - says `says` under the
/// pointer resting on it. The rows of the window stand over the view, so the marks of the plan's rows
/// ([`crate::machining_engrave::row_marked`], left of the view) are not looked at.
fn window_row_says(driver: &mut Driver, line: RowLine<'_>) -> bool {
    let RowLine { row, says } = line;
    let nodes = driver.harness().seen().nodes.clone();
    let Some(at) = nodes.iter().find(|node| node.label.as_deref() == Some(row)).and_then(|node| node.bounds) else {
        return false;
    };
    let on_line: Vec<egui::Rect> = nodes
        .iter()
        .filter_map(|node| node.bounds)
        .filter(|bounds| bounds.min.x >= at.max.x - 1.0 && (at.min.y..=at.max.y).contains(&bounds.center().y))
        .collect();
    for bounds in on_line {
        driver.rest_over(bounds.center());
        driver.frames_seen(crate::window_released::TOOLTIP_FRAMES, |_| {});
        if !driver.widgets(says).is_empty() {
            return true;
        }
    }
    false
}

/// The bytes of `file`.
fn bytes(file: &Path) -> Vec<u8> {
    std::fs::read(file).expect("a program written")
}

/// THE PROGRAMS OF A SETUP KEPT IN THE FOLDER THE WINDOW CHOSE, EACH FILE SAID AS IT STANDS THERE: no folder - the
/// program says so; the folder chosen beside the project - one step, both files not written yet; "Write" - two files,
/// each said written; the step-down of the first contour changed - its file out of date, the other written; "Write
/// all" - the first file written again with other bytes, the second the same; both written. The project saved and
/// opened again holds the folder.
#[test]
fn the_window_of_the_programs_writes_each_file_into_its_folder_and_says_how_each_stands() {
    let mut driver = crate::start("machining-programs-window");
    let beside = two_contours_saved(&mut driver);
    let folder = beside.join(NC);
    programs_opened(&mut driver);
    let program = program_row(&driver);
    let none = driver.say(key!("cam-programs-folder-none"));
    assert!(
        window_row_says(&mut driver, RowLine { row: &program, says: &none }),
        "the program does not say it has no folder"
    );

    let steps = crate::undo_steps(&driver);
    driver.press(key!("cam-programs-choose-folder")).expect("Choose folder");
    let asked = driver.harness().os().asked().last().map(|ask| ask.chooser);
    assert_eq!(asked, Some(Chooser::Folder), "\"Choose folder\" does not ask for a folder");
    driver.answer_file(&folder).expect("the folder chosen");
    assert_eq!(crate::undo_steps(&driver), steps + 1, "the folder chosen is not one step");
    assert!(cam_section(&driver).programs_folder().is_some(), "the section keeps no folder of programs");
    let not_yet = driver.say(key!("cam-program-not-written"));
    assert!(
        window_row_says(&mut driver, RowLine { row: &program, says: &not_yet }),
        "the program does not say it is not written yet"
    );

    driver.press(key!("cam-program-write")).expect("Write");
    driver.settle().expect("the files are written");
    let files = qymcad_harness::files_in(&folder);
    assert_eq!(files.len(), 2, "one file for each contour: {files:?}");
    let written = driver.say(key!("cam-program-written"));
    for file in &files {
        assert!(window_row_says(&mut driver, RowLine { row: file, says: &written }), "`{file}` is not said written");
    }
    let first = bytes(&folder.join(&files[0]));
    let second = bytes(&folder.join(&files[1]));

    programs_closed(&mut driver);
    reopened(&mut driver, key!("cam-plan-contour-row"));
    driver.type_field(&FieldKey::of(code!("step-down")), "0.7").expect("the step-down typed");
    enter(&mut driver);
    programs_opened(&mut driver);
    let out_of_date = driver.say(key!("cam-program-out-of-date"));
    let stale = window_row_says(&mut driver, RowLine { row: &files[0], says: &out_of_date });
    assert!(stale, "the file of the contour changed is not said out of date");
    assert!(
        window_row_says(&mut driver, RowLine { row: &files[1], says: &written }),
        "the file of the other contour is not said written"
    );
    driver.press(key!("cam-programs-write-all")).expect("Write all");
    driver.settle().expect("the files are written");
    assert_eq!(qymcad_harness::files_in(&folder), files, "\"Write all\" wrote other files");
    assert_ne!(bytes(&folder.join(&files[0])), first, "the file out of date is not written again");
    assert_eq!(bytes(&folder.join(&files[1])), second, "the file written is changed");
    for file in &files {
        assert!(
            window_row_says(&mut driver, RowLine { row: file, says: &written }),
            "`{file}` is not said written after \"Write all\""
        );
    }
    programs_closed(&mut driver);

    let saved = beside.join("block.qcad");
    driver.save_as(&saved).expect("saved");
    driver.open(&saved).expect("opened");
    driver.settle().expect("the program comes to rest");
    let kept = cam_section(&driver).programs_folder().cloned();
    assert!(kept.is_some(), "the folder of programs is not kept in the project");
    driver.quit();
}

/// THE FOLDER OF PROGRAMS IS ONE STEP OF ITS OWN: chosen, undone - no folder - and redone - the same folder.
#[test]
fn the_folder_of_programs_chosen_is_undone_and_redone_as_one_step() {
    let mut driver = crate::start("machining-programs-folder-undo");
    let beside = two_contours_saved(&mut driver);
    programs_opened(&mut driver);
    driver.press(key!("cam-programs-choose-folder")).expect("Choose folder");
    driver.answer_file(&beside.join(NC)).expect("the folder chosen");
    let chosen = cam_section(&driver).programs_folder().cloned();
    assert!(chosen.is_some(), "GUARD: the folder is kept");
    programs_closed(&mut driver);
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(cam_section(&driver).programs_folder(), None, "undo leaves the folder chosen");
    driver.redo().expect("redo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(cam_section(&driver).programs_folder().cloned(), chosen, "redo does not choose the same folder");
    driver.quit();
}
