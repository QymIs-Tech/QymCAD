//! The moves every strategy lays alike: the way round a loop for a cutter standing on a side of it, a rapid, a fed
//! move along a piece at a level, and one pass - down from above or on down the course from the pass above it, along,
//! and up or left down for the pass below. The one job owned here: what the profile and the pocket share, laid one
//! way.

use qymcad_curve2::{Closure, OffsetSide, Winding};
use qymcad_math::{Point2, Point3};

use crate::compensation::CompSide;
use crate::entry::{Descent, Entry, RampOn, WayDown, go_down, plunge};
use crate::piece::{Piece, turn_of};
use crate::tabs::{Cut, Forward, Stood, TabWay, Tabbed, forward_over, over_tabs};
use crate::{
    ArcTo, Direction, FeedRef, Heights, InputRefusal, Motion, Move, MoveKind, MoveRefusal, SpindleTurn, StepDown,
    ToolpathWriter,
};

/// Whether the cutter runs a chain along its own way or against it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Way {
    /// Along the chain.
    Along,
    /// Against the chain.
    Against,
}

/// Where the cutter's centre stands relative to the chain it is laid from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stand {
    /// Beside the chain, on a side looking along it.
    Beside(OffsetSide),
    /// On the chain.
    Over,
}

impl Stand {
    /// The side of the motion away from the chain, the cutter run `way` of it; `None` for one run on the chain.
    pub(crate) fn air(self, way: Way) -> Option<OffsetSide> {
        match self {
            Stand::Over => None,
            Stand::Beside(side) => Some(match way {
                Way::Along => side,
                Way::Against => side.other(),
            }),
        }
    }
}

/// THE WAY ROUND for the cutter standing `stand` of the loop it is laid from: climb with a clockwise spindle keeps the
/// cutter on the left of its motion, so a cutter left of its chain runs along it.
pub(crate) fn way_round(direction: Direction, spindle: SpindleTurn, stand: Stand) -> Way {
    let climb_way = match stand {
        Stand::Beside(OffsetSide::Left) | Stand::Over => Way::Along,
        Stand::Beside(OffsetSide::Right) => Way::Against,
    };
    let turned = match (direction, spindle) {
        (Direction::Climb, SpindleTurn::Clockwise) | (Direction::Conventional, SpindleTurn::CounterClockwise) => {
            Way::Along
        }
        (Direction::Conventional, SpindleTurn::Clockwise) | (Direction::Climb, SpindleTurn::CounterClockwise) => {
            Way::Against
        }
    };
    match (climb_way, turned) {
        (Way::Along, Way::Along) | (Way::Against, Way::Against) => Way::Along,
        (Way::Along, Way::Against) | (Way::Against, Way::Along) => Way::Against,
    }
}

/// THE WAY ROUND A CIRCLE CUT FROM INSIDE, the material outside it and the spindle turning `spindle` ([`way_round`]
/// with the cutter left of the wall laid counter-clockwise): climb goes counter-clockwise with the spindle clockwise,
/// clockwise with it turning the other way.
pub(crate) fn round_inside(direction: Direction, spindle: SpindleTurn) -> Winding {
    round_from(direction, spindle, OffsetSide::Left)
}

/// The way round a circle cut from outside, the material inside it: the other way than from inside.
pub(crate) fn round_outside(direction: Direction, spindle: SpindleTurn) -> Winding {
    round_from(direction, spindle, OffsetSide::Right)
}

/// The way round a wall laid counter-clockwise, the cutter standing on the side `stands` of it.
fn round_from(direction: Direction, spindle: SpindleTurn, stands: OffsetSide) -> Winding {
    match way_round(direction, spindle, Stand::Beside(stands)) {
        Way::Along => Winding::CounterClockwise,
        Way::Against => Winding::Clockwise,
    }
}

/// The material of one pass: from the level the pass before left to its own.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Layer {
    /// The level the material stands at: the top of the cut, or the level of the pass before.
    pub(crate) above: f64,
    /// The level of the pass.
    pub(crate) z: f64,
}

/// THE LAYERS OF A CUT, from the top down: the levels of [`Heights::levels`], each with the one above it.
///
/// # Errors
///
/// The refusal of [`Heights::levels`].
pub(crate) fn layers(heights: Heights, step: StepDown) -> Result<Vec<Layer>, InputRefusal> {
    let mut above = heights.top();
    let levels = heights.levels(step)?.into_iter();
    Ok(levels.map(|z| Layer { above: std::mem::replace(&mut above, z), z }).collect())
}

