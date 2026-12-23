//! The milling of a thread with a thread mill: into each hole along its axis, or down beside a rod, onto the circle of
//! the thread by an arc from there, round a helix of the pitch, off by an arc back, in passes ever deeper into the
//! wall. The one job owned here: threads with their levels -> the moves that mill them, the way round and up or down
//! by the hand of the thread and the direction of the cut.

use qymcad_curve2::thread::{Hand, ThreadSide};
use qymcad_curve2::{Arc2, Ends2, Winding};
use qymcad_math::{Length, Point2, Point3, Vec2, tol};
use qymcad_value::{CountRange, Stride, steps_of};

use crate::cut::{fed, rapid, round_inside, round_outside};
use crate::entry::{LEAST_HELIX, Turning, plunge};
use crate::order::shortest_order;
use crate::piece::Piece;
use crate::{
    Direction, HoleLevels, InputRefusal, MoveKind, MoveRefusal, SpindleTurn, ThreadMill, Toolpath, ToolpathWriter,
};

/// A thread to mill, in the frame of the setup.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadAt {
    /// Where its axis stands.
    pub centre: Point2,
    /// Whether it is cut in a hole or on a rod.
    pub side: ThreadSide,
    /// The diameter the tips of the teeth go to: the major one of a thread in a hole, the minor one on a rod.
    pub tips: Length,
    /// The diameter of the hole or of the rod before the thread.
    pub blank: Length,
    /// The mouth of the hole, the top of the rod: the thread runs up to it.
    pub top: f64,
    /// The lowest the end of the cutter goes: its lowest tooth stands over it by its tip
    /// ([`crate::ThreadMillSize::tip`]).
    pub bottom: f64,
}

/// What a thread milling is asked with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadMillJob<'a> {
    /// The threads, in any order.
    pub threads: &'a [ThreadAt],
    /// The thread mill.
    pub tool: ThreadMill,
    /// The pitch of the thread.
    pub pitch: Length,
    /// Its hand.
    pub hand: Hand,
    /// Which way the cutter goes round.
    pub direction: Direction,
    /// The way the spindle turns: climb and conventional are told from it, the hand of the thread kept whichever.
    pub spindle: SpindleTurn,
    /// In how many passes the teeth go into the wall, the last at the full depth: one or more.
    pub passes: u32,
    /// The levels and the feeds.
    pub levels: HoleLevels,
}

/// Why a thread milling was not laid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ThreadRefusal {
    /// No thread was given.
    NoThreads,
    /// The cutter does not go into the hole, or its centre has no circle to go round at the full depth.
    CutterTooWide {
        /// The diameter of the cutter.
        cutter: Length,
        /// The diameter of the hole.
        hole: Length,
    },
    /// The thread is no deeper than the hole: its major diameter is not past the hole.
    NoDepth {
        /// The major diameter.
        major: Length,
        /// The diameter of the hole.
        hole: Length,
    },
    /// The thread goes nowhere into the rod: its minor diameter is not under the rod.
    RodTooThin {
        /// The minor diameter.
        minor: Length,
        /// The diameter of the rod.
        rod: Length,
    },
    /// The end of the cutter fills the hole before its lowest tooth comes to the mouth.
    TipFillsHole {
        /// How far under its teeth the end of the cutter stands.
        tip: Length,
        /// How deep the end goes.
        depth: Length,
    },
    /// No pass, or more than a thread is milled in.
    PassesOutOfRange {
        /// The passes asked.
        passes: u32,
        /// The most.
        most: u32,
    },
    /// More turns than a thread is milled in: a pitch far too fine for its length.
    TooManyTurns {
        /// The most.
        most: u32,
    },
    /// A value refused as an input.
    Input(InputRefusal),
    /// A move was refused: a fault of the strategy.
    Move(MoveRefusal),
}

/// The most turns of one thread: a thread of 0.2 mm pitch 200 mm long.
const MOST_TURNS: u32 = 1000;
/// The turns or steps a thread is milled in.
const TURNS: CountRange = CountRange { min: 1, max: MOST_TURNS };

/// How far off a rod the cutter goes down beside it: past the roughness of a sawn or a roughed bar.
const OFF_ROD: f64 = 1.0;

/// Which way along the axis the cutter goes while it goes round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Along {
    /// From the bottom up.
    Up,
    /// From the top down.
    Down,
}

/// THE WAY ALONG THE AXIS a thread of `hand` is milled going round `turn`, whichever way the spindle turns: a
/// right-hand thread rises counter-clockwise, so going round counter-clockwise the cutter goes up and clockwise down;
/// a left-hand one the other way.
fn along(hand: Hand, turn: Winding) -> Along {
    let rises = match turn {
        Winding::CounterClockwise => Along::Up,
        Winding::Clockwise => Along::Down,
    };
    match hand {
        Hand::Right => rises,
        Hand::Left => match rises {
            Along::Up => Along::Down,
            Along::Down => Along::Up,
        },
    }
}

