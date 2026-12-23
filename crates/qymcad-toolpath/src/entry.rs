//! How a cutter gets down into solid material: straight down, down a slope along what it is about to run, or down a
//! helix beside it. An end mill cuts with its sides and little or not at all at the middle of its end, so it goes down
//! while it moves. The one job owned here: the ways down, each checked where it is made, and the moves from the level
//! above a pass to its level.

use std::ops::RangeInclusive;

use qymcad_curve2::{Arc2, Ends2, OffsetSide, Winding};
use qymcad_math::{Angle, Length, Point2, Point3, Unit2, Vec2, tol};
use serde::{Deserialize, Serialize};

use crate::cut::fed;
use crate::piece::{Piece, length_of, reversed};
use crate::{FeedRef, InputRefusal, Motion, Move, MoveKind, MoveRefusal, ToolpathWriter};

/// HOW THE CUTTER GOES FROM ONE PASS OF A COURSE TO THE NEXT ONE BELOW IT. Kept by the record of an operation in the
/// document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Between {
    /// Up to the retract plane after every pass and down again over the start of the next, led off and on at every
    /// level.
    #[default]
    Lift,
    /// Down from where the pass before ended along the course itself - round a closed one by the slope of the way
    /// down, straight down for a cutter that cuts at its point - led on at the first level and off at the last only;
    /// up only where it cannot go on: a course that does not close, tabs under the pass, anything told to the
    /// controller along it (the radius or the wear). A cut of many ways at a level - a pocket, an adaptive clearing, a
    /// facing - goes back over the floor of the level just cut to where the level began, and down there.
    StayDown,
}

impl Between {
    /// The longest way gone low from a pass to the next, `within` where it stays down; `None` where it is lifted.
    pub(crate) fn low(self, within: Length) -> Option<Length> {
        match self {
            Between::Lift => None,
            Between::StayDown => Some(within),
        }
    }
}

/// How the cutter goes down to the level of a pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Entry {
    /// Straight down: a cutter that cuts at its point - an engraver, a cone.
    Plunge,
    /// Down a slope there and back along the lead into the course; with no lead along the course itself: round a closed
    /// one as many laps as the slope asks, there and back along an open one. An end mill.
    Ramp(EntrySlope),
    /// Down a helix beside the course, on the side away from its wall, and from its foot onto the course. An end mill
    /// where there is room for it: the chips get out of a round hole wider than the cutter.
    Helix(HelixEntry),
}

impl Entry {
    /// How steep the cutter goes down where it has to go down along the course: between two tabs.
    pub(crate) fn slope(self) -> EntrySlope {
        match self {
            Entry::Plunge => EntrySlope::DEFAULT,
            Entry::Ramp(slope) => slope,
            Entry::Helix(helix) => helix.slope,
        }
    }
}

/// How steep a cutter goes down, from the level. Made only by [`EntrySlope::new`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EntrySlope {
    angle: Angle,
}

/// The gentlest slope, in degrees: half a degree takes 115 mm of way for a millimetre down; a gentler one is a typing
/// slip that would go round for hours.
const LEAST_SLOPE: f64 = 0.5;

/// The steepest, in degrees: past it the cutter goes down more than along.
const MOST_SLOPE: f64 = 45.0;

impl EntrySlope {
    /// 3 deg: within the 2 to 5 deg a flat end mill of two or three flutes takes in wood, plastics and aluminium.
    pub const DEFAULT: EntrySlope = EntrySlope { angle: Angle::radians(3.0_f64.to_radians()) };

    /// The slope of `angle` from the level.
    ///
    /// # Errors
    ///
    /// [`EntryRefusal::SlopeOutOfRange`] for an angle not finite, under half a degree or past 45 deg.
    pub fn new(angle: Angle) -> Result<EntrySlope, InputRefusal> {
        if (LEAST_SLOPE..=MOST_SLOPE + tol::VALUE).contains(&angle.to_degrees()) {
            Ok(EntrySlope { angle })
        } else {
            Err(InputRefusal::Entry(EntryRefusal::SlopeOutOfRange {
                slope: angle,
                least: Angle::degrees(LEAST_SLOPE),
                most: Angle::degrees(MOST_SLOPE),
            }))
        }
    }

    /// The angles taken, in degrees: what a field of one is bounded by.
    #[must_use]
    pub fn takes_degrees() -> RangeInclusive<f64> {
        LEAST_SLOPE..=MOST_SLOPE
    }

    /// The angle from the level.
    #[must_use]
    pub fn angle(self) -> Angle {
        self.angle
    }

    /// How far down it goes for a millimetre along it, seen from above.
    fn fall(self) -> f64 {
        self.angle.to_radians().tan()
    }
}