/// One pass at a level: where it goes down and comes up, the leads and the course it is fed along, its layer, how it
/// enters the material and the heights it goes down from and up to.
pub(crate) struct Pass<'a> {
    /// Where the cutter goes down.
    pub(crate) down: Point2,
    /// That place, when it is cut already to the level of the pass, beside the start of the course; `None` where the
    /// cutter makes its own way down.
    pub(crate) lane: Option<Point2>,
    /// Where it rises.
    pub(crate) up: Point2,
    /// The circle of the helix it goes down by, begun where it goes down; none for another way down.
    pub(crate) circle: &'a [Piece],
    /// The pieces that bring it onto the course.
    pub(crate) lead_in: &'a [Piece],
    /// The course cut.
    pub(crate) course: Cut<'a>,
    /// The pieces that take it off the course.
    pub(crate) lead_out: &'a [Piece],
    /// The layer it cuts.
    pub(crate) layer: Layer,
    /// Whether the course comes back to where it begins.
    pub(crate) closure: Closure,
    /// How it enters the material.
    pub(crate) entry: Entry,
    /// The heights of the cut: the retract plane it rises to, the feed height it feeds from.
    pub(crate) heights: Heights,
    /// What the controller is told of the radius along the leads and the course; `None` for nothing.
    pub(crate) told: Option<PassTold<'a>>,
    /// How the cutter comes to the pass.
    pub(crate) comes: Comes<'a>,
    /// How it leaves the pass.
    pub(crate) leaves: Leaves,
}

/// How the cutter comes to a pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Comes<'a> {
    /// From over its start at the retract plane, down into the material by the way down, led onto the course.
    FromAbove,
    /// Down the closed course itself, free of tabs, from where the pass above ended on it at its level: its start.
    Along {
        /// The course, whole at the level of the pass.
        course: &'a [Piece],
    },
}

/// How the cutter leaves a pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Leaves {
    /// Led off the course, up to the retract plane.
    Up,
    /// Where the course ends, at its level, for the pass below to go on down from.
    Down,
}

/// What the controller is told along the leads and the course of a pass: the side it compensates on, and the line of
/// the part where the radius is left to it.
#[derive(Clone, Copy)]
pub(crate) struct PassTold<'a> {
    /// The side.
    pub(crate) side: CompSide,
    /// The line told in place of the leads and the course; `None` where the centre itself is told.
    pub(crate) line: Option<ToldLine<'a>>,
}

/// The line of the part a controller is told in place of the centre: its lead in, beginning where the centre's does,
/// its course with the tabs of the centre, and its lead out, ending where the centre's does.
#[derive(Clone, Copy)]
pub(crate) struct ToldLine<'a> {
    /// The lead in.
    pub(crate) lead_in: &'a [Piece],
    /// The course.
    pub(crate) course: &'a [Piece],
    /// The course parted at the tabs of the centre; `None` for none.
    pub(crate) tabbed: Option<&'a Tabbed>,
    /// The lead out.
    pub(crate) lead_out: &'a [Piece],
}

/// THE MOVES OF ONE PASS: the way to its level ([`Pass::comes`]), the course cut level, and the way off it
/// ([`Pass::leaves`]). From above it is a rapid over its start at the retract plane and the way down into the material;
/// on from the pass above it goes down the course itself ([`down_along`]). Up it is led off the course and rises to the
/// retract plane over its end; left down it stays where the course ends, for the pass below. Straight down it goes to
/// its level and is led onto the course there; by a helix and by a ramp it comes down to the level above, where the
/// pass before cut, and goes on down round the circle of the helix or there and back along the lead, then is led onto
/// the course at its level. A ramp with no lead goes down along the course - round it, or there and back along one that
/// does not close; over tabs along every stretch between two of them by itself. Where the way beside the start is cut
/// already ([`Pass::lane`]) it goes straight down there and across to the start.
///
/// Told to the controller ([`Pass::told`]), compensation goes on along the first piece of the lead in and off along the
/// last piece of the lead out, both straight; the line of the part told in their place is kept with the span.
pub(crate) fn pass(writer: &mut ToolpathWriter, pass: &Pass<'_>) -> Result<(), MoveRefusal> {
    let z = pass.layer.z;
    let stood = match pass.comes {
        Comes::FromAbove => from_above(writer, pass)?,
        Comes::Along { course } => down_along(writer, pass, course)?,
    };
    match pass.course {
        Cut::Free(pieces) => run(writer, Along { kind: MoveKind::Cut, pieces, z })?,
        Cut::OverTabs(tabbed) => {
            let way = if pass.told.is_some() { TabWay::Forward } else { TabWay::ThereAndBack };
            over_tabs(writer, tabbed, pass.layer, Stood { level: stood, slope: pass.entry.slope(), way })?;
        }
    }
    match pass.leaves {
        Leaves::Down => Ok(()),
        Leaves::Up => up(writer, pass),
    }
}