impl ThreadMillJob<'_> {
    /// The most passes into the wall: ten, past the passes a hard steel asks of a coarse pitch.
    pub const MOST_PASSES: u32 = 10;

    /// THE MOVES OF THE THREAD MILLING: the threads in the order of the shortest way from `from`; in each, pass after
    /// pass deeper into the wall, the last at the major diameter, the length of the thread in steps of as many pitches
    /// as the cutter has rows - each down the axis of a hole or a millimetre off a rod, an arc onto the circle a
    /// quarter of a pitch along the axis, one turn of one pitch along it, which its rows cut all at once, an arc back a
    /// quarter of a pitch further, its end never below the bottom asked - and up out of the hole. The levels are those
    /// of the end of the cutter; the thread runs from its lowest tooth there up to the mouth.
    ///
    /// # Errors
    ///
    /// [`ThreadRefusal::NoThreads`], [`ThreadRefusal::CutterTooWide`], [`ThreadRefusal::NoDepth`],
    /// [`ThreadRefusal::RodTooThin`], [`ThreadRefusal::TipFillsHole`], [`ThreadRefusal::PassesOutOfRange`],
    /// [`ThreadRefusal::TooManyTurns`]; [`ThreadRefusal::Input`] for a pitch not of the cutter or a thread deeper than
    /// it reaches; [`ThreadRefusal::Move`] for a fault of the strategy.
    pub fn toolpath(&self) -> Result<Toolpath, ThreadRefusal> {
        if self.threads.is_empty() {
            return Err(ThreadRefusal::NoThreads);
        }
        if !(1..=Self::MOST_PASSES).contains(&self.passes) {
            return Err(ThreadRefusal::PassesOutOfRange { passes: self.passes, most: Self::MOST_PASSES });
        }
        let rows = self.tool.rows_for(self.pitch).map_err(ThreadRefusal::Input)?;
        let levels = self.levels;
        let mut writer = ToolpathWriter::new(levels.feeds);
        let places: Vec<Point2> = self.threads.iter().map(|thread| thread.centre).collect();
        for place in shortest_order(&places, levels.from) {
            let Some(thread) = self.threads.get(place) else { continue };
            self.mill_thread(&mut writer, &OneThread { thread, rows })?;
        }
        Ok(writer.finish())
    }

    /// The moves of one thread: in from the clearance over where it goes down, pass after pass in steps along it, out
    /// to the clearance.
    fn mill_thread(&self, writer: &mut ToolpathWriter, one: &OneThread<'_>) -> Result<(), ThreadRefusal> {
        let OneThread { thread, rows } = *one;
        let levels = self.levels;
        self.tool.reaches(Length::mm(thread.top - thread.bottom)).map_err(ThreadRefusal::Input)?;
        let Rounding { full, stands, turn, lead } = self.rounding(thread)?;
        // from the wall of the blank to the full depth: outward into a hole, inward into a rod
        let depth = (thread.tips.mm - thread.blank.mm) / 2.0;
        let way = along(self.hand, turn);
        let step = self.pitch.mm * f64::from(rows);
        let tip = self.tool.size().tip;
        let threaded = thread.top - thread.bottom - tip.mm;
        if tip.mm > 0.0 && threaded <= tol::SAME_POINT.mm {
            return Err(ThreadRefusal::TipFillsHole { tip, depth: Length::mm(thread.top - thread.bottom) });
        }
        let count =
            steps_of(Stride { span: threaded, step }, TURNS).ok_or(ThreadRefusal::TooManyTurns { most: MOST_TURNS })?;
        rapid_to(writer, MoveKind::Rapid, Point3::at(stands, levels.clearance))?;
        rapid_to(writer, MoveKind::Rapid, Point3::at(stands, levels.retract))?;
        for pass in 1..=self.passes {
            let short = depth * (1.0 - f64::from(pass) / f64::from(self.passes));
            let radius = full - short;
            for at in 0..count {
                let steps_up = match way {
                    Along::Up => at,
                    Along::Down => count - 1 - at,
                };
                let low = thread.bottom + step * f64::from(steps_up);
                let turnings = Turns { centre: thread.centre, stands, radius, low, pitch: self.pitch, turn, lead, way };
                mill_step(writer, &turnings).map_err(ThreadRefusal::Move)?;
            }
        }
        rapid_to(writer, MoveKind::Retract, Point3::at(stands, levels.clearance))
    }

    /// How the cutter goes round `thread`, which it cuts into and has room for.
    fn rounding(&self, thread: &ThreadAt) -> Result<Rounding, ThreadRefusal> {
        let ThreadAt { centre, side, tips, blank, .. } = *thread;
        let cutter = self.tool.size().diameter;
        let radius = self.tool.radius().mm;
        match side {
            ThreadSide::Internal => {
                if tips.mm <= blank.mm + tol::SAME_POINT.mm {
                    return Err(ThreadRefusal::NoDepth { major: tips, hole: blank });
                }
                let full = tips.mm / 2.0 - radius;
                if cutter.mm >= blank.mm - tol::SAME_POINT.mm || full < LEAST_HELIX.mm {
                    return Err(ThreadRefusal::CutterTooWide { cutter, hole: blank });
                }
                let turn = round_inside(self.direction, self.spindle);
                Ok(Rounding { full, stands: centre, turn, lead: turn })
            }
            ThreadSide::External => {
                if tips.mm >= blank.mm - tol::SAME_POINT.mm {
                    return Err(ThreadRefusal::RodTooThin { minor: tips, rod: blank });
                }
                let turn = round_outside(self.direction, self.spindle);
                // an arc coming from outside onto a circle at its tangent turns the other way than the circle
                let lead = turn.turned_over();
                let stands = centre + Vec2 { x: blank.mm / 2.0 + radius + OFF_ROD, y: 0.0 };
                Ok(Rounding { full: tips.mm / 2.0 + radius, stands, turn, lead })
            }
        }
    }
}

