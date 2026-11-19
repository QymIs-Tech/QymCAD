//! THE SIGN OF A REBUILD IN TIME, by a table of moments: a rebuild that lands within 300 ms paints nothing, one that
//! runs on is painted from the frame it passes 300 ms, the sign stays through the next rebuild of a run of edits and
//! takes its look, and once nothing runs it stays until it has been up 300 ms, as the released window painted it.

use std::time::{Duration, Instant};

use qymcad_ui::{RebuildRunning, RebuildSign, SIGN_AFTER, SIGN_HOLDS, SignLook, rebuild_sign};

/// A moment of the table and what the sign must be at it.
struct Moment {
    what: &'static str,
    /// When the rebuild in flight started, ms after the start of the table; none in flight.
    running_from: Option<u64>,
    /// How the rebuild in flight looks.
    look: SignLook,
    /// Since when the sign of the frame before was up, ms after the start; none painted.
    shown_since: Option<u64>,
    /// The moment, ms after the start.
    now: u64,
    /// Since when the sign must be up, ms after the start; none painted.
    want_since: Option<u64>,
}

fn loud() -> SignLook {
    SignLook::Loud { title: "Rebuilding the model".to_owned(), progress: "3 / 12".to_owned() }
}

#[test]
fn a_rebuild_is_painted_only_past_its_pause_and_its_sign_holds_its_time() {
    let after = u64::try_from(SIGN_AFTER.as_millis()).expect("ms");
    let holds = u64::try_from(SIGN_HOLDS.as_millis()).expect("ms");
    let rows = [
        Moment {
            what: "a quick rebuild still running",
            running_from: Some(0),
            look: SignLook::Quiet,
            shown_since: None,
            now: after - 1,
            want_since: None,
        },
        Moment {
            what: "a rebuild past its pause",
            running_from: Some(0),
            look: SignLook::Quiet,
            shown_since: None,
            now: after,
            want_since: Some(after),
        },
        Moment {
            what: "the next rebuild of a run of edits under a sign up",
            running_from: Some(500),
            look: loud(),
            shown_since: Some(after),
            now: 510,
            want_since: Some(after),
        },
        Moment {
            what: "a sign just up, its rebuild landed",
            running_from: None,
            look: SignLook::Quiet,
            shown_since: Some(after),
            now: after + holds - 1,
            want_since: Some(after),
        },
        Moment {
            what: "a sign up its time, its rebuild landed",
            running_from: None,
            look: SignLook::Quiet,
            shown_since: Some(after),
            now: after + holds,
            want_since: None,
        },
    ];
    let start = Instant::now();
    let at = |ms: u64| start + Duration::from_millis(ms);
    let mut failures = Vec::new();
    for row in &rows {
        let running = row.running_from.map(|ms| RebuildRunning { started: at(ms), look: row.look.clone() });
        let shown = row.shown_since.map(|ms| RebuildSign { since: at(ms), look: SignLook::Quiet });
        let sign = rebuild_sign(running.as_ref(), shown, at(row.now));
        let want = row.want_since.map(|ms| RebuildSign {
            since: at(ms),
            look: if running.is_some() { row.look.clone() } else { SignLook::Quiet },
        });
        if sign != want {
            failures.push(format!("{}: the sign is {sign:?}, not {want:?}", row.what));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
