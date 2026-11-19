//! The lifecycle in a child process, since it installs process-wide hooks: a signal is a clean end, a panic
//! leaves its own report, a run killed without a word is reported at the next start, and a clean start after any of
//! them reports nothing more, and the journal of a run still going is neither reported nor taken away; and a run in
//! another process is told alive by its lock while it holds it - after it wrote its end or a caught panic too - and
//! over once its process exited or was killed.
//!
//! The test binary runs itself as the child with `QYMCAD_DIAG_CHILD` naming what the child does; the parent reads the
//! journal and the crash folder the child left.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::Duration;

use qymcad_diag::{
    BuildStamp, CrashReport, EndAsked, EndedBy, Journal, JournalEvent, Lifecycle, OperationName, RunJournals, RunLife,
};
use qymcad_home::{Home, RunId, UnixSecs};
use qymcad_threads::{ServiceEnd, ServiceName};

#[path = "lifecycle/lifecycle_hook.rs"]
mod lifecycle_hook;

const CHILD: &str = "QYMCAD_DIAG_CHILD";
const CHILD_HOME: &str = "QYMCAD_DIAG_CHILD_HOME";
/// The folder under the child's home where the child of `two` homes its second lifecycle.
const OTHER_HOME: &str = "other";

fn root(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("qymcad-checks")
        .join(format!("lifecycle-{name}-{}", std::process::id()));
    let _fresh = std::fs::remove_dir_all(&root);
    root
}

/// Run this test binary as a child doing `what` in `home`; whether it exited well.
fn child(what: &str, home: &Path) -> bool {
    Command::new(std::env::current_exe().unwrap())
        .args(["the_child_does_what_it_is_told", "--exact", "--test-threads=1"])
        .env(CHILD, what)
        .env(CHILD_HOME, home)
        .status()
        .unwrap()
        .success()
}

/// What a holding child prints before the name of its run, after it wrote its end, and after a panic on a thread of
/// its own was caught.
const RUN_LINE: &str = "qymcad-run=";
const ENDED_LINE: &str = "qymcad-ended";
const CAUGHT_LINE: &str = "qymcad-caught";

/// A child that started and holds its run until told: its pipes and the name of its run.
struct Holding {
    process: Child,
    tell: ChildStdin,
    hear: BufReader<ChildStdout>,
    run: String,
}

/// What follows `prefix` in the next line of the child's that holds it, past the lines of the test harness (which
/// prints the test's name on the same line, before it); none when the child ended.
fn line_after(hear: &mut BufReader<ChildStdout>, prefix: &str) -> Option<String> {
    let mut line = String::new();
    loop {
        line.clear();
        if hear.read_line(&mut line).ok()? == 0 {
            return None;
        }
        if let Some((_, rest)) = line.trim_end().split_once(prefix) {
            return Some(rest.to_owned());
        }
    }
}

