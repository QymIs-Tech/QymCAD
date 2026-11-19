//! One call awaited per lane. The one job owned here: the numbering of the calls an asker makes and the rule of a
//! lane - a question asked again for the same input waits for the call already asked instead of asking twice, a
//! question for another input drops the call awaited (its answer is stale), and an answer is matched to the call that
//! asked it by its number, so an answer of any other call is dropped.
//!
//! The tool host numbers its preview and Apply jobs by it; the plugin host numbers every call of a plugin by it and
//! keeps one call awaited per hook in a [`Lane`] of [`crate::Ticket`]s.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The number of one call, unique among the calls of one [`Numbers`], rising with every call asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CallNumber {
    number: u64,
}

impl CallNumber {
    /// The number, as an answer carries it back.
    #[must_use]
    pub fn number(self) -> u64 {
        self.number
    }
}

/// Where the numbers of one asker's calls come from: the first is 1, each next one higher.
#[derive(Debug, Default)]
pub struct Numbers {
    last: AtomicU64,
}

impl Numbers {
    /// No call numbered yet.
    #[must_use]
    pub fn new() -> Numbers {
        Numbers::default()
    }

    /// The number of the next call.
    pub fn next(&self) -> CallNumber {
        CallNumber { number: self.last.fetch_add(1, Ordering::Relaxed).saturating_add(1) }
    }
}

/// Whether an answer is the one a lane awaits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heard {
    /// It answers the call awaited.
    Awaited,
    /// It answers a call the asker moved on from: dropped.
    Stale,
}

/// Whether the answer of the call `answer` is the one awaited, when `awaited` is the call the asker waits for: the
/// one judgement every asker of the program makes of an answer, whatever its tickets are named (a [`CallNumber`], a
/// ticket of a preview job carrying one's number).
#[must_use]
pub fn heard<T: PartialEq>(awaited: Option<&T>, answer: &T) -> Heard {
    if awaited == Some(answer) { Heard::Awaited } else { Heard::Stale }
}

/// A call awaited in a lane and the input it was asked for.
pub struct Asked<K, H> {
    /// The input.
    pub input: K,
    /// What the asker holds of the call: its ticket.
    pub held: H,
}

/// One question as an asker asks it, again and again: at most one call awaited, and the input it was asked for.
pub struct Lane<K, H> {
    asked: Mutex<Option<Asked<K, H>>>,
}

impl<K: PartialEq, H> Default for Lane<K, H> {
    fn default() -> Lane<K, H> {
        Lane::new()
    }
}

impl<K: PartialEq, H> Lane<K, H> {
    /// An empty lane.
    #[must_use]
    pub fn new() -> Lane<K, H> {
        Lane { asked: Mutex::new(None) }
    }

    fn lock(&self) -> MutexGuard<'_, Option<Asked<K, H>>> {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The call awaited for `input`, taken out of the lane to be waited for again; a call awaited for another input is
    /// handed back as `Err`, for the asker to drop (abandon) outside the lock: its answer is stale.
    pub fn take_same(&self, input: &K) -> InLane<K, H> {
        let mut asked = self.lock();
        match asked.take() {
            Some(same) if same.input == *input => InLane::Same(same),
            Some(other) => InLane::Other(other),
            None => InLane::Empty,
        }
    }

    /// The call is still wanted after a wait that ran out: it stays awaited unless a newer call took the lane
    /// meanwhile, in which case it is handed back to be dropped.
    pub fn keep(&self, asked: Asked<K, H>) -> Option<Asked<K, H>> {
        let mut held = self.lock();
        if held.is_none() {
            *held = Some(asked);
            return None;
        }
        Some(asked)
    }
}

/// What a lane held for an input.
pub enum InLane<K, H> {
    /// The call awaited for this input.
    Same(Asked<K, H>),
    /// A call awaited for another input: stale.
    Other(Asked<K, H>),
    /// No call awaited.
    Empty,
}
