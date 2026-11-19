//! The journal on disk: each run's own file, its first line naming the process; events round trip, a torn last line
//! is skipped, a long session is started over with its head; a run is alive exactly while its lock is held, whatever
//! its journal holds; and the frame and surface counters write only the lines they promise.

use std::path::PathBuf;

use qymcad_diag::{
    BuildStamp, DREW_A_WHILE_FRAMES, EndedBy, FrameMeter, JOURNAL_LIMIT, Journal, JournalEvent, OperationName,
    ProcessMark, RunJournals, RunLife, StepWhy, SurfaceTally,
};
use qymcad_home::{Home, RunId, UnixSecs};
use qymcad_settings::GraphicsStep;

/// A home of its own under the target folder, never `/tmp` and never a fixed shared name.
fn home(name: &str) -> Home {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("qymcad-checks")
        .join(format!("diag-{name}-{}", std::process::id()));
    let _fresh = std::fs::remove_dir_all(&root);
    Home::under(root)
}

/// A run of this process numbered `n`.
fn run(n: u64) -> RunId {
    RunId::of_this_process(UnixSecs(n))
}

#[test]
fn a_journal_names_its_process_first_and_reads_back_every_event_it_wrote() {
    let home = home("round-trip");
    let events = vec![
        JournalEvent::StepTaken { step: GraphicsStep::NoAntialiasing, why: StepWhy::DiedDrawing, avoid: None },
        JournalEvent::FirstFrame,
        JournalEvent::Operation { name: OperationName("op-extrude".to_owned()) },
        JournalEvent::Document { path: Some(PathBuf::from("/p/a.qcad")), autosave: None },
        JournalEvent::Ended { how: EndedBy::Signal },
    ];
    let mut journal = Journal::begin(&home, &run(1), BuildStamp::of_this_build()).unwrap();
    for event in &events {
        journal.note(event).unwrap();
    }
    assert_eq!(journal.path(), Journal::path_of(&home, &run(1)), "the journal is named after its run");
    let back = Journal::read(journal.path());
    let Some(JournalEvent::Started { process, .. }) = back.first() else { panic!("no start first: {back:?}") };
    assert_eq!(*process, ProcessMark::of_this_process(), "the first line names this process");
    assert_eq!(back[1..], events[..]);
}

#[test]
fn a_torn_last_line_is_skipped_and_the_rest_is_kept() {
    let home = home("torn");
    let mut journal = Journal::begin(&home, &run(1), BuildStamp::of_this_build()).unwrap();
    journal.note(&JournalEvent::FirstFrame).unwrap();
    let path = journal.path().to_path_buf();
    drop(journal);
    let mut text = std::fs::read_to_string(&path).unwrap();
    text.push_str("Operation(name: \"op-fil");
    std::fs::write(&path, text).unwrap();
    let back = Journal::read(&path);
    assert_eq!(back.len(), 2, "the start and the frame, the torn line skipped: {back:?}");
    assert_eq!(back[1], JournalEvent::FirstFrame);
}

#[test]
fn a_long_session_starts_the_journal_over_and_keeps_its_head() {
    let home = home("rotate");
    let mut journal = Journal::begin(&home, &run(1), BuildStamp::of_this_build()).unwrap();
    let head = vec![
        JournalEvent::StepTaken { step: GraphicsStep::OtherBackend, why: StepWhy::DiedDrawing, avoid: None },
        JournalEvent::FirstFrame,
    ];
    for event in &head {
        journal.note(event).unwrap();
    }
    let operation = JournalEvent::Operation { name: OperationName("op-a-rather-long-operation-name".to_owned()) };
    let mut noted = 0u64;
    while noted < 2 * JOURNAL_LIMIT {
        journal.note(&operation).unwrap();
        noted += 64;
    }
    assert!(journal.written() <= JOURNAL_LIMIT, "the journal grew past its limit");
    let back = Journal::read(journal.path());
    assert!(matches!(back.first(), Some(JournalEvent::Started { .. })), "the start was lost when it started over");
    assert_eq!(back[1..=head.len()], head[..], "the head was lost when the journal started over");
    assert!(back.len() > head.len() + 1, "the events after the start over were lost");
}

