//! The window that says the last run ended in an error, over every count of reports a home can hold, said once
//! whichever way it is closed. A binary of its own: the hook a program installs for its panics is the process's, and a
//! check failing beside it in one process would write its panic into this check's home.

use std::path::Path;

use qymcad_diag::{BuildStamp, CrashCause, CrashReport, EndedBy, Lifecycle};
use qymcad_harness::{CheckHome, Driver, Greeting, Machine};
use qymcad_home::Home;
use qymcad_phrase::key;

/// A home of a check holding `count` reports of starts that failed, each written by the door a failed start ends by.
fn home_with_reports(name: &str, count: usize) -> CheckHome {
    let home = CheckHome::under(Path::new(env!("CARGO_TARGET_TMPDIR")), name).expect("a home of the check");
    for _ in 0..count {
        let started = Lifecycle::start(&Home::under(home.path().to_path_buf()), BuildStamp::of_this_build());
        let reason = "no graphics adapter this window can draw on".to_owned();
        let _written = started.lifecycle.report(CrashCause::FailedStart { reason }).expect("the report is written");
        started.lifecycle.end(EndedBy::FailedStart);
    }
    home
}

/// How the person closes the window of the crashes.
#[derive(Clone, Copy, Debug)]
enum Closing {
    /// Its Close button.
    CloseButton,
    /// The cross of its title.
    Cross,
}

/// The window titled `title` closed by the cross of its title: the button standing rightmost on its top line.
fn cross(driver: &mut Driver, title: &str) {
    let shown = driver.window(title).unwrap_or_else(|| panic!("the window {title:?} is open"));
    let top = egui::Rect::from_min_max(shown.min, egui::pos2(shown.max.x, shown.min.y + 30.0));
    let at = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.role == "Button")
        .filter_map(|node| node.bounds)
        .filter(|rect| top.contains(rect.center()))
        .max_by(|a, b| a.right().total_cmp(&b.right()))
        .unwrap_or_else(|| panic!("the window {title:?} has a cross"));
    driver.click(at.center()).expect("the cross is pressed");
}

/// THE LAST RUN ENDED IN AN ERROR, said once for all the reports waiting: none waiting, no window; one or several, one
/// window naming every file. Only closing it marks them seen, by Close or by the cross: a run that ended with the
/// window still open (the run before the check's) has not shown them, and this start says them again.
#[test]
fn the_reports_waiting_are_said_in_one_window_until_it_is_closed() {
    for count in [0, 1, 3] {
        for greeting in [Greeting::FirstRun, Greeting::RunBefore] {
            for closing in [Closing::CloseButton, Closing::Cross] {
                let name = format!("crash-notice-{count}-{greeting:?}-{closing:?}");
                let home = home_with_reports(&name, count);
                let path = home.path().to_path_buf();
                let mut machine = Machine::of(home);
                machine.greeting = greeting;
                let mut driver = Driver::start(machine).expect("the program starts");
                let title = driver.say(key!("crash-title"));
                let case = format!("{count} report(s), {greeting:?}, {closing:?}");
                assert_eq!(driver.window(&title).is_some(), count > 0, "{case}: the window of the crash");
                let unseen = CrashReport::unseen(&Home::under(path.clone()));
                assert_eq!(unseen.len(), count, "{case}: marked seen before the window was closed: {unseen:?}");
                if count > 0 {
                    let files = driver
                        .harness()
                        .seen()
                        .nodes
                        .iter()
                        .filter(|node| node.role == "Label")
                        .filter_map(|node| node.value.as_deref())
                        .filter(|words| words.contains("crash_"))
                        .count();
                    assert_eq!(files, count, "{case}: the window names every report waiting");
                    match closing {
                        Closing::CloseButton => driver.press(key!("close")).expect("the window has Close"),
                        Closing::Cross => cross(&mut driver, &title),
                    }
                    assert!(driver.window(&title).is_none(), "{case}: closing closes the window");
                }
                let unseen = CrashReport::unseen(&Home::under(path.clone()));
                assert!(unseen.is_empty(), "{case}: still unseen after the window was closed: {unseen:?}");
                driver.quit();
            }
        }
    }
}
