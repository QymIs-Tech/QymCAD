//! Crash reports, the cases the release held and `tests/report.rs` does not: a command repeated fifty times leaves
//! one line in the trail; every cause of a report that is not a panic (a start that never reached a window, a lost
//! device, a run that stopped without a word) says what happened in words, opens with the build and is among the
//! reports the next start shows; and closing the notice once marks every waiting report seen.
//!
//! A module of `tests/report.rs` (`#[path = "report/report_more.rs"] mod report_more;`): it calls that file's `home`,
//! `facts` and their block, not copies of them.

use qymcad_diag::{
    AdapterOffer, CrashCause, CrashReport, DeviceKind, Draws, GraphicsPlan, JournalEvent, OperationName,
    PlannedAdapter, Trail,
};
use qymcad_settings::{Backend, GraphicsStep, Samples};

use super::{facts, home};

fn operation(name: &str) -> OperationName {
    OperationName(name.to_owned())
}

#[test]
fn a_command_repeated_fifty_times_leaves_one_line_in_the_trail() {
    let mut trail = Trail::default();
    for _ in 0..50 {
        trail.push(operation("op-move"));
    }
    trail.push(operation("op-extrude"));
    let want = vec![operation("op-move"), operation("op-extrude")];
    assert_eq!(trail.steps(), want, "a repeated command flooded the trail");
}

/// A cause of a report and the words its text must hold.
struct CauseRow {
    why: &'static str,
    cause: CrashCause,
    says: &'static [&'static str],
}

/// The reason a machine without a graphics driver gave: the case reported as a start that blinked and closed.
const NO_ADAPTER: &str = "no graphics adapter this window can draw on. Offered 0: none at all";

/// The journal of a run that drew on an RX 480, opened an extrude and died without a word.
fn died_drawing() -> Vec<JournalEvent> {
    let radeon = AdapterOffer {
        name: "Radeon (TM) RX 480 Series".to_owned(),
        kind: DeviceKind::Discrete,
        backend: Backend::Dx12,
        draws: Draws::Yes,
        samples: [Samples::Off, Samples::Four].into_iter().collect(),
    };
    vec![
        JournalEvent::Graphics {
            plan: GraphicsPlan {
                adapter: PlannedAdapter::Offer(radeon),
                samples: Samples::Four,
                step: GraphicsStep::AsChosen,
            },
        },
        JournalEvent::FirstFrame,
        JournalEvent::Operation { name: operation("op-extrude") },
    ]
}

#[test]
fn every_cause_but_a_panic_is_said_in_words_opens_with_the_build_and_waits_for_the_next_start() {
    let home = home("causes");
    let rows = [
        CauseRow {
            why: "a start that never reached a window",
            cause: CrashCause::FailedStart { reason: NO_ADAPTER.to_owned() },
            says: &["Could not start: no graphics adapter this window can draw on", "At: (before the window opened)"],
        },
        CauseRow {
            why: "a device the driver took away",
            cause: CrashCause::DeviceLost { reason: "device removed".to_owned() },
            says: &["Graphics device lost: device removed", "At: (the graphics driver)"],
        },
        CauseRow {
            why: "a run that died drawing without a word",
            cause: CrashCause::StoppedWithoutAWord { last: died_drawing() },
            says: &[
                "Stopped without a word",
                "Radeon (TM) RX 480 Series",
                "the first frame is drawn",
                "operation: op-extrude",
            ],
        },
    ];
    let mut failures = Vec::new();
    for row in rows {
        let written = match CrashReport::write(&home, &facts(row.cause)) {
            Ok(written) => written,
            Err(refusal) => {
                failures.push(format!("{}: not written: {refusal:?}", row.why));
                continue;
            }
        };
        let text = std::fs::read_to_string(&written.file).unwrap_or_default();
        if !text.starts_with("QymCAD ") {
            failures.push(format!("{}: does not open with the build:\n{text}", row.why));
        }
        for needle in row.says {
            if !text.contains(needle) {
                failures.push(format!("{}: missing {needle:?}:\n{text}", row.why));
            }
        }
        if !CrashReport::unseen(&home).contains(&written) {
            failures.push(format!("{}: written and not among the reports the next start shows", row.why));
        }
    }
    let lost = JournalEvent::DeviceLost { reason: "device removed".to_owned() }.line();
    if !lost.contains("the graphics device was lost") {
        failures.push(format!("the journal line of a lost device does not say so: {lost:?}"));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn marking_every_waiting_report_seen_leaves_none_for_the_next_start_and_deletes_none() {
    let home = home("notice-many");
    for reason in ["first", "second", "third"] {
        CrashReport::write(&home, &facts(CrashCause::FailedStart { reason: reason.to_owned() })).unwrap();
    }
    let waiting = CrashReport::unseen(&home);
    assert_eq!(waiting.len(), 3, "every report waiting is offered, not the newest alone");
    let mut seen = Vec::new();
    for report in &waiting {
        seen.push(report.mark_seen().unwrap());
    }
    assert!(CrashReport::unseen(&home).is_empty(), "a report closed once is offered again");
    for (report, shown) in waiting.iter().zip(&seen) {
        assert!(!report.file.exists(), "{}: still under its unseen name", report.file.display());
        assert!(shown.file.exists(), "{}: marking it seen deleted it", report.file.display());
    }
    assert!(CrashReport::newest(&home).is_some(), "a shown report can no longer be attached");
}