/// Start a child that holds its run in `home` until its input says otherwise.
fn holding(home: &Path) -> Holding {
    let mut process = Command::new(std::env::current_exe().unwrap())
        .args(["the_child_does_what_it_is_told", "--exact", "--test-threads=1", "--nocapture"])
        .env(CHILD, "hold")
        .env(CHILD_HOME, home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let tell = process.stdin.take().unwrap();
    let mut hear = BufReader::new(process.stdout.take().unwrap());
    let run = line_after(&mut hear, RUN_LINE).expect("the child named its run");
    Holding { process, tell, hear, run }
}

/// The child's side of "hold": name the run, then on each line in, `end` writes the end and says so, `panic` panics
/// in a service thread, which catches it as every thread of the program does, and says so; the end of the input exits without a word
/// more.
fn hold(lifecycle: Lifecycle, run: &RunId) {
    let mut out = std::io::stdout();
    out.write_all(format!("{RUN_LINE}{}\n", run.as_str()).as_bytes()).unwrap();
    out.flush().unwrap();
    let mut lifecycle = Some(lifecycle);
    for line in std::io::stdin().lock().lines() {
        let said = match line.unwrap().as_str() {
            "end" => {
                if let Some(going) = lifecycle.take() {
                    going.end(EndedBy::Closed);
                }
                ENDED_LINE
            }
            "panic" => {
                let job = qymcad_threads::service(ServiceName::new("job"), |_stop| panic!("a job fell over")).unwrap();
                assert_eq!(job.stop_and_join(Duration::from_secs(10)), ServiceEnd::Unwound, "the job did not panic");
                CAUGHT_LINE
            }
            _ => continue,
        };
        out.write_all(format!("{said}\n").as_bytes()).unwrap();
        out.flush().unwrap();
    }
    std::process::exit(0);
}

/// The child's side. In the parent run (no variable set) it does nothing.
#[test]
fn the_child_does_what_it_is_told() {
    let Ok(what) = std::env::var(CHILD) else { return };
    let Ok(home) = std::env::var(CHILD_HOME) else { return };
    let home = PathBuf::from(home);
    let started = Lifecycle::start(&Home::under(home.clone()), BuildStamp::of_this_build());
    let run = started.run;
    let lifecycle = started.lifecycle;
    lifecycle.note(&JournalEvent::Operation { name: OperationName("op-extrude".to_owned()) });
    match what.as_str() {
        signal if signal.starts_with("signal-") => {
            let pid = std::process::id().to_string();
            let name = format!("-{}", &signal["signal-".len()..]);
            assert!(Command::new("kill").args([name.as_str(), &pid]).status().unwrap().success());
            while lifecycle.end_asked() == EndAsked::No {
                std::thread::yield_now();
            }
            lifecycle.end(EndedBy::Signal);
        }
        "panic" => panic!("a wall fell over"),
        "two" => {
            // a second lifecycle of the same process, started on a thread of its own that then panics
            let other = Home::under(home.join(OTHER_HOME));
            let job = qymcad_threads::service(ServiceName::new("other"), move |_stop| {
                let _other = Lifecycle::start(&other, BuildStamp::of_this_build());
                panic!("the other run fell over")
            })
            .unwrap();
            assert_eq!(job.stop_and_join(Duration::from_secs(10)), ServiceEnd::Unwound, "the other run did not panic");
            lifecycle.end(EndedBy::Closed);
        }
        "vanish" => std::process::exit(3),
        "hold" => hold(lifecycle, &run),
        _ => lifecycle.end(EndedBy::Closed),
    }
}

#[cfg(unix)]
fn ended(events: &[JournalEvent]) -> Vec<EndedBy> {
    events.iter().filter_map(JournalEvent::ending).collect()
}

/// The signals a system sends to ask a process to end: a shutdown (TERM), Ctrl+C in a terminal (INT), a logout or a
/// closed terminal (HUP).
#[cfg(unix)]
const ASKED_ENDS: [&str; 3] = ["TERM", "INT", "HUP"];

#[cfg(unix)]
#[test]
fn every_asked_end_is_a_clean_end_and_the_next_start_reports_nothing() {
    for signal in ASKED_ENDS {
        let root = root(&format!("signal-{signal}"));
        assert!(child(&format!("signal-{signal}"), &root), "{signal}: the child did not end well");
        let home = Home::under(root.clone());
        assert_eq!(ended(&Journal::previous(&home)), vec![EndedBy::Signal], "{signal}: not one end of a signal");
        assert!(child("close", &root));
        assert!(CrashReport::unseen(&home).is_empty(), "{signal}: an asked end was reported as a crash");
    }
}

#[test]
fn a_panic_leaves_its_report_and_no_second_one() {
    let root = root("panic");
    assert!(!child("panic", &root), "the child did not panic");
    let home = Home::under(root.clone());
    let events = Journal::previous(&home);
    let Some(JournalEvent::Panicked { report: Some(file) }) = events.last() else {
        panic!("the journal does not end with the panic: {events:?}");
    };
    let text = std::fs::read_to_string(file).unwrap();
    assert!(text.contains("a wall fell over") && text.contains("- op-extrude"), "{text}");
    assert!(child("close", &root));
    assert_eq!(CrashReport::unseen(&home).len(), 1, "the panic was reported twice");
}

#[test]
fn a_run_that_vanished_is_reported_at_the_next_start() {
    let root = root("vanish");
    assert!(!child("vanish", &root));
    assert!(child("close", &root));
    let home = Home::under(root);
    let reports = CrashReport::unseen(&home);
    assert_eq!(reports.len(), 1, "a run that vanished left no report");
    let text = std::fs::read_to_string(&reports[0].file).unwrap();
    assert!(text.contains("Stopped without a word") && text.contains("operation: op-extrude"), "{text}");
}

#[test]
fn a_start_leaves_alone_the_journal_of_a_run_still_going() {
    let root = root("going");
    let home = Home::under(root.clone());
    let going = RunId::of_this_process(UnixSecs(1));
    let journal = Journal::begin(&home, &going, BuildStamp::of_this_build()).unwrap();
    assert_eq!(RunJournals::of(&home).life(going.as_str()), RunLife::Alive, "the run holding its journal");
    assert!(child("close", &root));
    assert!(CrashReport::unseen(&home).is_empty(), "a run still going was reported as one that stopped");
    assert!(journal.path().is_file(), "the journal of a run still going was taken away from it");
    assert!(
        Journal::previous(&home).iter().any(|e| e.ending() == Some(EndedBy::Closed)),
        "the child is the run before"
    );
}

/// How a holding child is left before its run is asked about.
#[derive(Clone, Copy, Debug)]
enum ChildLeft {
    /// Still holding its run.
    Holding,
    /// It wrote its end and still runs: a process on its way out.
    EndedStillRunning,
    /// A panic on a thread of its own was caught and written, and it still runs.
    PanickedStillRunning,
    /// It wrote its end and exited.
    EndedAndExited,
    /// Killed by the system: no end, and the lock let go by the system.
    Killed,
}

/// A way a child is left and the life another process must find its run in.
#[derive(Clone, Copy)]
struct ChildRow {
    left: ChildLeft,
    life: RunLife,
}

impl Holding {
    /// Tell the child to write its end, and wait until it has.
    fn end(&mut self) {
        self.tell.write_all(b"end\n").unwrap();
        self.tell.flush().unwrap();
        assert!(line_after(&mut self.hear, ENDED_LINE).is_some(), "the child wrote no end");
    }

    /// Tell the child to panic on a thread of its own and catch it, and wait until it has.
    fn panic_caught(&mut self) {
        self.tell.write_all(b"panic\n").unwrap();
        self.tell.flush().unwrap();
        assert!(line_after(&mut self.hear, CAUGHT_LINE).is_some(), "the child caught no panic");
    }

    /// Close the child's input and wait for it to exit.
    fn finish(self) {
        let Holding { mut process, tell, .. } = self;
        drop(tell);
        let _status = process.wait().unwrap();
    }
}

#[test]
fn a_run_in_another_process_is_alive_by_its_lock_until_it_ends_or_is_killed() {
    let root = root("two-processes");
    let home = Home::under(root.clone());
    let rows = [
        ChildRow { left: ChildLeft::Holding, life: RunLife::Alive },
        ChildRow { left: ChildLeft::EndedStillRunning, life: RunLife::Alive },
        ChildRow { left: ChildLeft::PanickedStillRunning, life: RunLife::Alive },
        ChildRow { left: ChildLeft::EndedAndExited, life: RunLife::Over },
        ChildRow { left: ChildLeft::Killed, life: RunLife::Over },
    ];
    let mut wrong = Vec::new();
    for row in rows {
        let mut child = holding(&root);
        let run = child.run.clone();
        assert_eq!(RunJournals::of(&home).life(&run), RunLife::Alive, "{:?}: a child just started", row.left);
        let still = match row.left {
            ChildLeft::Holding => Some(child),
            ChildLeft::EndedStillRunning => {
                child.end();
                Some(child)
            }
            ChildLeft::PanickedStillRunning => {
                child.panic_caught();
                Some(child)
            }
            ChildLeft::EndedAndExited => {
                child.end();
                child.finish();
                None
            }
            ChildLeft::Killed => {
                child.process.kill().unwrap();
                child.finish();
                None
            }
        };
        if RunJournals::of(&home).life(&run) != row.life {
            wrong.push(row.left);
        }
        if let Some(mut child) = still {
            if matches!(row.left, ChildLeft::Holding | ChildLeft::PanickedStillRunning) {
                child.end();
            }
            child.finish();
        }
    }
    assert!(wrong.is_empty(), "told wrong: {wrong:?}");
    assert!(child("close", &root));
    let silent = CrashReport::unseen(&home)
        .iter()
        .filter(|report| std::fs::read_to_string(&report.file).unwrap().contains("Stopped without a word"))
        .count();
    assert_eq!(silent, 1, "the killed run, and only it, stopped without a word");
}

/// What a lock file of the folder of journals is left as before a start.
#[derive(Clone, Copy, Debug)]
enum LockLeft {
    /// Its run holds it and its journal.
    HeldWithItsJournal,
    /// Its run wrote its end and let go of both.
    FreeWithAnEndedJournal,
    /// Its run let go of both without an end, as a dead process does.
    FreeWithAJournalWithoutAnEnd,
    /// Made and held, the journal not begun yet: a run between its lock and its journal.
    HeldAlone,
    /// Made and not held yet: a run between making its lock file and locking it.
    FreeAlone,
    /// The run's journal could not be made (a folder stands in its place).
    JournalRefused,
}

/// Whether a file is there after the start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum There {
    Yes,
    No,
}