/// What a journal is left holding: the events its run wrote after its start, or a text written over the whole file.
enum Written {
    /// These events, after the start line.
    Events(Vec<JournalEvent>),
    /// This text in place of everything: an empty file, a file torn before its first line ends.
    Text(&'static str),
}

/// One kind of journal a start can find.
struct JournalRow {
    what: &'static str,
    written: Written,
}

/// Every kind of journal a start can find: every way a run ends, a panic its process went on after, and every way it
/// holds no end.
fn journal_rows() -> Vec<JournalRow> {
    let mut rows = vec![
        JournalRow { what: "an empty journal", written: Written::Text("") },
        JournalRow { what: "a journal torn before its start", written: Written::Text("Started(at: 18") },
        JournalRow { what: "a start", written: Written::Events(Vec::new()) },
        JournalRow {
            what: "an unlocked run",
            written: Written::Events(vec![JournalEvent::Unlocked, JournalEvent::FirstFrame]),
        },
        JournalRow {
            what: "a panic, caught on a thread of its own or not",
            written: Written::Events(vec![JournalEvent::FirstFrame, JournalEvent::Panicked { report: None }]),
        },
        JournalRow {
            what: "the window never opened",
            written: Written::Events(vec![JournalEvent::FailedStart { reason: "no display".to_owned() }]),
        },
    ];
    for how in [EndedBy::Closed, EndedBy::Signal, EndedBy::Panic, EndedBy::FailedStart] {
        rows.push(JournalRow {
            what: "an end",
            written: Written::Events(vec![JournalEvent::FirstFrame, JournalEvent::Ended { how }]),
        });
    }
    rows
}

/// Whether the run of a journal still holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Holds {
    /// The journal is open: the run's lock is held.
    Open,
    /// The journal was let go, as the system does when the process ends.
    LetGo,
}

/// Reported behaviour: a panic caught on a worker thread wrote its line into the journal of a window that went on,
/// and another window took that run as over, took its journal away and offered back its autosave. The lock alone
/// tells: whatever the journal holds, a run is alive exactly while its lock is held.
#[test]
fn a_run_is_alive_exactly_while_its_lock_is_held_whatever_its_journal_holds() {
    let home = home("life");
    let runs = RunJournals::of(&home);
    let mut held = Vec::new();
    let mut wrong = Vec::new();
    let mut n = 0u64;
    for row in journal_rows() {
        for holds in [Holds::Open, Holds::LetGo] {
            n += 1;
            let mut journal = Journal::begin(&home, &run(n), BuildStamp::of_this_build()).unwrap();
            match &row.written {
                Written::Events(events) => {
                    for event in events {
                        journal.note(event).unwrap();
                    }
                }
                Written::Text(text) => std::fs::write(journal.path(), text).unwrap(),
            }
            let want = match holds {
                Holds::Open => {
                    held.push(journal);
                    RunLife::Alive
                }
                Holds::LetGo => {
                    drop(journal);
                    RunLife::Over
                }
            };
            let life = runs.life(run(n).as_str());
            if life != want {
                wrong.push(format!("{} with the journal {holds:?}: {life:?}", row.what));
            }
        }
    }
    assert!(wrong.is_empty(), "told wrong: {wrong:?}");
    drop(held);
}

/// A state a run of this process is left in, as a second handle finds it.
#[derive(Clone, Copy, Debug)]
enum LeftAs {
    /// Its journal is open and its lock held.
    Holding,
    /// It wrote its end; its journal is still open and its lock held: a process on its way out.
    EndedStillOpen,
    /// A panic was written; its journal is still open and its lock held: a panic caught on a worker thread.
    PanickedStillOpen,
    /// It wrote its end and let go of its journal.
    EndedAndClosed,
    /// It let go of its journal without an end: what the system does when the process dies.
    DroppedWithoutAnEnd,
    /// It never began a journal.
    NoJournal,
}

