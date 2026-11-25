//! The check of updates as the copy of the program allows it: the copy started as a release, a release inside a
//! Flatpak, or a build of no release, and what of the check stands in each; a copy that cannot ask writes no time
//! of a check it never made.

use qymcad_harness::Driver;
use qymcad_home::Home;
use qymcad_phrase::key;

/// A copy of the program a check of the updates starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CopyKind {
    /// A release, installed plainly: it can ask.
    Release,
    /// A release inside a Flatpak: no network.
    FlatpakRelease,
    /// A build of no release: nothing to compare against.
    Unreleased,
}

/// The program started for `name` as `copy`, the check at start set to never by the settings file, so a release
/// started here never asks the network unasked.
pub(crate) fn started_as(name: &str, copy: CopyKind) -> Driver {
    let driver = started_with(name, copy, "(update: (every: never))");
    let every = driver.harness().settings().map(|settings| settings.update.every);
    assert_eq!(every, Some(qymcad_settings::UpdateEvery::Never), "GUARD: the settings file of the check is read");
    driver
}

/// The program started for `name` as `copy` on a home whose settings file holds `settings`, as written: the driver
/// writes no settings of its own into the home ([`qymcad_harness::KernelWorkers::AsFactory`]).
fn started_with(name: &str, copy: CopyKind, settings: &str) -> Driver {
    let home = qymcad_harness::CheckHome::under(std::path::Path::new(env!("CARGO_TARGET_TMPDIR")), name)
        .expect("a home of the check");
    let file = Home::under(home.path().to_path_buf()).settings_file();
    std::fs::create_dir_all(file.parent().expect("the settings file is in a folder")).expect("its folder");
    std::fs::write(&file, settings).expect("the settings file");
    let plain = qymcad_update::InstallFacts::of_this_process();
    let flatpak = qymcad_update::InstallFacts { sandbox: qymcad_update::Sandbox::Flatpak, ..plain.clone() };
    let release = Some("v0.1.1".to_owned());
    let copy = match copy {
        CopyKind::Release => qymcad_harness::ThisCopy { release, install: plain },
        CopyKind::FlatpakRelease => qymcad_harness::ThisCopy { release, install: flatpak },
        CopyKind::Unreleased => qymcad_harness::ThisCopy { release: None, install: plain },
    };
    let kernel = qymcad_harness::KernelWorkers::AsFactory;
    Driver::start(qymcad_harness::Machine { copy, kernel, ..qymcad_harness::Machine::of(home) })
        .unwrap_or_else(|error| panic!("the program starts: {error}"))
}

/// THE CHECK OF UPDATES STANDS ONLY WHERE IT CAN ASK, as released (`update_ui::available`): a release shows the row of
/// the settings and the item of the Help menu; inside a Flatpak, and in a build of no release, neither stands.
#[test]
fn the_check_of_updates_stands_only_in_a_copy_that_can_ask() {
    let mut faults = Vec::new();
    for copy in [CopyKind::Release, CopyKind::FlatpakRelease, CopyKind::Unreleased] {
        let mut driver = started_as(&format!("updates-{copy:?}"), copy);
        let offered = copy == CopyKind::Release;
        driver.settings_page(key!("settings-sec-system")).expect("the page of the system");
        let row = driver.say(key!("settings-updates"));
        if driver.widget(&row).is_some() != offered {
            faults.push(format!("{copy:?}: the row of the check stands {}", !offered));
        }
        driver.close_settings_if_open().expect("the settings closed");
        // the Help menu opened and looked at, not pressed: a release pressed would ask the network
        driver.menu(&[key!("menu-help")]).expect("the Help menu opens");
        let item = !driver.widgets(&driver.say(key!("help-check-updates"))).is_empty();
        driver.escape().expect("Esc closes the menu");
        if item != offered {
            faults.push(format!("{copy:?}: the item of the Help menu stands {item}"));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A COPY THAT CANNOT ASK WRITES NO TIME OF A CHECK: a release inside a Flatpak and a build of no release, started
/// with the check due at every start, leave the machine's last check unwritten, so a copy that can ask later on the
/// machine is not kept from it.
#[test]
fn a_copy_that_cannot_ask_writes_no_time_of_a_check() {
    let mut faults = Vec::new();
    for kind in [CopyKind::FlatpakRelease, CopyKind::Unreleased] {
        let driver = started_with("updates-unasked", kind, "(update: (every: r#at-start))");
        let every = driver.harness().settings().map(|settings| settings.update.every);
        let home = driver.quit_keeping_home();
        let store = qymcad_settings::SettingsStore::open(Home::under(home.path().to_path_buf())).store;
        let asked = store.machine().update_last_asked;
        if every != Some(qymcad_settings::UpdateEvery::AtStart) {
            faults.push(format!("{kind:?}: GUARD: the settings file asks at every start, read {every:?}"));
        }
        if asked != qymcad_settings::LastAsked::Never {
            faults.push(format!("{kind:?}: the machine's last check was written: {asked:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
