//! WHAT THE PROGRAM STARTS WITH, as its settings ask: with the last project asked for, the document saved in the run
//! before opens by itself; when that file is gone, the program starts on an empty document.

use qymcad_harness::{CheckHome, Driver, Fixture, Greeting, Machine};
use qymcad_home::Home;
use qymcad_settings::{FieldId, SettingValue, SettingsChange, SettingsStore, StartWith};

/// The settings of `home` set to start with the last project.
fn start_with_the_last_project(home: &CheckHome) {
    let mut store = SettingsStore::open(Home::under(home.path().to_path_buf())).store;
    let mut settings = store.settings().clone();
    settings.general.start_with = StartWith::LastProject;
    store
        .apply(SettingsChange { field: FieldId::Profile, value: SettingValue::Profile(Box::new(settings)) })
        .expect("the settings are written");
}

/// The program started again on `home`, which it ran on before.
fn again_on(home: CheckHome) -> Driver {
    let machine = Machine { greeting: Greeting::RunBefore, ..Machine::of(home) };
    match Driver::start(machine) {
        Ok(driver) => driver,
        Err(error) => panic!("the program starts again: {error}"),
    }
}

/// The file the document shown was opened from or saved to.
fn file_of(driver: &Driver) -> Option<std::path::PathBuf> {
    driver.harness().read(|read| read.file().path.clone()).flatten()
}

/// A run before: the home it ran on and where it saved the block.
struct RunBefore {
    home: CheckHome,
    saved: std::path::PathBuf,
}

/// The block saved in a first run on a fresh home, the home kept with the settings asking for the last project.
fn block_saved_in_a_run_before(name: &str) -> RunBefore {
    let mut driver = crate::start(name);
    Fixture::Block.build(&mut driver).expect("the block");
    let path = driver.home().file("block.qcad");
    driver.save_as(&path).expect("the block saved");
    let home = driver.quit_keeping_home();
    start_with_the_last_project(&home);
    RunBefore { home, saved: path }
}

#[test]
fn the_last_project_opens_by_itself_when_the_settings_ask_for_it() {
    let RunBefore { home, saved } = block_saved_in_a_run_before("start-with-last-project");
    let mut driver = again_on(home);
    driver.settle().expect("the program comes to rest");
    let opened = file_of(&driver);
    driver.quit();
    assert_eq!(opened, Some(saved), "the last project did not open at the start");
}

#[test]
fn a_last_project_gone_starts_on_an_empty_document() {
    let RunBefore { home, saved } = block_saved_in_a_run_before("start-with-last-project-gone");
    std::fs::remove_file(&saved).expect("the file taken away");
    let mut driver = again_on(home);
    driver.settle().expect("the program comes to rest");
    let opened = file_of(&driver);
    let nodes = driver.harness().read(|read| read.doc().timeline().order().len()).unwrap_or_default();
    driver.quit();
    assert_eq!(opened, None, "a file that is gone is held as the document");
    assert_eq!(nodes, 0, "the program started on a document of {nodes} nodes, not an empty one");
}