/// The way of `pass` from over its start at the retract plane down into the material and onto its course, compensation
/// gone on where it is told; the level the cutter stands at then.
fn from_above(writer: &mut ToolpathWriter, pass: &Pass<'_>) -> Result<f64, MoveRefusal> {
    down_over(writer, pass.down, pass.heights)?;
    let stood = onto_course(writer, pass)?;
    led_on(writer, LeadRun { pieces: pass.lead_in, z: pass.layer.z, told: pass.told })?;
    Ok(stood)
}

/// A lead run level, with what the controller is told along its course.
#[derive(Clone, Copy)]
pub(crate) struct LeadRun<'a> {
    /// The pieces of the lead.
    pub(crate) pieces: &'a [Piece],
    /// The level.
    pub(crate) z: f64,
    /// What is told; `None` for nothing.
    pub(crate) told: Option<PassTold<'a>>,
}

/// The lead in `lead` run onto its course, compensation gone on along the first piece of it where it is told.
pub(crate) fn led_on(writer: &mut ToolpathWriter, lead: LeadRun<'_>) -> Result<(), MoveRefusal> {
    let LeadRun { pieces, z, told } = lead;
    if let Some(told) = told {
        writer.compensate(told.side)?;
    }
    run(writer, Along { kind: MoveKind::LeadIn, pieces, z })
}

/// The lead out `lead` run off its course, compensation gone off along the last piece of it where it is told, and the
/// line of the part told in place of the centre since it went on.
pub(crate) fn led_off(writer: &mut ToolpathWriter, lead: LeadRun<'_>) -> Result<(), MoveRefusal> {
    let LeadRun { pieces, z, told } = lead;
    let split = pieces.len().saturating_sub(1);
    let before = pieces.get(..split).unwrap_or_default();
    let last = pieces.get(split..).unwrap_or_default();
    run(writer, Along { kind: MoveKind::LeadOut, pieces: before, z })?;
    if told.is_some() {
        writer.cancel()?;
    }
    run(writer, Along { kind: MoveKind::LeadOut, pieces: last, z })?;
    match told.and_then(|told| told.line) {
        Some(line) => writer.tell(told_moves(line, z)?),
        None => Ok(()),
    }
}

/// The way of `pass` off its course and up to the retract plane over its end.
fn up(writer: &mut ToolpathWriter, pass: &Pass<'_>) -> Result<(), MoveRefusal> {
    led_off(writer, LeadRun { pieces: pass.lead_out, z: pass.layer.z, told: pass.told })?;
    writer.push(rapid(MoveKind::Retract, Point3::at(pass.up, pass.heights.retract()))?)
}

/// THE WAY DOWN OF A PASS FROM THE ONE ABOVE IT along the closed `course`, the cutter standing where that one ended on
/// it, at its level - its start: round it by the slope of the way down, or straight down for a cutter that cuts at its
/// point; the level it stands at then.
fn down_along(writer: &mut ToolpathWriter, pass: &Pass<'_>, course: &[Piece]) -> Result<f64, MoveRefusal> {
    let Layer { above, z } = pass.layer;
    let descent = Descent { course, above, z, slope: pass.entry.slope() };
    down_round(
        writer,
        pass.entry,
        LoopDown { descent, start: course.first().map_or(pass.down, |first| first.start()) },
    )?;
    Ok(z)
}

/// THE WAY DOWN ROUND A CLOSED LOOP CUT AT THE LEVEL ABOVE, the cutter standing at its start there: round it by the
/// slope of `entry`, or straight down at its start for a cutter that cuts at its point - the way a cutter that stays
/// down between levels goes on, in a contour and in a pocket alike.
pub(crate) fn down_round(writer: &mut ToolpathWriter, entry: Entry, down: LoopDown<'_>) -> Result<(), MoveRefusal> {
    let LoopDown { descent, start } = down;
    match entry {
        Entry::Plunge => plunge(writer, Point3::at(start, descent.z)),
        Entry::Ramp(_) | Entry::Helix(_) => crate::entry::ramp(writer, descent),
    }
}

/// A closed loop to go down round: the descent along it, and its start, where a cutter that cuts at its point goes
/// straight down.
#[derive(Clone, Copy)]
pub(crate) struct LoopDown<'a> {
    /// The descent along the loop.
    pub(crate) descent: Descent<'a>,
    /// The start of the loop, where the cutter stands.
    pub(crate) start: Point2,
}

