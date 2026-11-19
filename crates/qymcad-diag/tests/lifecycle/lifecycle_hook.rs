//! The real panic hook, the cases `tests/lifecycle.rs` does not hold: the report it writes carries the whole block
//! (system, graphics), the place and a backtrace that is not empty, with the home folder masked out of every path of
//! it; a run that vanished is reported once, not again at every later clean start; and of two runs in one process
//! (the checks start a program per check side by side) a panic is reported by the run started on the thread that
//! panicked alone. Reported behaviour: a check that failed left a report in the homes of the programs running beside it,
//! and their window opened over the view the window of a crash, which took the next click.
//!
//! A module of `tests/lifecycle.rs` (`#[path = "lifecycle/lifecycle_hook.rs"] mod lifecycle_hook;`): the child runs
//! through that file's `child` and `root` and its `the_child_does_what_it_is_told`, not copies of them.

use qymcad_diag::CrashReport;
use qymcad_home::Home;

use super::{OTHER_HOME, child, root};

/// The home folder of whoever runs the checks, or none when the system names none or names the root.
fn home_folder() -> Option<String> {
    std::env::var("HOME").ok().filter(|home| home.len() > 1)
}

#[test]
fn a_panic_through_the_hook_writes_the_whole_block_and_a_real_backtrace_with_the_home_masked() {
    let root = root("panic-whole");
    assert!(!child("panic", &root), "the child did not panic");
    let home = Home::under(root);
    let reports = CrashReport::unseen(&home);
    assert_eq!(reports.len(), 1, "the hook wrote {} report(s)", reports.len());
    let text = std::fs::read_to_string(&reports[0].file).unwrap();
    let mut failures = Vec::new();
    let want = ["QymCAD ", "System: ", "Graphics: ", "Panic: a wall fell over", "At: ", "- op-extrude", "Backtrace:"];
    for needle in want {
        if !text.contains(needle) {
            failures.push(format!("missing {needle:?}"));
        }
    }
    let backtrace = text.split("Backtrace:\n").nth(1).unwrap_or_default();
    if backtrace.lines().filter(|line| !line.trim().is_empty()).count() < 2 {
        failures.push("the backtrace came out empty".to_owned());
    }
    // The backtrace names source files by absolute path, under the home folder when the checks run from there.
    if let Some(folder) = home_folder()
        && text.contains(&folder)
    {
        failures.push(format!("the home folder {folder} reached the report"));
    }
    assert!(failures.is_empty(), "{failures:#?}\n{text}");
}

#[test]
fn a_run_that_vanished_is_reported_once_and_not_again_at_later_clean_starts() {
    let root = root("vanish-twice");
    assert!(!child("vanish", &root));
    assert!(child("close", &root));
    assert!(child("close", &root));
    let home = Home::under(root);
    assert_eq!(CrashReport::unseen(&home).len(), 1, "a clean start after a reported one reported again");
}

#[test]
fn of_two_runs_in_one_process_a_panic_is_reported_by_the_run_of_the_thread_that_panicked_alone() {
    let root = root("two-runs");
    assert!(child("two", &root), "the child did not end well");
    let mut faults = Vec::new();
    let stayed = CrashReport::unseen(&Home::under(root.clone())).len();
    if stayed != 0 {
        faults.push(format!("the run that did not panic holds {stayed} report(s)"));
    }
    let fell = CrashReport::unseen(&Home::under(root.join(OTHER_HOME))).len();
    if fell != 1 {
        faults.push(format!("the run that panicked holds {fell} report(s), not one"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
