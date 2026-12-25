//! The boring of round holes with an end mill: a helix down from the top of the material to the bottom, a full circle
//! there, the core of a wide hole taken by helices from the middle out, a finishing helix at the size where asked. The
//! one job owned here: holes with their levels -> the moves that bore them, climb or conventional.

use qymcad_curve2::Winding;
use qymcad_math::{Length, Point2, Point3, Vec2, tol};
use qymcad_value::{CountRange, Stride, steps_of};
use serde::{Deserialize, Serialize};

use crate::cut::{fed, rapid, round_inside};
use crate::entry::{Descent, EntrySlope, LEAST_HELIX, Turning, laps, plunge};
use crate::order::shortest_order;
use crate::{
    Direction, EndMill, FeedTable, InputRefusal, Motion, Move, MoveKind, MoveRefusal, SpindleTurn, Toolpath,
    ToolpathWriter,
};

/// A round hole to bore or to thread, in the frame of the setup.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoundAt {
    /// Where its axis stands.
    pub centre: Point2,
    /// Its radius.
    pub radius: Length,
    /// The top of the material over it: the helix starts here.
    pub top: f64,
    /// The level the end of the cutter goes down to.
    pub bottom: f64,
    /// Whether it comes out of the part: a core left standing in it falls out.
    pub end: RoundEnd,
}

/// How a round hole ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoundEnd {
    /// It comes out of the part.
    Through,
    /// It has a floor.
    Blind,
}

/// What a boring takes out of a hole.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BoreClear {
    /// Everything: helices from the middle out, each at most the flat of the cutter wider than the one before.
    Whole,
    /// The wall only: one helix along it; the core falls out of a hole that comes through.
    Wall,
}

/// The levels and the feeds a boring and a thread milling run with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoleLevels {
    /// The level the cutter goes across at between holes.
    pub clearance: f64,
    /// The level it comes down to at a rapid over a hole, above the material.
    pub retract: f64,
    /// The feeds.
    pub feeds: FeedTable,
    /// Where the cutter stands before the first hole: the way between holes is measured from it.
    pub from: Point2,
}

/// What a boring is asked with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoreJob<'a> {
    /// The holes, in any order.
    pub holes: &'a [RoundAt],
    /// The end mill.
    pub tool: EndMill,
    /// How far down one turn of the helix goes.
    pub pitch: Length,
    /// What is taken out.
    pub clear: BoreClear,
    /// Which way the cutter goes round.
    pub direction: Direction,
    /// The way the spindle turns: climb and conventional are told from it.
    pub spindle: SpindleTurn,
    /// The stock the roughing leaves on the wall for a finishing helix at the size; none for no finishing.
    pub finish: Option<Length>,
    /// The levels and the feeds.
    pub levels: HoleLevels,
}

/// Why a boring was not laid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BoreRefusal {
    /// No hole was given.
    NoHoles,
    /// The cutter and the stock left fill the hole: a drill makes it, or a narrower end mill.
    ToolNotNarrower {
        /// The diameter of the cutter.
        tool: Length,
        /// The diameter of the hole.
        hole: Length,
    },
    /// A core would stand on the floor of a blind hole bored along its wall only.
    CoreStands {
        /// The diameter of the hole.
        hole: Length,
    },
    /// The helix is steeper than a cutter goes down on its smallest circle.
    TooSteep {
        /// The pitch asked.
        pitch: Length,
        /// The radius of the smallest circle.
        radius: Length,
    },
    /// More rings than a hole is bored in: a cutter far too narrow for it.
    TooManyRings {
        /// The most.
        most: u32,
    },
    /// More turns than a boring goes down in: a pitch far too fine for its depth.
    TooManyTurns {
        /// The most.
        most: u32,
    },
    /// A value refused as an input.
    Input(InputRefusal),
    /// A move was refused: a fault of the strategy.
    Move(MoveRefusal),
}