/// The moves of the line `line` told at the level `z`, over its tabs where the pass goes under their tops.
fn told_moves(line: ToldLine<'_>, z: f64) -> Result<Vec<Move>, MoveRefusal> {
    let level = |along: Along<'_>| {
        let Along { kind, pieces, z } = along;
        pieces.iter().map(|piece| fed(kind, *piece, z)).collect::<Result<Vec<Move>, MoveRefusal>>()
    };
    let mut moves = level(Along { kind: MoveKind::LeadIn, pieces: line.lead_in, z })?;
    moves.extend(match line.tabbed.filter(|tabbed| tabbed.under(z)) {
        Some(tabbed) => forward_over(tabbed, Forward { stood: z, z })?,
        None => level(Along { kind: MoveKind::Cut, pieces: line.course, z })?,
    });
    moves.extend(level(Along { kind: MoveKind::LeadOut, pieces: line.lead_out, z })?);
    Ok(moves)
}

/// The way down of `pass` from over its start onto its course; the level the cutter stands at then.
fn onto_course(writer: &mut ToolpathWriter, pass: &Pass<'_>) -> Result<f64, MoveRefusal> {
    let Layer { above, z } = pass.layer;
    let start = pass.lead_in.first().map(|piece| piece.start()).or_else(|| pass.course.start());
    if let (Some(lane), Some(start)) = (pass.lane, start) {
        plunge(writer, Point3::at(lane, z))?;
        let across = Motion::Line { to: Point3::at(start, z), feed: FeedRef::Cut };
        writer.push(Move::new(MoveKind::LeadIn, across)?)?;
    } else {
        let ramp_on = match (pass.lead_in, pass.course, pass.closure) {
            ([], Cut::OverTabs(_), _) if matches!(pass.entry, Entry::Ramp(_)) => {
                // the ramp goes down along the stretches between the tabs
                plunge(writer, Point3::at(pass.down, above))?;
                return Ok(above);
            }
            ([], Cut::Free(course), Closure::Closed) => RampOn::Loop(course),
            ([], Cut::Free(course), Closure::Open) => RampOn::Stretch(course),
            (lead, _, _) => RampOn::Stretch(lead),
        };
        go_down(writer, WayDown { at: pass.down, above, z, entry: pass.entry, circle: pass.circle, ramp_on })?;
    }
    Ok(z)
}

/// Pieces fed level as one kind of move.
#[derive(Clone, Copy)]
pub(crate) struct Along<'a> {
    /// The kind of every move along them.
    pub(crate) kind: MoveKind,
    /// The pieces, in the order run.
    pub(crate) pieces: &'a [Piece],
    /// The level.
    pub(crate) z: f64,
}

/// The fed moves of `along`, piece after piece.
pub(crate) fn run(writer: &mut ToolpathWriter, along: Along<'_>) -> Result<(), MoveRefusal> {
    along.pieces.iter().try_for_each(|piece| writer.push(fed(along.kind, *piece, along.z)?))
}

/// THE WAY THROUGH THE AIR ONTO `at`, whatever cuts there: across at the retract plane and down at a rapid to the feed
/// height, where the cutter feeds from; the second move drops out where the two are one height.
pub(crate) fn down_over(writer: &mut ToolpathWriter, at: Point2, heights: Heights) -> Result<(), MoveRefusal> {
    writer.push(rapid(MoveKind::Rapid, Point3::at(at, heights.retract()))?)?;
    writer.push(rapid(MoveKind::Rapid, Point3::at(at, heights.feed()))?)
}

/// A rapid of `kind` to `to`.
pub(crate) fn rapid(kind: MoveKind, to: Point3) -> Result<Move, MoveRefusal> {
    Move::new(kind, Motion::Rapid { to })
}

/// The fed move of `kind` along `piece` to the level `z`: a ramp at the feed into the material, any other at the
/// cutting feed.
pub(crate) fn fed(kind: MoveKind, piece: Piece, z: f64) -> Result<Move, MoveRefusal> {
    let feed = if kind == MoveKind::Ramp { FeedRef::Plunge } else { FeedRef::Cut };
    let to = Point3::at(piece.end(), z);
    let motion = match piece {
        Piece::Line(_) => Motion::Line { to, feed },
        Piece::Arc(arc) => Motion::Arc { arc: ArcTo { to, centre: arc.centre, turn: turn_of(arc) }, feed },
    };
    Move::new(kind, motion)
}