/// A way down a helix: the radius the centre of the cutter goes round by and how steep. Made only by
/// [`HelixEntry::new`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HelixEntry {
    radius: Length,
    slope: EntrySlope,
}

/// The smallest radius of a helix: 0.1 mm; a smaller one is a plunge in all but name. The narrowest circle a cutter
/// is taken round, boring or milling a thread.
pub(crate) const LEAST_HELIX: Length = Length::mm(0.1);

/// The largest: 1000 mm, the reach of a large router table.
const MOST_HELIX: Length = Length::mm(1000.0);

impl HelixEntry {
    /// The helix whose centre line is `radius` wide, down the slope `slope`.
    ///
    /// # Errors
    ///
    /// [`EntryRefusal::HelixOutOfRange`] for a radius not finite, under 0.1 mm or past 1000 mm.
    pub fn new(radius: Length, slope: EntrySlope) -> Result<HelixEntry, InputRefusal> {
        if (LEAST_HELIX.mm..=MOST_HELIX.mm).contains(&radius.mm) {
            Ok(HelixEntry { radius, slope })
        } else {
            Err(InputRefusal::Entry(EntryRefusal::HelixOutOfRange { radius, least: LEAST_HELIX, most: MOST_HELIX }))
        }
    }

    /// The radius the centre of the cutter goes round by.
    #[must_use]
    pub fn radius(self) -> Length {
        self.radius
    }

    /// How steep it goes down.
    #[must_use]
    pub fn slope(self) -> EntrySlope {
        self.slope
    }
}

/// Why a way down into the material was not taken.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EntryRefusal {
    /// A slope down into the material is gentler or steeper than one is taken.
    SlopeOutOfRange {
        /// The slope asked, from the level.
        slope: Angle,
        /// The gentlest taken.
        least: Angle,
        /// The steepest taken.
        most: Angle,
    },
    /// The radius of a helix down into the material is smaller or larger than one is taken.
    HelixOutOfRange {
        /// The radius asked.
        radius: Length,
        /// The smallest taken.
        least: Length,
        /// The largest taken.
        most: Length,
    },
}

/// The most laps a ramp goes down by: along a course too short for its slope the ramp is as steep as these laps make
/// it, rather than a thousand laps of a tenth of a millimetre.
const MOST_LAPS: f64 = 30.0;

/// A ramp: the loop it runs round, begun and ended at the start of its first piece, and the levels it goes between.
#[derive(Clone, Copy)]
pub(crate) struct Descent<'a> {
    /// The loop.
    pub(crate) course: &'a [Piece],
    /// The level it starts at: the top of the material not cut yet.
    pub(crate) above: f64,
    /// The level it ends at.
    pub(crate) z: f64,
    /// How steep it goes.
    pub(crate) slope: EntrySlope,
}

/// THE MOVES DOWN A RAMP, the cutter standing over the start of the loop: whole laps round it, each piece as much lower
/// as its slope lets it - steeper round a loop too short for it ([`MOST_LAPS`]) - level once the bottom is reached; it
/// ends where it began, at the level of the pass, with the loop still to be cut level.
pub(crate) fn ramp(writer: &mut ToolpathWriter, descent: Descent<'_>) -> Result<(), MoveRefusal> {
    let Descent { course, above, z, slope } = descent;
    let lap = length_of(course);
    if lap <= tol::SAME_POINT.mm {
        return Ok(());
    }
    laps(writer, descent, slope.fall().max((above - z) / (lap * MOST_LAPS)))
}

/// THE MOVES DOWN A HELIX, the cutter standing over the start of its circle: as many laps as its slope asks, never
/// steeper.
fn helix(writer: &mut ToolpathWriter, descent: Descent<'_>) -> Result<(), MoveRefusal> {
    laps(writer, descent, descent.slope.fall())
}

/// Whole laps of the loop of `descent`, `fall` down for a millimetre along it, until its level is reached.
pub(crate) fn laps(writer: &mut ToolpathWriter, descent: Descent<'_>, fall: f64) -> Result<(), MoveRefusal> {
    let Descent { course, above, z, slope: _ } = descent;
    let mut at = above;
    while at > z + tol::SAME_POINT.mm {
        for piece in course {
            at = (at - piece.length() * fall).max(z);
            writer.push(fed(MoveKind::Ramp, *piece, at)?)?;
        }
    }
    Ok(())
}

