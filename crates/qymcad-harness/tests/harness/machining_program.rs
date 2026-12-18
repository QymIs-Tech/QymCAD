//! THE PROGRAMS OF A WHOLE SETUP, from the click: "Write the program" of the row of the setup opens the window
//! "Programs" on it, and "Write" there writes every operation of the setup into the folder of programs, numbered by
//! its place in the setup; written again, the same bytes stand and a file of another name is never touched, and
//! nothing is written of a setup with nothing to write. A file changed outside the program is asked about first:
//! `machining_programs`.

use std::path::Path;

use qymcad_harness::{Driver, Fixture, plan_row_words};
use qymcad_phrase::key;
use qymcad_tool::code;

/// EVERY OPERATION OF A SETUP IS WRITTEN ONCE, NUMBERED BY ITS PLACE IN THE SETUP: two contours in the first setup and
/// one in the second - the first setup writes `01` and `02`, the second `01` of the third contour of the plan, into
/// the one folder of programs. Written again, every file holds the program's bytes as before; a file of another name
/// is never touched.
#[test]
fn every_operation_of_a_setup_is_written_once_numbered_by_its_place_and_a_file_of_another_name_is_never_touched() {
    let mut driver = crate::start("machining-setup-written");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    crate::applied_on_top(&mut driver, code!("contour"));
    crate::applied_on_top(&mut driver, code!("contour"));
    crate::applied_on_top(&mut driver, code!("setup"));
    crate::applied_on_top(&mut driver, code!("contour"));
    let contour = |driver: &Driver, place| plan_row_words(driver, key!("cam-plan-contour-row"), place);
    let stem = |file: &Path| file.file_stem().and_then(|stem| stem.to_str()).unwrap_or_default().to_owned();

    let first = crate::machining_programs::setup_written(&mut driver, 1);
    let stems: Vec<String> = first.iter().map(|file| stem(file)).collect();
    let want = [format!("01_{}", contour(&driver, 1)), format!("02_{}", contour(&driver, 2))];
    assert_eq!(stems, want, "the programs of the first setup");

    let both = crate::machining_programs::setup_written(&mut driver, 2);
    let third = format!("01_{}", contour(&driver, 3));
    let of_second: Vec<&std::path::PathBuf> = both.iter().filter(|file| !first.contains(file)).collect();
    assert_eq!(of_second.len(), 1, "the second setup has one operation: {both:?}");
    assert_eq!(stem(of_second[0]), third, "numbered by its setup: {both:?}");

    let read = |path: &Path| std::fs::read_to_string(path).expect("a program");
    let program = read(&first[0]);
    let folder = first[0].parent().expect("the folder of programs");
    std::fs::write(folder.join("notes.txt"), "kept").expect("a file beside");
    let again = crate::machining_programs::setup_written(&mut driver, 1);
    assert!(first.iter().all(|file| again.contains(file)), "written again, a file of the setup is gone: {again:?}");
    assert_eq!(read(&first[0]), program, "written again, the program's bytes are others");
    assert_eq!(read(&folder.join("notes.txt")), "kept", "a file of another name is touched");
    driver.quit();
}

/// A SETUP WITH NO OPERATION IS SAID AND NO CHOOSER IS PUT UP: "Write the program" of its row is refused in words and
/// opens no window.
#[test]
fn a_setup_with_no_operation_is_said_and_no_folder_is_asked_for() {
    let mut driver = crate::start("machining-setup-empty");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let asked = driver.harness().os().asked().len();
    crate::write_the_setup(&mut driver, 1);
    let said = driver.say(key!("cam-setup-no-operations"));
    let told = driver.harness().told().iter().any(|told| told.words == said);
    let opened = driver.window(&driver.say(key!("cam-programs-title"))).is_some();
    let asked_after = driver.harness().os().asked().len();
    driver.quit();
    assert!(told, "the empty setup is not said");
    assert!(!opened, "the window of the programs opens on a setup with nothing to write");
    assert_eq!(asked_after, asked, "a folder is asked for with nothing to write into it");
}
