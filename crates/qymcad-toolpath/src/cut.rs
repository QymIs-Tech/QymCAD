//! The moves and the checks every strategy lays alike: how far the centre keeps from a
//! wall, the way round a loop for a cutter standing on a side of it, a rapid, a fed move along a piece at a level, and
//! one pass down, along and up. The one job owned here: what the profile and the pocket share, laid one way.

use qymcad_curve2::OffsetSide;
use qymcad_math::{Length, Point2, Point3, tol};

use crate::entry::{Descent, Entry, plunge, ramp};
use crate::piece::{Piece, turn_of};
use crate::tabs::{Cut, over_tabs};
use crate::{
    ArcTo, Direction, FeedRef, FlatEndMill, Heights, InputRefusal, Motion, Move, MoveKind, MoveRefusal, SpindleTurn,
    StepDown, ToolpathWriter,
};

/// How far the centre of `tool` keeps from a wall it cuts beside, leaving `stock` on it: its radius and the stock, mm.
///
/// # Errors
///
/// [`InputRefusal::NotFinite`] for a stock not finite; [`InputRefusal::StockPastTool`] for a stock that takes the
/// centre onto the wall or past it.
pub(crate) fn keep_beside(tool: FlatEndMill, stock: Length) -> Result<f64, InputRefusal> {
    if !stock.mm.is_finite() {
        return Err(InputRefusal::NotFinite);
    }
    let keep = tool.radius().mm + stock.mm;
    if keep <= tol::SAME_POINT.mm {
        return Err(InputRefusal::StockPastTool { stock, radius: tool.radius() });
    }
    Ok(keep)
}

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
/// enters the material and the retract plane it goes down from and up to.
pub(crate) struct Pass<'a> {
    /// Where the cutter goes down.
    pub(crate) down: Point2,
    /// Where it rises.
    pub(crate) up: Point2,
    /// The pieces that bring it onto the course; none for a ramp.
    pub(crate) lead_in: &'a [Piece],
    /// The course cut.
    pub(crate) course: Cut<'a>,
    /// The pieces that take it off the course.
    pub(crate) lead_out: &'a [Piece],
    /// The layer it cuts.
    pub(crate) layer: Layer,
    /// How it enters the material: a ramp asks a closed course.
    pub(crate) entry: Entry,
    /// The retract plane.
    pub(crate) retract: f64,
}

/// THE MOVES OF ONE PASS: a rapid over its start at the retract plane, the way down into the material, the course cut
/// level, the rise to the retract plane over its end. Straight down it goes to its level and is led onto the course
/// there; by a ramp it comes down over the start of the course to the level above, where the pass before cut, and goes
/// on down along the course, with no lead: beside the course the material stands whole. Over tabs it goes down along
/// every stretch between two of them by itself.
pub(crate) fn pass(writer: &mut ToolpathWriter, pass: &Pass<'_>) -> Result<(), MoveRefusal> {
    let Layer { above, z } = pass.layer;
    writer.push(rapid(MoveKind::Rapid, Point3::at(pass.down, pass.retract))?)?;
    match pass.entry {
        Entry::Plunge => {
            plunge(writer, Point3::at(pass.down, z))?;
            run(writer, Along { kind: MoveKind::LeadIn, pieces: pass.lead_in, z })?;
        }
        Entry::Ramp => {
            plunge(writer, Point3::at(pass.down, above))?;
            if let Cut::Free(course) = pass.course {
                ramp(writer, Descent { course, above, z })?;
            }
        }
    }
    match pass.course {
        Cut::Free(pieces) => run(writer, Along { kind: MoveKind::Cut, pieces, z })?,
        Cut::OverTabs(tabbed) => {
            let stood = if pass.entry == Entry::Ramp { above } else { z };
            over_tabs(writer, tabbed, pass.layer, stood)?;
        }
    }
    run(writer, Along { kind: MoveKind::LeadOut, pieces: pass.lead_out, z })?;
    writer.push(rapid(MoveKind::Retract, Point3::at(pass.up, pass.retract))?)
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

/// The other side.
pub(crate) fn other(side: OffsetSide) -> OffsetSide {
    match side {
        OffsetSide::Left => OffsetSide::Right,
        OffsetSide::Right => OffsetSide::Left,
    }
}
