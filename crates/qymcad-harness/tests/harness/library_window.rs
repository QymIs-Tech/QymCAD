//! THE WINDOW OF THE PARTS LIBRARY as a person uses it: a category pressed is lit alone, whichever tree it stands in,
//! and shows its own parts; the folder of the person's parts is made and shown by its button.

use std::path::{Path, PathBuf};

use qymcad_harness::{CheckHome, Driver, Machine};
use qymcad_home::{Folder, Home, ResourceKind};
use qymcad_phrase::key;
use qymcad_settings::Switched;

/// The folder of the person's parts of the home of `driver`.
fn parts_folder(driver: &Driver) -> PathBuf {
    Home::under(driver.home().path().to_path_buf()).folder(Folder::Resource(ResourceKind::LibraryPart))
}

/// The categories the window lists, top to bottom: the rows that are lit or not and count their parts.
fn categories(driver: &Driver) -> Vec<qymcad::harness::SeenNode> {
    let window = driver.window(&driver.say(key!("pl-title"))).expect("the library is open");
    let seen = driver.harness().seen();
    let mut rows: Vec<_> = seen
        .nodes
        .iter()
        .filter(|node| node.ticked.is_some() && node.label.as_deref().is_some_and(|label| label.ends_with(')')))
        .filter(|node| node.bounds.is_some_and(|rect| window.contains(rect.center())))
        .cloned()
        .collect();
    rows.sort_by(|a, b| a.bounds.map(|r| r.top()).partial_cmp(&b.bounds.map(|r| r.top())).expect("places"));
    rows
}

/// EACH CATEGORY PRESSED IS LIT ALONE: a person's part in a folder named as one of the shipped library is, every
/// category of both trees pressed in turn - one row is lit, the one pressed. Reported behaviour: "My parts" pressed,
/// the shipped library was lit with it.
#[test]
fn each_category_pressed_is_lit_alone() {
    let home = CheckHome::under(Path::new(env!("CARGO_TARGET_TMPDIR")), "library-categories").expect("a home");
    let mine = Home::under(home.path().to_path_buf()).folder(Folder::Resource(ResourceKind::LibraryPart));
    let shipped = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../qymcad-library/library/parts/boards");
    std::fs::create_dir_all(mine.join("boards")).expect("the folder");
    std::fs::copy(shipped.join("Type-C charger.qpart"), mine.join("boards/mine.qpart"))
        .expect("a part of the person's");
    let mut driver = Driver::start(Machine::of(home)).expect("the program starts");
    driver.menu(&[key!("menu-windows"), key!("win-parts-library")]).expect("Windows -> Parts library");
    driver.settle().expect("settled");
    let count = categories(&driver).len();
    assert!(count >= 5, "GUARD: {count} categories of the two trees");
    let mut faults = Vec::new();
    for k in 0..count {
        let row = categories(&driver)[k].bounds.expect("a place");
        driver.click(row.center()).expect("the category pressed");
        driver.settle().expect("settled");
        let lit: Vec<usize> = categories(&driver)
            .iter()
            .enumerate()
            .filter(|(_, node)| node.ticked == Some(Switched::On))
            .map(|(at, _)| at)
            .collect();
        if lit != [k] {
            faults.push(format!("category {k} pressed: {lit:?} are lit"));
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE FOLDER OF THE PERSON'S PARTS IS SHOWN FROM THE LIBRARY, made where it is missing and as it is where it stands.
#[test]
fn the_folder_of_the_persons_parts_is_shown_from_the_library() {
    let mut driver = crate::start("library-folder");
    let folder = parts_folder(&driver);
    let mut faults = Vec::new();
    for stands in [folder.exists(), true] {
        driver.menu(&[key!("menu-windows"), key!("win-parts-library")]).expect("Windows -> Parts library");
        driver.settle().expect("settled");
        let before = driver.harness().os().opened().len();
        let pressed = driver.press(key!("pl-open-folder"));
        driver.settle().expect("settled");
        let opened = driver.harness().os().opened()[before..].to_vec();
        let wanted = [qymcad_home::OsTarget::Folder { path: folder.clone() }];
        if pressed.is_err() || opened != wanted || !folder.is_dir() {
            faults.push(format!("the folder stood: {stands}; pressed {pressed:?}, opened {opened:?}"));
        }
        driver.close_window(&driver.say(key!("pl-title"))).expect("closed by its cross");
        driver.settle().expect("settled");
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}
