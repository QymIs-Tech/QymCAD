//! When to ask: the person's choice of how often, and the rule that turns it and the last time into "now" or "later".

use qymcad_home::UnixSecs;
use qymcad_settings::UpdateEvery;

/// Seconds in a day.
const DAY_SECS: u64 = 24 * 60 * 60;

/// The wait between checks in seconds for a choice of how often, or none for never. The choice itself is the
/// settings' ([`UpdateEvery`]); what it means in seconds is decided here, beside the rule that reads it.
const fn wait_secs(every: UpdateEvery) -> Option<u64> {
    match every {
        UpdateEvery::AtStart => Some(0),
        UpdateEvery::Daily => Some(DAY_SECS),
        UpdateEvery::Weekly => Some(7 * DAY_SECS),
        UpdateEvery::Monthly => Some(30 * DAY_SECS),
        UpdateEvery::Never => None,
    }
}

/// The two times the rule compares, in seconds since the Unix epoch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckClock {
    /// When the program last asked; none if it never has.
    pub last_checked: Option<UnixSecs>,
    /// Now.
    pub now: UnixSecs,
}

/// Whether to ask at this start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Due {
    /// Ask now.
    Now,
    /// Not yet, or never on its own.
    Later,
}

/// Whether it is time to ask.
///
/// A clock that went backwards asks again: the last time is written by the program itself, and a machine whose clock
/// was wrong, or that came back from suspend across a change of time zone, can hold a "last checked" in the future.
/// Waiting for it to come round would mean a copy that never checks again and never says why.
#[must_use]
pub fn due(every: UpdateEvery, clock: CheckClock) -> Due {
    let Some(wait) = wait_secs(every) else { return Due::Later };
    let now = clock.now.0;
    match clock.last_checked.map(|last| last.0) {
        None => Due::Now,
        Some(last) if last > now => Due::Now,
        Some(last) if now - last >= wait => Due::Now,
        Some(_) => Due::Later,
    }
}
