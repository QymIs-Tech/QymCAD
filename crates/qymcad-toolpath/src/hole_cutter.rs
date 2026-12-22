//! THE CUTTERS FED DOWN AN AXIS AND ROUND A THREAD, their sizes checked: a twist drill, a cone (a spot drill, a
//! countersink), a tap, a reamer, a counterbore; a thread mill. The one job owned here: what a drilling and a thread
//! milling cut with, and the one table of the cycles each cutter of a hole is fed by.

use qymcad_curve2::thread::{Hand, StandardSize};
use qymcad_math::{Angle, Length, tol};

use crate::cutter::{ConeSize, TapSize, ThreadMillForm, ThreadMillSize};
use crate::input::positive;
use crate::tool::{DepthAsked, flute_checked, flutes_checked, within_straight};
use crate::{EndMill, Feed, InputRefusal, Peck, SpindleSpeed, ToolDiameter, TwistDrill};

/// A cutter a drilling feeds down an axis, its sizes checked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HoleCutter {
    /// A twist drill: pecks or one stroke, out at a rapid.
    Twist(TwistDrill),
    /// A cone fed down until it is as wide as asked at the mouth: a spot drill, a countersink.
    Cone(ConeSize),
    /// A tap: down one pitch a turn, the spindle turned back at the bottom, out at the same feed.
    Tap(Tap),
    /// A reamer: fed in and fed out.
    Reamer(EndMill),
    /// A counterbore: down to a flat floor.
    Counterbore(EndMill),
}

impl HoleCutter {
    /// The cutting diameter.
    #[must_use]
    pub fn diameter(self) -> Length {
        match self {
            HoleCutter::Twist(drill) => drill.diameter().length(),
            HoleCutter::Cone(cone) => cone.diameter,
            HoleCutter::Tap(tap) => tap.size.diameter,
            HoleCutter::Reamer(mill) | HoleCutter::Counterbore(mill) => mill.diameter().length(),
        }
    }

    /// THE HOLE IT IS MEANT FOR where no hole is drawn - a lone point: a drill, a reamer, a counterbore as wide as
    /// itself; a tap the drill of its thread, the nominal less the pitch; a cone half as wide as itself, the spot of a
    /// drill that wide, so the chamfer asked over it stays on its flank.
    #[must_use]
    pub fn hole_meant(self) -> Length {
        match self {
            HoleCutter::Twist(_) | HoleCutter::Reamer(_) | HoleCutter::Counterbore(_) => self.diameter(),
            HoleCutter::Cone(cone) => Length::mm(cone.diameter.mm / 2.0),
            HoleCutter::Tap(tap) => StandardSize { nominal: tap.size.diameter, pitch: tap.size.pitch }.tap_drill(),
        }
    }

    /// HOW FAR ITS POINT REACHES PAST where its full diameter ends: the point of a twist drill, the whole flank of a
    /// cone; none of a flat end.
    #[must_use]
    pub fn tip_length(self) -> Length {
        match self {
            HoleCutter::Twist(drill) => drill.tip_length(),
            HoleCutter::Cone(cone) => cone.flank(),
            HoleCutter::Tap(_) | HoleCutter::Reamer(_) | HoleCutter::Counterbore(_) => Length::mm(0.0),
        }
    }

    /// Whether it cuts `depth` deep: within its flutes, of a cone within its flanks.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::DeeperThanFlutes`].
    pub fn reaches(self, depth: Length) -> Result<(), InputRefusal> {
        match self {
            HoleCutter::Twist(drill) => drill.reaches(depth),
            HoleCutter::Cone(cone) => cone.reaches(depth),
            HoleCutter::Tap(tap) => DepthAsked { depth, flute_length: tap.size.flute_length }.checked(),
            HoleCutter::Reamer(mill) | HoleCutter::Counterbore(mill) => mill.reaches(depth),
        }
    }

    /// WHETHER IT IS FED BY `peck`, the one table: a twist drill by every cycle that leaves at a rapid; a cone by one
    /// stroke, a pause or none; a tap by the tapping of its own hand alone; a reamer fed out alone; a counterbore by
    /// one stroke or fed out.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::CycleNotOfCutter`] for a cycle the cutter breaks in or leaves a mark by.
    pub fn takes(self, peck: Peck) -> Result<(), InputRefusal> {
        let fits = match self {
            HoleCutter::Twist(_) => {
                matches!(peck, Peck::Whole | Peck::WholeDwell { .. } | Peck::Steps { .. } | Peck::ChipBreak { .. })
            }
            HoleCutter::Cone(_) => matches!(peck, Peck::Whole | Peck::WholeDwell { .. }),
            HoleCutter::Tap(tap) => peck == Peck::Tapped { hand: tap.size.hand },
            HoleCutter::Reamer(_) => matches!(peck, Peck::FedOut { .. }),
            HoleCutter::Counterbore(_) => matches!(peck, Peck::Whole | Peck::WholeDwell { .. } | Peck::FedOut { .. }),
        };
        if fits { Ok(()) } else { Err(InputRefusal::CycleNotOfCutter) }
    }
}

/// A tap: a diameter, a pitch above zero and under the diameter, a flute length, at least one flute. Made only by
/// [`Tap::new`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tap {
    size: TapSize,
}

