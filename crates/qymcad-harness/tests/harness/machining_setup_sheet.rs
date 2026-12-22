//! THE SETUP SHEET OF A SETUP, from the click: the entry "Write the setup sheet" of the menu of the row of the setup
//! asks for the folder of programs first where the project has none, then writes the page beside the programs, named
//! by the setup: every operation of the setup in the order of the plan, the heading of the tools and the two pictures
//! of the stock on the table, once, by itself, as soon as its paths and pictures are drawn - one press, its bar
//! shown meanwhile; written again over itself after one question it is the same bytes. A setup of no operation is
//! refused in words and no page is written.

use std::path::{Path, PathBuf};

use qymcad_harness::{Driver, Fixture, plan_row_words};
use qymcad_home::Chooser;
use qymcad_phrase::{Arg, Phrase, key};

use crate::machining_programs::{NC, two_contours_saved};

/// The entry "Write the setup sheet" of the menu of the row of the first setup pressed.
fn sheet_pressed(driver: &mut Driver) {
    let setup = plan_row_words(driver, key!("cam-plan-setup-row"), 1);
    crate::of_the_row(driver, &setup, key!("cam-menu-write-sheet"));
    driver.settle().expect("the program comes to rest");
}

/// The pages written into `folder`.
fn pages_in(folder: &Path) -> Vec<String> {
    qymcad_harness::files_in(folder)
        .into_iter()
        .filter(|name| Path::new(name).extension().is_some_and(|ext| ext.eq_ignore_ascii_case("html")))
        .collect()
}

/// THE SHEET OF THE FIRST SETUP WRITTEN into `folder` by one press: the page stands once the program came to rest,
/// written by itself as its paths and pictures are drawn, with no second press.
fn sheet_written(driver: &mut Driver, folder: &Path) -> PathBuf {
    sheet_pressed(driver);
    match pages_in(folder).first() {
        Some(page) => folder.join(page),
        None => panic!("the setup sheet is not written by one press: {:?}", driver.harness().words_since(0)),
    }
}

/// THE SHEET OF A SETUP OF TWO CONTOURS: the entry with no folder of programs asks for one first; the page then stands
/// beside the programs, named by the setup; it names both contours in the order of the plan, holds the heading of the
/// tools and two pictures; pressed again, the question before a file is replaced is answered Yes and the page is the
/// same bytes.
#[test]
fn the_setup_sheet_is_written_beside_the_programs_names_the_operations_in_order_and_is_the_same_written_twice() {
    let mut driver = crate::start("machining-setup-sheet");
    let folder = two_contours_saved(&mut driver).join(NC);
    sheet_pressed(&mut driver);
    let asked = driver.harness().os().asked().last().map(|ask| ask.chooser);
    assert_eq!(asked, Some(Chooser::Folder), "the sheet with no folder of programs does not ask for one");
    driver.answer_file(&folder).expect("the folder chosen");
    assert!(pages_in(&folder).is_empty(), "the sheet is written before it is asked for again");

    let file = sheet_written(&mut driver, &folder);
    // written once by itself: no question of a file replaced, one page, and the bar of the wait gone
    let question = driver.say(key!("win-replace-q"));
    assert!(driver.widgets(&question).is_empty(), "the sheet written by itself is written twice");
    assert_eq!(pages_in(&folder).len(), 1, "the sheet written by itself makes more than one file");
    assert!(!bar_stands(&driver), "the bar of the sheet stands after it is written");
    let setup = plan_row_words(&driver, key!("cam-plan-setup-row"), 1);
    let title = driver.harness().say(&Phrase::new(key!("cam-sheet-title")).with("setup", Arg::Text(setup)));
    let name = file.file_name().and_then(|name| name.to_str()).map(str::to_owned);
    assert_eq!(name, Some(format!("{title}.html")), "the sheet is not named by its setup");
    let page = std::fs::read_to_string(&file).expect("the sheet");
    let contours: Vec<String> =
        [1, 2].iter().map(|place| plan_row_words(&driver, key!("cam-plan-contour-row"), *place)).collect();
    let at = |words: &str| page.find(words).unwrap_or_else(|| panic!("`{words}` is not on the sheet"));
    assert!(at(&contours[0]) < at(&contours[1]), "the operations stand out of the order of the plan");
    assert!(page.contains(&driver.say(key!("cam-sheet-tools"))), "the sheet has no table of the tools");
    assert_eq!(page.matches("data:image/png;base64,").count(), 2, "the two pictures of the stock on the table");

    let first = std::fs::read(&file).expect("the sheet");
    // pressed again once: the question stands as soon as the pictures are drawn again
    sheet_pressed(&mut driver);
    assert!(!driver.widgets(&question).is_empty(), "the sheet written again asks nothing before its file is replaced");
    driver.press(key!("confirm-yes")).expect("the question before the file is replaced answered Yes");
    driver.settle().expect("the program comes to rest");
    assert_eq!(pages_in(&folder).len(), 1, "written again the sheet makes another file");
    assert_eq!(std::fs::read(&file).expect("the sheet"), first, "the sheet written twice differs");
    driver.quit();
}