/// The most rings a hole is bored in: a cutter of 0.2 mm in a hole of 200 mm takes a thousand; more is a typing slip.
const MOST_RINGS: u32 = 1000;
/// The highest ridge a cutter with no flat leaves on the floor of a hole between two of its rings, mm: under what is
/// felt by a finger; a ball of 6 mm then stands 1.1 mm from ring to ring.
const RIDGE: f64 = 0.05;
/// The rings a hole past the first is bored in.
const RINGS: CountRange = CountRange { min: 1, max: MOST_RINGS };
/// The most turns a boring goes down in, all its holes and rings together: a hundred holes 20 mm deep in three rings
/// at 0.5 mm a turn take 12 000; more is a pitch typed far too fine. A hole 11 mm deep at a pitch of 0.0001 mm took
/// 110 000 turns and 12 GB of memory as they were laid and drawn.
const MOST_TURNS: u32 = 20_000;
/// The turns of a boring.
const TURNS: CountRange = CountRange { min: 1, max: MOST_TURNS };

impl BoreJob<'_> {
    /// THE MOVES OF THE BORING: the holes in the order of the shortest way from `from`; in each the rings the centre of
    /// the cutter goes round - the wall alone, or rings from the middle out at most the flat of the cutter apart (of a
    /// ball, as far as leaves ridges of [`RIDGE`]), the first no wider than it so no core stands - each down a helix of
    /// `pitch` a turn from the top to the bottom, a full circle there, out to the axis along the floor and up; a
    /// finishing ring at the size last where asked.
    ///
    /// # Errors
    ///
    /// [`BoreRefusal::NoHoles`], [`BoreRefusal::ToolNotNarrower`], [`BoreRefusal::CoreStands`],
    /// [`BoreRefusal::TooSteep`], [`BoreRefusal::TooManyRings`], [`BoreRefusal::TooManyTurns`];
    /// [`BoreRefusal::Input`] for a pitch not above zero or a depth past the flutes;
    /// [`BoreRefusal::Move`] for a fault of the strategy.
    pub fn toolpath(&self) -> Result<Toolpath, BoreRefusal> {
        if self.holes.is_empty() {
            return Err(BoreRefusal::NoHoles);
        }
        if !(self.pitch.mm.is_finite() && self.pitch.mm > tol::SAME_POINT.mm) {
            let diameter = self.tool.diameter().length();
            return Err(BoreRefusal::Input(InputRefusal::PitchOutOfRange { pitch: self.pitch, diameter }));
        }
        let levels = self.levels;
        let mut writer = ToolpathWriter::new(levels.feeds);
        // how far down the helices go together, the rings of every hole one after another
        let mut descended = 0.0;
        let places: Vec<Point2> = self.holes.iter().map(|hole| hole.centre).collect();
        for place in shortest_order(&places, levels.from) {
            let Some(hole) = self.holes.get(place) else { continue };
            self.tool.reaches(Length::mm(hole.top - hole.bottom)).map_err(BoreRefusal::Input)?;
            let rings = self.rings(hole)?;
            descended += (hole.top - hole.bottom) * qymcad_value::real(rings.len());
            steps_of(Stride { span: descended, step: self.pitch.mm }, TURNS)
                .ok_or(BoreRefusal::TooManyTurns { most: MOST_TURNS })?;
            for ring in rings {
                bore_ring(
                    &mut writer,
                    &Ring {
                        hole,
                        radius: ring,
                        pitch: self.pitch,
                        turn: round_inside(self.direction, self.spindle),
                        levels,
                    },
                )
                .map_err(BoreRefusal::Move)?;
            }
            writer
                .push(rapid(MoveKind::Retract, Point3::at(hole.centre, levels.clearance)).map_err(BoreRefusal::Move)?)
                .map_err(BoreRefusal::Move)?;
        }
        Ok(writer.finish())
    }

    /// The radii the centre of the cutter goes round in `hole`, the first first.
    fn rings(&self, hole: &RoundAt) -> Result<Vec<f64>, BoreRefusal> {
        let radius = self.tool.radius().mm;
        let stock = self.finish.map_or(0.0, |stock| stock.mm);
        let last = hole.radius.mm - radius - stock;
        if last < LEAST_HELIX.mm {
            return Err(BoreRefusal::ToolNotNarrower {
                tool: self.tool.diameter().length(),
                hole: Length::mm(2.0 * hole.radius.mm),
            });
        }
        let RingsApart { first, step } = self.apart();
        let mut rings = match self.clear {
            BoreClear::Wall => {
                if hole.end == RoundEnd::Blind && last - self.clears() > tol::SAME_POINT.mm {
                    return Err(BoreRefusal::CoreStands { hole: Length::mm(2.0 * hole.radius.mm) });
                }
                vec![last]
            }
            BoreClear::Whole => {
                let first = last.min(first);
                if last - first <= tol::SAME_POINT.mm {
                    vec![last]
                } else {
                    let stride = Stride { span: last - first, step };
                    let count = steps_of(stride, RINGS).ok_or(BoreRefusal::TooManyRings { most: MOST_RINGS })?;
                    let apart = (last - first) / f64::from(count);
                    (0..=count).map(|ring| first + apart * f64::from(ring)).collect()
                }
            }
        };
        if self.finish.is_some() {
            rings.push(hole.radius.mm - radius);
        }
        let smallest = rings.first().copied().unwrap_or(last);
        let slope = (self.pitch.mm / (core::f64::consts::TAU * smallest)).atan().to_degrees();
        if slope > *EntrySlope::takes_degrees().end() {
            return Err(BoreRefusal::TooSteep { pitch: self.pitch, radius: Length::mm(smallest) });
        }
        Ok(rings)
    }

    /// How far from its middle the cutter cuts a floor to within [`RIDGE`]: its flat, and past it as far as the round
    /// of its corner rises by that; the whole radius of a flat end.
    fn clears(&self) -> f64 {
        let corner = self.tool.corner().mm;
        let ridge = RIDGE.min(corner);
        self.tool.flat_radius().mm + (ridge * (2.0 * corner - ridge)).sqrt()
    }

    /// How far out the first ring stands and how far apart the others are: the flat of the cutter. One of no flat to
    /// speak of - a ball - has the first ring as far from the axis as it clears ([`BoreJob::clears`]), the next ones
    /// twice that apart, each cutting its half between two.
    fn apart(&self) -> RingsApart {
        let flat = self.tool.flat_radius().mm;
        if flat >= LEAST_HELIX.mm {
            return RingsApart { first: flat, step: flat };
        }
        let half = self.clears().max(LEAST_HELIX.mm);
        RingsApart { first: half, step: 2.0 * half }
    }
}