impl Tap {
    /// The tap of `size`.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::DiameterNotPositive`], [`InputRefusal::PitchOutOfRange`],
    /// [`InputRefusal::FluteLengthNotPositive`] and [`InputRefusal::NoFlutes`] for the size that breaks its rule.
    pub fn new(size: TapSize) -> Result<Tap, InputRefusal> {
        let diameter = ToolDiameter::new(size.diameter)?;
        pitch_checked(PitchOn { pitch: size.pitch, diameter: diameter.length() })?;
        flute_checked(size.flute_length)?;
        flutes_checked(size.flutes)?;
        Ok(Tap { size })
    }

    /// Its sizes.
    #[must_use]
    pub fn size(self) -> TapSize {
        self.size
    }

    /// The cycle that feeds it: the tapping of its hand.
    #[must_use]
    pub fn peck(self) -> Peck {
        Peck::Tapped { hand: self.size.hand }
    }

    /// THE FEED IT GOES DOWN AT, turning at `speed`: one pitch a turn, so the thread it cuts is its own. The one place
    /// the feed of a tap is made: a feed of the material's would strip the thread.
    ///
    /// # Errors
    ///
    /// The refusal of [`Feed::new`].
    pub fn feed(self, speed: SpindleSpeed) -> Result<Feed, InputRefusal> {
        Feed::new(self.size.pitch.mm * speed.rpm())
    }
}

/// A thread mill: a diameter, a tooth angle above 0 and under 180 deg, rows of a pitch above zero, a reach, at least
/// one flute. Made only by [`ThreadMill::new`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadMill {
    size: ThreadMillSize,
}

impl ThreadMill {
    /// The thread mill of `size`.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::DiameterNotPositive`], [`InputRefusal::IncludedAngleOutOfRange`],
    /// [`InputRefusal::PitchOutOfRange`], [`InputRefusal::NoRows`], [`InputRefusal::FluteLengthNotPositive`],
    /// [`InputRefusal::NoFlutes`], [`InputRefusal::TipOffsetBelowZero`] for teeth under the end of the cutter and
    /// [`InputRefusal::DeeperThanFlutes`] for teeth over all of its body - for the size that breaks its rule.
    pub fn new(size: ThreadMillSize) -> Result<ThreadMill, InputRefusal> {
        let diameter = ToolDiameter::new(size.diameter)?;
        if !within_straight(size.included) {
            return Err(InputRefusal::IncludedAngleOutOfRange { angle: size.included });
        }
        if let ThreadMillForm::MultiForm { pitch, rows } = size.form {
            pitch_checked(PitchOn { pitch, diameter: diameter.length() })?;
            if rows == 0 {
                return Err(InputRefusal::NoRows);
            }
        }
        flute_checked(size.flute_length)?;
        flutes_checked(size.flutes)?;
        if !(size.tip.mm.is_finite() && size.tip.mm >= 0.0) {
            return Err(InputRefusal::TipOffsetBelowZero { offset: size.tip });
        }
        DepthAsked { depth: size.tip, flute_length: size.flute_length }.checked()?;
        Ok(ThreadMill { size })
    }

    /// Its sizes.
    #[must_use]
    pub fn size(self) -> ThreadMillSize {
        self.size
    }

    /// The radius over the tips of its teeth.
    #[must_use]
    pub fn radius(self) -> Length {
        Length::mm(self.size.diameter.mm / 2.0)
    }

    /// The whole angle of a tooth.
    #[must_use]
    pub fn included(self) -> Angle {
        self.size.included
    }

    /// HOW MANY PITCHES ONE TURN CUTS of a thread of `pitch`: one for a single tooth, its rows for rows of that pitch.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::PitchNotOfCutter`] for a cutter of rows of another pitch.
    pub fn rows_for(self, pitch: Length) -> Result<u32, InputRefusal> {
        match self.size.form {
            ThreadMillForm::SinglePoint => Ok(1),
            ThreadMillForm::MultiForm { pitch: own, rows } => {
                if (own.mm - pitch.mm).abs() <= tol::SAME_POINT.mm {
                    Ok(rows)
                } else {
                    Err(InputRefusal::PitchNotOfCutter { thread: pitch, cutter: own })
                }
            }
        }
    }

    /// Whether its body reaches `depth` under the mouth of a hole.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::DeeperThanFlutes`].
    pub fn reaches(self, depth: Length) -> Result<(), InputRefusal> {
        DepthAsked { depth, flute_length: self.size.flute_length }.checked()
    }
}

/// A pitch on the diameter it is cut on.
#[derive(Clone, Copy)]
struct PitchOn {
    pitch: Length,
    diameter: Length,
}

/// The pitch of `asked`: finite, above zero and under the diameter.
fn pitch_checked(asked: PitchOn) -> Result<Length, InputRefusal> {
    let PitchOn { pitch, diameter } = asked;
    if positive(pitch.mm) && pitch.mm < diameter.mm {
        Ok(pitch)
    } else {
        Err(InputRefusal::PitchOutOfRange { pitch, diameter })
    }
}

/// Which way the spindle turns a tap of `hand` into its hole: a right-hand one clockwise.
#[must_use]
pub(crate) fn tap_turns_in(hand: Hand) -> crate::SpindleTurn {
    match hand {
        Hand::Right => crate::SpindleTurn::Clockwise,
        Hand::Left => crate::SpindleTurn::CounterClockwise,
    }
}

/// Which way the spindle turns a tap of `hand` out of its hole: against the way in.
#[must_use]
pub(crate) fn tap_turns_out(hand: Hand) -> crate::SpindleTurn {
    match hand {
        Hand::Right => crate::SpindleTurn::CounterClockwise,
        Hand::Left => crate::SpindleTurn::Clockwise,
    }
}