/// A straight move of `kind` at the rapid rate to `to`.
fn rapid_to(writer: &mut ToolpathWriter, kind: MoveKind, to: Point3) -> Result<(), ThreadRefusal> {
    writer.push(rapid(kind, to).map_err(ThreadRefusal::Move)?).map_err(ThreadRefusal::Move)
}

/// How the cutter goes round a thread: the radius its centre goes round at the full depth, where it goes down before
/// its lead-in and comes back to after its lead-out, the way round, and the way its leads turn.
#[derive(Clone, Copy)]
struct Rounding {
    full: f64,
    stands: Point2,
    turn: Winding,
    lead: Winding,
}

/// One thread to mill, with the rows of the cutter that fit its pitch.
#[derive(Clone, Copy)]
struct OneThread<'a> {
    thread: &'a ThreadAt,
    rows: u32,
}

/// One step of a thread: the circle the centre goes round and where it goes down, the level of the end of the cutter
/// at the lower end of the step, the pitch, the way round, the way the leads turn and the way along the axis.
#[derive(Clone, Copy)]
struct Turns {
    centre: Point2,
    stands: Point2,
    radius: f64,
    low: f64,
    pitch: Length,
    turn: Winding,
    lead: Winding,
    way: Along,
}

/// THE MOVES OF ONE STEP, the end of the cutter never below `low`: from where it goes down an arc onto the circle, a
/// quarter of a pitch along the axis; one whole turn, half a pitch along it a half turn - the rows of the cutter cut as
/// many pitches at once; an arc back, a quarter of a pitch further. Every step starts its turn at one place of the
/// circle and its levels differ by whole pitches, so the turns of all steps lie on one helix.
fn mill_step(writer: &mut ToolpathWriter, step: &Turns) -> Result<(), MoveRefusal> {
    let Turns { centre, stands, radius, low, pitch, turn, lead, way } = *step;
    let quarter = pitch.mm / 4.0;
    // the arcs and the turn go a quarter, a pitch and a quarter along the axis: from `low` up, or down to it
    let sign = match way {
        Along::Up => 1.0,
        Along::Down => -1.0,
    };
    let mut z = match way {
        Along::Up => low,
        Along::Down => low + pitch.mm + 2.0 * quarter,
    };
    let start = centre + Vec2 { x: radius, y: 0.0 };
    plunge(writer, Point3::at(stands, z))?;
    z += sign * quarter;
    if let Some(arc) = lead_arc(Ends2 { start: stands, end: start }, lead) {
        writer.push(fed(MoveKind::LeadIn, arc, z)?)?;
    }
    let Some(circle) = (Turning { from: start, centre, turn }).pieces() else { return Ok(()) };
    for half in &circle {
        z += sign * pitch.mm / 2.0;
        writer.push(fed(MoveKind::Cut, *half, z)?)?;
    }
    z += sign * quarter;
    if let Some(arc) = lead_arc(Ends2 { start, end: stands }, lead) {
        writer.push(fed(MoveKind::LeadOut, arc, z)?)?;
    }
    Ok(())
}

/// The half circle between `ends` turning `turn`: on the circle whose diameter they are, tangent at the circle of the
/// thread where it meets it. `None` for ends at one place.
fn lead_arc(ends: Ends2, turn: Winding) -> Option<Piece> {
    let middle = ends.start + (ends.end - ends.start) * 0.5;
    Arc2::from_ends(middle, ends, turn).map(Piece::Arc)
}
