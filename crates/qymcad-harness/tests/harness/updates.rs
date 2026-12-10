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
    let plain = qymcad_update::InstallFacts::of_this_process();
    let flatpak = qymcad_update::InstallFacts { sandbox: qymcad_update::Sandbox::Flatpak, ..plain.clone() };
    let release = Some("v0.1.1".to_owned());
    let copy = match copy {
        CopyKind::Release => qymcad_harness::ThisCopy { release, install: plain, answers: unreached() },
        CopyKind::FlatpakRelease => qymcad_harness::ThisCopy { release, install: flatpak, answers: unreached() },
        CopyKind::Unreleased => qymcad_harness::ThisCopy { release: None, install: plain, answers: unreached() },
    };
    started_copy(name, copy, settings)
}

/// The program started for `name` as the copy `copy` on a home whose settings file holds `settings`, as written.
fn started_copy(name: &str, copy: qymcad_harness::ThisCopy, settings: &str) -> Driver {
    let home = qymcad_harness::CheckHome::under(std::path::Path::new(env!("CARGO_TARGET_TMPDIR")), name)
        .expect("a home of the check");
    let file = Home::under(home.path().to_path_buf()).settings_file();
    std::fs::create_dir_all(file.parent().expect("the settings file is in a folder")).expect("its folder");
    std::fs::write(&file, settings).expect("the settings file");
    let kernel = qymcad_harness::KernelWorkers::AsFactory;
    Driver::start(qymcad_harness::Machine { copy, kernel, ..qymcad_harness::Machine::of(home) })
        .unwrap_or_else(|error| panic!("the program starts: {error}"))
}

/// What a copy started by these checks is answered: the site never reached, so none of them asks the network.
fn unreached() -> qymcad_harness::AnswerFrom {
    qymcad_harness::AnswerFrom::Given(qymcad_update::GivenAnswer {
        body: Err(qymcad_update::FetchFailure::Unreachable),
    })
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

/// The release the copies of the checks of the window call themselves, dated as every release is.
const OURS: &str = "v0.2.0-dev.20261210";

/// The newer release the site answers in the checks of the window.
const NEWER: &str = "v0.2.1-dev.20270110";

/// A release installed plainly, started for `name` with the check at every start, every ask answered `body` - the
/// record of the site or why the ask got nowhere - and not by the network.
fn started_answering(name: &str, body: Result<String, qymcad_update::FetchFailure>) -> Driver {
    let answers = qymcad_harness::AnswerFrom::Given(qymcad_update::GivenAnswer { body });
    let copy = qymcad_harness::ThisCopy {
        release: Some(OURS.to_owned()),
        install: qymcad_update::InstallFacts::of_this_process(),
        answers,
    };
    started_copy(name, copy, "(update: (every: r#at-start))")
}

/// The record of the site naming the newer release, with its page, its date and its notes.
fn newer_record() -> String {
    let page = format!("https://example.invalid/releases/{NEWER}");
    let fields = r#""published":"2027-01-10","notes":"The notes of the release""#;
    format!(r#"{{"latest":"{NEWER}","url":"{page}",{fields}}}"#)
}

/// Frames until a widget shows `words`, at most a second of frames; whether one does.
fn shown_within(driver: &mut Driver, words: &str) -> bool {
    let mut seen = false;
    driver.frames_seen(60, |driver| seen = seen || driver.widget(words).is_some());
    seen || driver.widget(words).is_some()
}

/// A NEWER VERSION FOUND STANDS ON THE LINE AND OPENS ITS WINDOW: a release started with the check at every start, the
/// site answering a newer release - the line of messages shows "A new version is available" and the version; pressed,
/// the window of updates opens with this version, the newer one, its date, its notes and the button of its page.
/// Reported behaviour: a check the program made had no window to tell what it found.
#[test]
fn a_newer_version_found_stands_on_the_line_and_opens_its_window() {
    let mut driver = started_answering("updates-found", Ok(newer_record()));
    let badge = format!("{} {NEWER}", driver.say(key!("update-found")));
    assert!(shown_within(&mut driver, &badge), "the line shows {badge:?}");
    driver.press_words(&badge).expect("the badge pressed");
    driver.settle().expect("settled");
    let mut faults = Vec::new();
    let page = driver.say(key!("update-open-page"));
    for words in [OURS, NEWER, "2027-01-10", "The notes of the release", page.as_str()] {
        if driver.widget(words).is_none() {
            faults.push(format!("the window shows no {words:?}"));
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// What the site answers a check asked by hand, and what the window of updates says to it.
#[derive(Clone, Copy, Debug)]
enum Answered {
    /// The site is not reached.
    Unreachable,
    /// The site answers what is no record of ours.
    NotOurs,
    /// The site names the release this copy is.
    Same,
}

/// A CHECK BY HAND THAT GOT NOWHERE IS NEVER SAID AS NO UPDATES: a release, the check pressed in the Help menu, the
/// site not reached or answering what is no record of ours - the window says the site was not reached and never "No
/// updates found"; the site naming this very release - "No updates found", and nothing of a site not reached. Reported
/// behaviour: a person on an old version read a failed check as good news.
#[test]
fn a_check_by_hand_that_got_nowhere_is_never_said_as_no_updates() {
    let mut faults = Vec::new();
    for answered in [Answered::Unreachable, Answered::NotOurs, Answered::Same] {
        let body = match answered {
            Answered::Unreachable => Err(qymcad_update::FetchFailure::Unreachable),
            Answered::NotOurs => Ok("<html>not a record</html>".to_owned()),
            Answered::Same => Ok(format!(r#"{{"latest":"{OURS}","url":"https://example.invalid/releases/{OURS}"}}"#)),
        };
        let mut driver = started_answering(&format!("updates-{answered:?}"), body);
        driver.settle().expect("settled");
        driver.menu(&[key!("menu-help"), key!("help-check-updates")]).expect("the check pressed in the Help menu");
        let none = driver.say(key!("update-none"));
        let unreached = driver.say(key!("update-unreachable"));
        let wanted = match answered {
            Answered::Unreachable | Answered::NotOurs => &unreached,
            Answered::Same => &none,
        };
        let not_wanted = if wanted == &none { &unreached } else { &none };
        if !shown_within(&mut driver, wanted) {
            faults.push(format!("{answered:?}: nothing says {wanted:?}"));
        }
        if driver.widget(not_wanted).is_some() {
            faults.push(format!("{answered:?}: {not_wanted:?} is said"));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