/// A state and the life a second handle must find it in.
#[derive(Clone, Copy)]
struct StateRow {
    left: LeftAs,
    life: RunLife,
}

/// The operation a run numbered `n` writes, so its journal is told from the others.
fn operation_of(n: u64) -> JournalEvent {
    JournalEvent::Operation { name: OperationName(format!("op-run-{n}")) }
}

#[test]
fn the_journals_tell_every_state_of_a_run_through_a_second_handle_and_the_run_before_is_one_over() {
    let home = home("runs");
    let rows = [
        StateRow { left: LeftAs::Holding, life: RunLife::Alive },
        StateRow { left: LeftAs::EndedStillOpen, life: RunLife::Alive },
        StateRow { left: LeftAs::PanickedStillOpen, life: RunLife::Alive },
        StateRow { left: LeftAs::EndedAndClosed, life: RunLife::Over },
        StateRow { left: LeftAs::DroppedWithoutAnEnd, life: RunLife::Over },
        StateRow { left: LeftAs::NoJournal, life: RunLife::Over },
    ];
    let mut held = Vec::new();
    for (n, row) in (1u64..).zip(rows) {
        if matches!(row.left, LeftAs::NoJournal) {
            continue;
        }
        let mut journal = Journal::begin(&home, &run(n), BuildStamp::of_this_build()).unwrap();
        journal.note(&operation_of(n)).unwrap();
        match row.left {
            LeftAs::Holding => held.push(journal),
            LeftAs::EndedStillOpen => {
                journal.note(&JournalEvent::Ended { how: EndedBy::Closed }).unwrap();
                held.push(journal);
            }
            LeftAs::PanickedStillOpen => {
                journal.note(&JournalEvent::Panicked { report: None }).unwrap();
                held.push(journal);
            }
            LeftAs::EndedAndClosed => journal.note(&JournalEvent::Ended { how: EndedBy::Closed }).unwrap(),
            LeftAs::DroppedWithoutAnEnd | LeftAs::NoJournal => {}
        }
    }
    let runs = RunJournals::of(&home);
    let wrong: Vec<String> = (1u64..)
        .zip(rows)
        .filter(|(n, row)| runs.life(run(*n).as_str()) != row.life)
        .map(|(_, row)| format!("{:?} not {:?}", row.left, row.life))
        .collect();
    assert!(wrong.is_empty(), "told wrong: {wrong:?}");
    assert_eq!(runs.life("../journals/x"), RunLife::Over, "a name that leaves the folder names no run");
    let previous = Journal::previous(&home);
    assert_eq!(previous.last(), Some(&operation_of(5)), "the run before is the last one over, not the one going");
    drop(held);
    let after: Vec<RunLife> = (1..=5).map(|n| runs.life(run(n).as_str())).collect();
    assert_eq!(after, vec![RunLife::Over; 5], "a journal let go lets its lock go");
}

#[test]
fn the_frame_meter_writes_the_first_frame_and_ten_seconds() {
    let mut meter = FrameMeter::default();
    let mut written = Vec::new();
    for _ in 0..2 * DREW_A_WHILE_FRAMES {
        written.extend(meter.tick());
    }
    assert_eq!(written, vec![JournalEvent::FirstFrame, JournalEvent::DrewAWhile { frames: DREW_A_WHILE_FRAMES }]);
}

#[test]
fn a_failed_frame_is_written_first_and_every_hundredth() {
    let mut tally = SurfaceTally::default();
    let mut counts = Vec::new();
    for _ in 0..250 {
        if let Some(JournalEvent::SurfaceFailed { count, .. }) = tally.seen("Timeout") {
            counts.push(count);
        }
    }
    assert_eq!(counts, vec![1, 100, 200]);
    assert!(tally.seen("Lost").is_some(), "the first of another kind was not written");
}
