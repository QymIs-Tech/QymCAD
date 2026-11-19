//! The play of a freedom of a reopened joint: its drive run over its range ([`qymcad_ops::drive_sweep`]) and back,
//! again and again, so a mechanism is checked by eye - assembled, then watched moving to see that it reaches its ends
//! and passes clear of its neighbours. The play is a preview and never a step: each frame of the view moves the drive
//! of a request the tool shows in place of its draft (`qymcad_tool::Previews::Request`), the preview shows the
//! mechanism there, the draft keeps the drive the bar holds (Enter writes that), and the stop (or Esc) leaves the joint
//! as it stood. The one job owned here: where a play stands and how a frame moves it.

use std::time::Duration;

use qymcad_doc::JointSlot;
use qymcad_ops::DriveSweep;
use qymcad_tool::Memo;

use crate::common::{memo_number, memo_slot};

/// The time a pass in one direction takes, s: two seconds, as the old sweep of a freedom ran it.
const PASS_S: f64 = 2.0;

/// The longest time one frame moves the play, s: a frame that stalled longer (a rebuild, a window dragged) moves it
/// no further than this, so the play never leaps across its range.
const LONGEST_FRAME_S: f64 = 0.1;

/// The number a pass out is kept as.
const OUT: f64 = 1.0;

/// The number a pass back is kept as.
const BACK: f64 = -1.0;

/// Which way a play runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    /// From the start of the range to its end.
    Out,
    /// From the end back to the start.
    Back,
}

/// Where a play stands: the slot played, the range taken when it started, how far along it the drive stands now and
/// which way it runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Play {
    /// The slot.
    pub(super) slot: JointSlot,
    /// The range, taken once when the play starts: a travel with no limits runs from where it stood, and that place
    /// moves as the play moves the drive.
    sweep: DriveSweep,
    /// How far along the range, 0 at its start, 1 at its end.
    along: f64,
    /// Which way it runs.
    way: Way,
}

impl Play {
    /// A play of `slot` over `sweep`, from its start.
    pub(super) fn started(slot: JointSlot, sweep: DriveSweep) -> Play {
        Play { slot, sweep, along: 0.0, way: Way::Out }
    }

    /// The play a record of the tool holds, when one is playing.
    pub(super) fn of(memo: &Memo) -> Option<Play> {
        let numbers = memo.numbers();
        let [slot, along, way, from, to] = numbers.as_slice() else { return None };
        let slot = memo_slot(*slot)?;
        let way = if *way < 0.0 { Way::Back } else { Way::Out };
        Some(Play { slot, sweep: DriveSweep { from: *from, to: *to }, along: *along, way })
    }

    /// The record of the tool that holds the play.
    pub(super) fn memo(self) -> Memo {
        let way = match self.way {
            Way::Out => OUT,
            Way::Back => BACK,
        };
        Memo::of_numbers(&[memo_number(self.slot), self.along, way, self.sweep.from, self.sweep.to])
    }

    /// The play a frame `since` after the frame before moves to: along its range by the share of a pass the time is,
    /// turning back at either end.
    pub(super) fn stepped(self, since: Duration) -> Play {
        let step = since.as_secs_f64().clamp(0.0, LONGEST_FRAME_S) / PASS_S;
        match self.way {
            Way::Out if self.along + step >= 1.0 => Play { along: 1.0, way: Way::Back, ..self },
            Way::Out => Play { along: self.along + step, ..self },
            Way::Back if self.along - step <= 0.0 => Play { along: 0.0, way: Way::Out, ..self },
            Way::Back => Play { along: self.along - step, ..self },
        }
    }

    /// The drive the play stands at, in the units of the drive (deg for a turn, mm for a travel).
    pub(super) fn drive(self) -> f64 {
        self.sweep.from + (self.sweep.to - self.sweep.from) * self.along
    }
}