/// A SETUP OF NO OPERATION HAS NO SHEET: the folder of programs chosen by the entry of the sheet itself, the entry of
/// the setup says why in words and no page is written.
#[test]
fn the_sheet_of_a_setup_of_no_operation_is_refused_in_words_and_nothing_is_written() {
    let mut driver = crate::start("machining-setup-sheet-empty");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let project = driver.home().file("empty/block.qcad");
    let folder = project.parent().expect("the folder of the project").join(NC);
    std::fs::create_dir_all(&folder).expect("the folders of the project");
    driver.save_as(&project).expect("saved");
    sheet_pressed(&mut driver);
    let asked = driver.harness().os().asked().last().map(|ask| ask.chooser);
    assert_eq!(asked, Some(Chooser::Folder), "the sheet with no folder of programs does not ask for one");
    driver.answer_file(&folder).expect("the folder chosen");
    let said = driver.harness().told_count();
    sheet_pressed(&mut driver);
    // said by the sheet itself, or by the entry greyed for a setup with nothing to write
    let told = driver.harness().words_since(said);
    assert!(!told.is_empty(), "the sheet of the empty setup is refused without a word");
    assert!(pages_in(&folder).is_empty(), "a sheet is written of a setup of no operation");
    driver.quit();
}

/// Whether the bar of a sheet kept waiting stands: words beginning as its caption does, before its counts.
fn bar_stands(driver: &Driver) -> bool {
    let caption = driver
        .harness()
        .say(&Phrase::new(key!("cam-sheet-drawing")).with("done", Arg::count(0_u32)).with("of", Arg::count(0_u32)));
    let before: String = caption.chars().take_while(|letter| !letter.is_ascii_digit()).collect();
    driver
        .harness()
        .seen()
        .nodes
        .iter()
        .any(|node| qymcad_harness::words_of(node).is_some_and(|words| words.starts_with(&before)))
}

/// A SHEET ASKED AND LEFT FOR THE CAD IS WRITTEN ALL THE SAME: the folder of programs chosen, the entry pressed and the
/// CAD chosen on the path bar at once, before its pictures are drawn; once the program comes to rest the page stands
/// beside the programs. Reported behaviour: the sheet waited until the Machining was chosen again.
#[test]
fn a_sheet_asked_and_left_for_the_cad_is_written_as_soon_as_its_pictures_are_drawn() {
    let mut driver = crate::start("machining-setup-sheet-left");
    let folder = two_contours_saved(&mut driver).join(NC);
    sheet_pressed(&mut driver);
    driver.answer_file(&folder).expect("the folder chosen");
    let setup = plan_row_words(&driver, key!("cam-plan-setup-row"), 1);
    let row = driver.widgets(&setup).into_iter().find_map(|node| node.bounds).expect("the row of the setup");
    // the entry and the path bar pressed one after the other, the program not waited for between them: the CAD is
    // chosen while the pictures of the sheet are still being drawn. The entry is the one the menu opened, not a
    // button of the same words elsewhere
    let words = driver.say(key!("cam-menu-write-sheet"));
    let before: Vec<_> = driver.widgets(&words).into_iter().map(|node| node.bounds).collect();
    driver.click_with(row.center(), qymcad_harness::Button::Secondary).expect("the menu of the row");
    let opened = driver.widgets(&words).into_iter().map(|node| node.bounds).filter(|bounds| !before.contains(bounds));
    let entry = opened.flatten().last().expect("the entry of the sheet in the menu");
    driver.click_now(entry.center(), qymcad_harness::Button::Primary);
    // the Machining pressed again on the path bar gives the window back to the CAD
    let machining = driver.place_of(&driver.say(key!("wb-machining"))).expect("the Machining on the path bar");
    driver.click_now(machining, qymcad_harness::Button::Primary);
    assert!(pages_in(&folder).is_empty(), "GUARD: the CAD is chosen before the pictures of the sheet are drawn");
    driver.settle().expect("the program comes to rest");
    assert_ne!(
        driver.harness().bench().map(|bench| bench.as_str().to_owned()),
        Some(qymcad::harness::MACHINING.to_owned())
    );
    let pages = pages_in(&folder);
    driver.quit();
    assert_eq!(pages.len(), 1, "the sheet asked and left for the CAD is not written: {pages:?}");
}
