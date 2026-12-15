//! THE PROGRAMS OF A WHOLE SETUP, from the click: the button of the row of the setup puts up the chooser of a folder, and
//! every operation of the setup is written into it, numbered by its place in the setup; files of those names there
//! already are replaced only after one question, and nothing is written of a setup with nothing to write.

use std::path::{Path, PathBuf};

use qymcad_harness::{Driver, Fixture, plan_row_words};
use qymcad_home::{Answered, Chooser, Chosen};
use qymcad_phrase::{Key, key};
use qymcad_tool::code;

/// The button of the row of the setup `place` pressed.
fn write_the_setup(driver: &mut Driver, place: u32) {
    let words = plan_row_words(driver, key!("cam-plan-setup-row"), place);
    crate::write_pressed(driver, &words);
}

/// An answer to the question before files are replaced, and what the file changed holds after it.
struct AnswerGiven<'a> {
    answer: Key,
    want: &'a str,
}

/// The names of the files of `folder`, in order.
fn names_in(folder: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(folder).expect("the folder of the programs");
    let mut names: Vec<String> =
        entries.map(|entry| entry.expect("a file").file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// An empty folder of the home of the check.
fn empty_folder(driver: &Driver, name: &str) -> PathBuf {
    let folder = driver.home().file(name);
    std::fs::create_dir_all(&folder).expect("a folder");
    folder
}

/// EVERY OPERATION OF A SETUP IS WRITTEN ONCE, NUMBERED BY ITS PLACE IN THE SETUP: two contours in the first setup and
/// one in the second - the first folder gets `01` and `02`, the second `01` of the third contour of the plan, each
/// file the bytes its operation is written with alone. Written again over a file the person changed, the program asks
/// once: No leaves the file as it is, Yes writes every one again; a file of another name is never touched.
#[test]
fn every_operation_of_a_setup_is_written_once_numbered_by_its_place_and_over_files_only_after_one_question() {
    let mut driver = crate::start("machining-setup-written");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    crate::applied_on_top(&mut driver, code!("contour"));
    crate::applied_on_top(&mut driver, code!("contour"));
    crate::applied_on_top(&mut driver, code!("setup"));
    crate::applied_on_top(&mut driver, code!("contour"));
    let contour = |driver: &Driver, place| plan_row_words(driver, key!("cam-plan-contour-row"), place);
    let first = empty_folder(&driver, "first");
    let second = empty_folder(&driver, "second");

    write_the_setup(&mut driver, 1);
    let asked = driver.harness().os().asked().last().map(|ask| ask.chooser);
    assert_eq!(asked, Some(Chooser::Folder), "the button of the setup does not ask for a folder");
    let said = driver.harness().told_count();
    driver.answer_file(&first).expect("the folder chosen");
    let written = names_in(&first);
    let stems: Vec<&str> = written.iter().filter_map(|name| Path::new(name).file_stem()?.to_str()).collect();
    let want = [format!("01_{}", contour(&driver, 1)), format!("02_{}", contour(&driver, 2))];
    assert_eq!(stems, want, "the programs of the first setup");
    let folder_said = first.display().to_string();
    assert!(
        driver.harness().words_since(said).iter().any(|words| words.contains(&folder_said) && words.contains('2')),
        "the two files written are not said"
    );

    write_the_setup(&mut driver, 2);
    driver.answer_file(&second).expect("the folder chosen");
    let of_second = names_in(&second);
    assert_eq!(of_second.len(), 1, "the second setup has one operation: {of_second:?}");
    assert!(of_second[0].starts_with(&format!("01_{}.", contour(&driver, 3))), "numbered by its setup: {of_second:?}");

    // the program of the second contour written alone is the one the setup wrote
    let words = contour(&driver, 2);
    crate::write_pressed(&mut driver, &words);
    let alone = driver.home().file(&format!("alone/{}", written[1]));
    driver.answer_file(&alone).expect("the file chosen");
    let read = |path: &Path| std::fs::read_to_string(path).expect("a program");
    assert_eq!(read(&alone), read(&first.join(&written[1])), "the setup wrote another program than the operation");

    let changed = first.join(&written[0]);
    let program = read(&changed);
    std::fs::write(&changed, "mine").expect("the file changed");
    std::fs::write(first.join("notes.txt"), "kept").expect("a file beside");
    // the chooser closed with no folder chosen writes nothing and asks nothing
    write_the_setup(&mut driver, 1);
    assert_eq!(driver.harness().os().answer(Chosen::Nothing), Answered::Sent, "the chooser of the folder is up");
    driver.settle().expect("the program comes to rest");
    assert!(driver.widgets(&driver.say(key!("win-replace-q"))).is_empty(), "a question with no folder chosen");
    assert_eq!(read(&changed), "mine", "a file written with no folder chosen");
    let no = AnswerGiven { answer: key!("confirm-no"), want: "mine" };
    let yes = AnswerGiven { answer: key!("confirm-yes"), want: program.as_str() };
    for AnswerGiven { answer, want } in [no, yes] {
        write_the_setup(&mut driver, 1);
        driver.answer_file(&first).expect("the folder chosen");
        assert_eq!(read(&changed), "mine", "the file is replaced before the question is answered");
        driver.press(answer).expect("the question before files are replaced");
        driver.settle().expect("the program comes to rest");
        assert_eq!(read(&changed), want, "{}", driver.say(answer));
    }
    assert_eq!(read(&first.join("notes.txt")), "kept", "a file of another name is touched");
    driver.quit();
}

/// A SETUP WITH NO OPERATION IS SAID AND NO CHOOSER IS PUT UP.
#[test]
fn a_setup_with_no_operation_is_said_and_no_folder_is_asked_for() {
    let mut driver = crate::start("machining-setup-empty");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let asked = driver.harness().os().asked().len();
    write_the_setup(&mut driver, 1);
    let said = driver.say(key!("cam-setup-no-operations"));
    let told = driver.harness().told().iter().any(|told| told.words == said);
    let asked_after = driver.harness().os().asked().len();
    driver.quit();
    assert!(told, "the empty setup is not said");
    assert_eq!(asked_after, asked, "a folder is asked for with nothing to write into it");
}