/// A way a lock file is left, and whether the lock file and the journal are there after a start.
#[derive(Clone, Copy)]
struct LockRow {
    left: LockLeft,
    lock: There,
    journal: There,
}

/// Reported behaviour: a start that removed every free lock file with no journal beside it removed the one a run had
/// just made and not yet locked; that run then held a lock no start could find and was taken as over while it went.
/// A start removes a lock file only with the journal of a run that is over; a journal that cannot be made takes its
/// lock file away itself.
#[test]
fn a_start_removes_a_lock_file_only_with_the_journal_of_a_run_that_is_over() {
    let root = root("lock-files");
    let home = Home::under(root.clone());
    let folder = Journal::folder_in(&home);
    std::fs::create_dir_all(&folder).unwrap();
    let rows = [
        LockRow { left: LockLeft::HeldWithItsJournal, lock: There::Yes, journal: There::Yes },
        LockRow { left: LockLeft::FreeWithAnEndedJournal, lock: There::No, journal: There::No },
        LockRow { left: LockLeft::FreeWithAJournalWithoutAnEnd, lock: There::No, journal: There::No },
        LockRow { left: LockLeft::HeldAlone, lock: There::Yes, journal: There::No },
        LockRow { left: LockLeft::FreeAlone, lock: There::Yes, journal: There::No },
        LockRow { left: LockLeft::JournalRefused, lock: There::No, journal: There::Yes },
    ];
    let mut held_journals = Vec::new();
    let mut held_locks = Vec::new();
    let mut runs = Vec::new();
    for (n, row) in (1u64..).zip(rows) {
        let run = RunId::of_this_process(UnixSecs(n));
        let lock = folder.join(format!("{}.lock", run.as_str()));
        match row.left {
            LockLeft::HeldWithItsJournal => {
                held_journals.push(Journal::begin(&home, &run, BuildStamp::of_this_build()).unwrap());
            }
            LockLeft::FreeWithAnEndedJournal => {
                let mut journal = Journal::begin(&home, &run, BuildStamp::of_this_build()).unwrap();
                journal.note(&JournalEvent::Ended { how: EndedBy::Closed }).unwrap();
            }
            LockLeft::FreeWithAJournalWithoutAnEnd => {
                let _journal = Journal::begin(&home, &run, BuildStamp::of_this_build()).unwrap();
            }
            LockLeft::HeldAlone => {
                let file = std::fs::File::create(&lock).unwrap();
                file.try_lock().unwrap();
                held_locks.push(file);
            }
            LockLeft::FreeAlone => std::fs::write(&lock, "").unwrap(),
            LockLeft::JournalRefused => {
                std::fs::create_dir_all(Journal::path_of(&home, &run)).unwrap();
                assert!(Journal::begin(&home, &run, BuildStamp::of_this_build()).is_err(), "a folder took a journal");
            }
        }
        runs.push(run);
    }
    assert!(child("close", &root));
    let there = |path: &Path| if path.exists() { There::Yes } else { There::No };
    let wrong: Vec<String> = rows
        .iter()
        .zip(&runs)
        .filter_map(|(row, run)| {
            let lock = there(&folder.join(format!("{}.lock", run.as_str())));
            let journal = there(&Journal::path_of(&home, run));
            (lock != row.lock || journal != row.journal)
                .then(|| format!("{:?}: lock {lock:?}, journal {journal:?}", row.left))
        })
        .collect();
    assert!(wrong.is_empty(), "left wrong: {wrong:?}");
    drop(held_journals);
    drop(held_locks);
}