/// How the rings of a hole stand, mm.
struct RingsApart {
    /// The most radius of the first.
    first: f64,
    /// The most from one to the next.
    step: f64,
}

/// One ring of a hole: the circle its centre goes round, the pitch, the way round and the levels.
struct Ring<'a> {
    hole: &'a RoundAt,
    radius: f64,
    pitch: Length,
    turn: Winding,
    levels: HoleLevels,
}

/// THE MOVES OF ONE RING: across at the clearance to over its start, down at a rapid to the retract plane and at the
/// feed to the top, a helix down to the bottom, a full circle there, along the floor to the axis and up to the retract
/// plane.
fn bore_ring(writer: &mut ToolpathWriter, ring: &Ring<'_>) -> Result<(), MoveRefusal> {
    let Ring { hole, radius, pitch, turn, levels } = *ring;
    let start = hole.centre + Vec2 { x: radius, y: 0.0 };
    let turning = Turning { from: start, centre: hole.centre, turn };
    let Some(circle) = turning.pieces() else { return Ok(()) };
    let lap = core::f64::consts::TAU * radius;
    writer.push(rapid(MoveKind::Rapid, Point3::at(start, levels.clearance))?)?;
    writer.push(rapid(MoveKind::Rapid, Point3::at(start, levels.retract))?)?;
    plunge(writer, Point3::at(start, hole.top))?;
    // the slope a descent carries is not read by its laps: the pitch is
    let descent = Descent { course: &circle, above: hole.top, z: hole.bottom, slope: EntrySlope::DEFAULT };
    laps(writer, descent, pitch.mm / lap)?;
    for piece in &circle {
        writer.push(fed(MoveKind::Cut, *piece, hole.bottom)?)?;
    }
    let axis = Point3::at(hole.centre, hole.bottom);
    writer.push(Move::new(MoveKind::LeadOut, Motion::Line { to: axis, feed: crate::FeedRef::Cut })?)?;
    writer.push(rapid(MoveKind::Retract, Point3::at(hole.centre, levels.retract))?)
}
