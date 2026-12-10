//! WHAT THE PROGRAM STARTS WITH, as its settings ask: with the last project asked for, the document saved in the run
//! before opens by itself; when that file is gone, the program starts on an empty document.

use qymcad_harness::{CheckHome, Driver, Fixture, Greeting, Machine, SettingsWritten};
use qymcad_settings::{FieldId, SettingValue, SettingsChange, StartWith};

/// The settings of `home` set to start with the last project.
fn start_with_the_last_project(home: &CheckHome) {
    let written = home.change_settings(|opened| {
        let mut settings = opened.clone();
        settings.general.start_with = StartWith::LastProject;
        SettingsChange { field: FieldId::Profile, value: SettingValue::Profile(Box::new(settings)) }
    });
    assert_eq!(written.ok(), Some(SettingsWritten::Changed), "the settings are written");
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

/// The build a machine says its last start ran as, before the start the probe looks at.
#[derive(Clone, Copy, Debug)]
enum RanBefore {
    /// Another build: a version installed over the one that ran here.
    Other,
    /// None: a machine the version before this one ran on, which kept no build.
    Never,
}

/// THE FIRST START OF ANOTHER BUILD OPENS NO PROJECT BY ITSELF, AND SAYS SO: the block saved in a run before, the
/// settings asking for the last project, the machine saying its last start ran another build, or none - the start
/// opens an empty document, keeps the block first in the recent files and says why on the line of messages; the start
/// after it, of the same build, opens the block by itself. Reported behaviour: a project the version before left hung
/// the first start of the new one on its splash.
#[test]
fn the_first_start_of_another_build_opens_no_project_by_itself_and_says_so() {
    let mut faults = Vec::new();
    for before in [RanBefore::Other, RanBefore::Never] {
        let RunBefore { home, saved } = block_saved_in_a_run_before(&format!("start-new-build-{before:?}"));
        let ran_as = match before {
            RanBefore::Other => qymcad_settings::RanAs::Build { line: "v0.0.0-dev.20200101 (000000000)".to_owned() },
            RanBefore::Never => qymcad_settings::RanAs::Never,
        };
        let store = qymcad_settings::SettingsStore::open(qymcad_home::Home::under(home.path().to_path_buf())).store;
        let mut store = store;
        let _saved = store.remember(|machine| machine.ran_as = ran_as.clone());
        // started once, with no start before it on the home: a start before it would be the first of this build
        let machine = Machine { greeting: Greeting::FirstRun, ..Machine::of(home) };
        let mut driver = Driver::start(machine).unwrap_or_else(|error| panic!("the program starts: {error}"));
        driver.settle().expect("the program comes to rest");
        let opened = file_of(&driver);
        let nodes = driver.harness().read(|read| read.doc().timeline().order().len()).unwrap_or_default();
        let name = saved.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let said = driver.harness().say(
            &qymcad_phrase::Phrase::new(qymcad_phrase::key!("start-new-version-empty"))
                .with("name", qymcad_phrase::Arg::Text(name)),
        );
        let told = driver.harness().told().iter().any(|told| told.words == said);
        let home = driver.quit_keeping_home();
        if opened.is_some() || nodes != 0 {
            faults.push(format!("{before:?}: the first start opened {opened:?}, {nodes} nodes"));
        }
        if !told {
            faults.push(format!("{before:?}: the line of messages does not say {said:?}"));
        }
        let mut driver = again_on(home);
        driver.settle().expect("the program comes to rest");
        let reopened = file_of(&driver);
        driver.quit();
        if reopened.as_ref() != Some(&saved) {
            faults.push(format!("{before:?}: the start after it opened {reopened:?}, not the block"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