/// THE MOVES DOWN A RAMP ALONG A STRETCH THAT DOES NOT CLOSE, the cutter standing over its start: there and back along
/// it as many times as its slope asks, so it ends over the start again, at the level of the pass, with the whole
/// stretch still to be cut level.
pub(crate) fn zigzag(writer: &mut ToolpathWriter, descent: Descent<'_>) -> Result<(), MoveRefusal> {
    let course = descent.course;
    // `None` never for a line or an arc
    let Some(back) = reversed(course) else { return Ok(()) };
    let there_and_back: Vec<Piece> = course.iter().copied().chain(back).collect();
    ramp(writer, Descent { course: &there_and_back, ..descent })
}

/// The course a ramp goes down along.
#[derive(Clone, Copy)]
pub(crate) enum RampOn<'a> {
    /// A loop: whole laps round it.
    Loop(&'a [Piece]),
    /// A stretch that does not close: there and back along it.
    Stretch(&'a [Piece]),
}

/// A way down into the material asked: from over the place `at` to the level `z` there.
#[derive(Clone, Copy)]
pub(crate) struct WayDown<'a> {
    /// Where it begins and ends.
    pub(crate) at: Point2,
    /// The top of the material not cut yet.
    pub(crate) above: f64,
    /// The level it ends at.
    pub(crate) z: f64,
    /// How it goes.
    pub(crate) entry: Entry,
    /// The circle a helix goes round; none for another way.
    pub(crate) circle: &'a [Piece],
    /// What a ramp goes along.
    pub(crate) ramp_on: RampOn<'a>,
}

/// THE WAY DOWN INTO THE MATERIAL, the cutter standing over the place it begins at: straight down to the level; by a
/// helix and by a ramp straight down to the material, then round the circle or along the course.
pub(crate) fn go_down(writer: &mut ToolpathWriter, down: WayDown<'_>) -> Result<(), MoveRefusal> {
    let WayDown { at, above, z, entry, circle, ramp_on } = down;
    let along = |course| Descent { course, above, z, slope: entry.slope() };
    match entry {
        Entry::Plunge => plunge(writer, Point3::at(at, z)),
        Entry::Helix(_) => {
            plunge(writer, Point3::at(at, above))?;
            helix(writer, along(circle))
        }
        Entry::Ramp(_) => {
            plunge(writer, Point3::at(at, above))?;
            match ramp_on {
                RampOn::Loop(course) => ramp(writer, along(course)),
                RampOn::Stretch(course) => zigzag(writer, along(course)),
            }
        }
    }
}

/// A place of a course, the way the cutter runs there and the side of it the air is on.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Meet {
    /// The place.
    pub(crate) at: Point2,
    /// The way the cutter moves along the course there.
    pub(crate) way: Unit2,
    /// The side of the course, looking along `way`, that the air is on.
    pub(crate) air: OffsetSide,
}

impl Meet {
    /// The direction square to the course towards the air, of length one.
    pub(crate) fn to_air(self) -> Vec2 {
        match self.air {
            OffsetSide::Left => self.way.left().get(),
            OffsetSide::Right => -self.way.left().get(),
        }
    }

    /// The way a circle on the side of the air turns, its tangent at the place the way of the course:
    /// counter-clockwise where the air is on the left.
    pub(crate) fn turn(self) -> Winding {
        match self.air {
            OffsetSide::Left => Winding::CounterClockwise,
            OffsetSide::Right => Winding::Clockwise,
        }
    }
}

/// The circle of a helix seen from above: where it begins and ends, its centre and the way it turns.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Turning {
    /// Where the cutter comes onto it and leaves it.
    pub(crate) from: Point2,
    /// Its centre.
    pub(crate) centre: Point2,
    /// The way round.
    pub(crate) turn: Winding,
}

impl Turning {
    /// The circle of `helix` begun at `meet`, its centre towards the air there.
    pub(crate) fn beside(meet: Meet, helix: HelixEntry) -> Turning {
        Turning { from: meet.at, centre: meet.at + meet.to_air() * helix.radius().mm, turn: meet.turn() }
    }

    /// The circle as two halves, a move never turning a whole turn; `None` for a centre at the start.
    pub(crate) fn pieces(self) -> Option<Vec<Piece>> {
        let Turning { from, centre, turn } = self;
        let across = centre + (centre - from);
        let half = |start, end| Arc2::from_ends(centre, Ends2 { start, end }, turn).map(Piece::Arc);
        Some(vec![half(from, across)?, half(across, from)?])
    }
}

/// The straight move down to `to` at the feed into the material.
pub(crate) fn plunge(writer: &mut ToolpathWriter, to: Point3) -> Result<(), MoveRefusal> {
    writer.push(Move::new(MoveKind::Plunge, Motion::Line { to, feed: FeedRef::Plunge })?)
}
