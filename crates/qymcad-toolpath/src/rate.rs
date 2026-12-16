//! The rates a program names: how fast the cutter goes along its path and how fast the spindle turns.
//!
//! Each is a number that carries its meaning and is above zero when made, so no strategy and no post meets a feed of
//! zero (a controller that stops on it, or reads it as "keep the last one") or a spindle asked to turn at none.

use crate::InputRefusal;
use crate::input::positive;

/// A feed rate in millimetres per minute: finite and above zero. Made only by [`Feed::new`].
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Feed {
    mm_per_min: f64,
}

impl Feed {
    /// The feed of `mm_per_min` millimetres per minute.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::FeedNotPositive`] for a rate that is not finite or not above zero.
    pub fn new(mm_per_min: f64) -> Result<Feed, InputRefusal> {
        if positive(mm_per_min) { Ok(Feed { mm_per_min }) } else { Err(InputRefusal::FeedNotPositive { mm_per_min }) }
    }

    /// The rate in millimetres per minute.
    #[must_use]
    pub fn mm_per_min(self) -> f64 {
        self.mm_per_min
    }
}

/// A spindle speed in turns per minute: finite and above zero. Made only by [`SpindleSpeed::new`].
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct SpindleSpeed {
    rpm: f64,
}

impl SpindleSpeed {
    /// The speed of `rpm` turns per minute.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::SpeedNotPositive`] for a speed that is not finite or not above zero.
    pub fn new(rpm: f64) -> Result<SpindleSpeed, InputRefusal> {
        if positive(rpm) { Ok(SpindleSpeed { rpm }) } else { Err(InputRefusal::SpeedNotPositive { rpm }) }
    }

    /// The speed in turns per minute.
    #[must_use]
    pub fn rpm(self) -> f64 {
        self.rpm
    }
}

/// How fast the axes of a machine go: the rapids, or the fastest feed. Each axis keeps to its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxisFeeds {
    /// Along X and along Y.
    pub xy: Feed,
    /// Along Z.
    pub z: Feed,
}
