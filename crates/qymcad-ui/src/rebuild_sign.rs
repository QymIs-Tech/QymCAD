//! THE SIGN OF A REBUILD IN TIME, as the released program decided it: a rebuild that lands within [`SIGN_AFTER`]
//! paints no sign at all, so a quick edit does not blink the window; once up, a sign stays at least [`SIGN_HOLDS`],
//! and stays through the next rebuild of a run of edits, so it never goes out and back on between two. Only the paint
//! waits: the hold of a loud rebuild over the panels is its caller's from its first frame.

use std::time::{Duration, Instant};

/// How long a rebuild runs unseen. Measured in the released program, from start to result: an extrusion of a small part
/// 7-9 ms; a pinpoint edit of a 12-node document 15-17 ms, its whole timeline 190-200 ms; a pinpoint edit of an 8-node
/// document with booleans 110-125 ms, its whole timeline 0.86-1.05 s. 300 ms leaves every edit under 0.2 s unmarked and
/// marks every one past 0.6 s.
pub const SIGN_AFTER: Duration = Duration::from_millis(300);

/// How long a sign, once painted, stays: a rebuild landing just past [`SIGN_AFTER`] would otherwise blink as well.
pub const SIGN_HOLDS: Duration = Duration::from_millis(300);

/// When a sign of work in flight is painted: not before the work has run `after`, and once up for at least `holds`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignTimes {
    /// How long the work runs unseen.
    pub after: Duration,
    /// How long a sign, once painted, stays.
    pub holds: Duration,
}

/// The times of the sign of a rebuild.
pub const REBUILD_SIGN: SignTimes = SignTimes { after: SIGN_AFTER, holds: SIGN_HOLDS };

/// The times of the card of a save a leaving waits for, as released (`SAVE_WAIT_GRACE`, `SAVE_WAIT_MIN`): a write
/// done within 120 ms shows nothing, a card once up stays 400 ms so it is read, not glimpsed.
pub const SAVE_WAIT: SignTimes = SignTimes { after: Duration::from_millis(120), holds: Duration::from_millis(400) };

/// The moments a sign is judged at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignMoment {
    /// When the work in flight started; none in flight.
    pub started: Option<Instant>,
    /// Since when the sign of the frame before was up; none painted.
    pub shown: Option<Instant>,
    /// The frame.
    pub now: Instant,
}

/// Since when a sign of `times` is up at `moment`: the one rule of every sign of work in time.
#[must_use]
pub fn sign_since(moment: SignMoment, times: SignTimes) -> Option<Instant> {
    let SignMoment { started, shown, now } = moment;
    let Some(started) = started else {
        return shown.filter(|since| now.saturating_duration_since(*since) < times.holds);
    };
    match shown {
        Some(since) => Some(since),
        None if now.saturating_duration_since(started) >= times.after => Some(now),
        None => None,
    }
}

/// Whether the card of the save a leaving waits for stands this frame, the write in flight started at `started`;
/// the frame before is kept in the memory of the window.
#[must_use]
pub fn save_wait_now(ctx: &egui::Context, started: Option<Instant>) -> bool {
    let id = egui::Id::new("save_wait");
    let shown = ctx.data(|data| data.get_temp::<Instant>(id));
    let next = sign_since(SignMoment { started, shown, now: Instant::now() }, SAVE_WAIT);
    ctx.data_mut(|data| match next {
        Some(since) => {
            let _key = data.insert_temp(id, since);
        }
        None => data.remove::<Instant>(id),
    });
    if next.is_some() {
        ctx.request_repaint_after(SAVE_WAIT.holds);
    }
    next.is_some()
}

/// What the sign of a rebuild looks like.
#[derive(Clone, Debug, PartialEq)]
pub enum SignLook {
    /// A pinpoint rebuild: a faint veil over the view and a spinner.
    Quiet,
    /// A long one: the panels dimmed and a card with its words and how far it has come.
    Loud {
        /// What it does, in words.
        title: String,
        /// How far it has come, in words: "0 of 0" before its first node.
        progress: String,
    },
}

/// A rebuild in flight, as its sign sees it: when it started and how it looks.
#[derive(Clone, Debug, PartialEq)]
pub struct RebuildRunning {
    /// When it started.
    pub started: Instant,
    /// How it looks.
    pub look: SignLook,
}

/// The sign on screen: since when it is painted and what it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct RebuildSign {
    /// When it went up.
    pub since: Instant,
    /// What it shows.
    pub look: SignLook,
}

/// THE SIGN OF A REBUILD AT `now`, given the rebuild in flight and the sign the frame before painted: a rebuild in
/// flight is painted once it has run [`SIGN_AFTER`], and from then on for as long as it, or the next one, runs; with
/// nothing in flight a sign painted stays until it has been up [`SIGN_HOLDS`].
#[must_use]
pub fn rebuild_sign(running: Option<&RebuildRunning>, shown: Option<RebuildSign>, now: Instant) -> Option<RebuildSign> {
    let moment = SignMoment { started: running.map(|r| r.started), shown: shown.as_ref().map(|s| s.since), now };
    let since = sign_since(moment, REBUILD_SIGN)?;
    let look = match (running, shown) {
        (Some(running), _) => running.look.clone(),
        (None, Some(sign)) => sign.look,
        (None, None) => return None,
    };
    Some(RebuildSign { since, look })
}

/// The key the sign painted last is kept under in the memory of the window.
const SIGN_KEPT: &str = "rebuild_sign";

/// THE SIGN THE LAST FRAME PAINTED, read from the memory of the window and left there; `None` when it painted none. A
/// sign outlives its rebuild by up to [`SIGN_HOLDS`]: what waits for the window to stand still waits for it too.
#[must_use]
pub fn rebuild_sign_shown(ctx: &egui::Context) -> Option<RebuildSign> {
    ctx.data(|data| data.get_temp::<RebuildSign>(egui::Id::new(SIGN_KEPT)))
}

/// The sign of this frame by [`rebuild_sign`], the one painted the frame before kept in the memory of the window: the
/// sign outlives its rebuild by up to [`SIGN_HOLDS`], and the document has nothing to keep it in.
#[must_use]
pub fn rebuild_sign_now(ctx: &egui::Context, running: Option<&RebuildRunning>) -> Option<RebuildSign> {
    let id = egui::Id::new(SIGN_KEPT);
    let next = rebuild_sign(running, ctx.data(|data| data.get_temp::<RebuildSign>(id)), Instant::now());
    ctx.data_mut(|data| match &next {
        Some(sign) => {
            let _key = data.insert_temp(id, sign.clone());
        }
        None => data.remove::<RebuildSign>(id),
    });
    if next.is_some() {
        ctx.request_repaint_after(SIGN_HOLDS);
    }
    next
}
