//! The moves and the checks every strategy lays alike: the depth against the flutes, how far the centre keeps from a
//! wall, the way round a loop for a cutter standing on a side of it, a rapid, a fed move along a piece at a level, and
//! one pass down, along and up. The one job owned here: what the profile and the pocket share, laid one way.

use qymcad_curve2::OffsetSide;
use qymcad_math::{Length, Point2, Point3, tol};

use crate::piece::{Piece, turn_of};
use crate::{
    ArcTo, Direction, FeedRef, FlatEndMill, Heights, InputRefusal, Motion, Move, MoveKind, MoveRefusal, SpindleTurn,
    ToolpathWriter,
};

/// Whether the depth of `heights` stays within the flutes of `tool`.
///
/// # Errors
///
/// [`InputRefusal::DeeperThanFlutes`]: the shank would rub the wall.
pub(crate) fn within_flutes(heights: Heights, tool: FlatEndMill) -> Result<(), InputRefusal> {
    let depth = heights.depth();
    if depth.mm > tool.flute_length().mm + tol::SAME_POINT.mm {
        return Err(InputRefusal::DeeperThanFlutes { depth, flute_length: tool.flute_length() });
    }
    Ok(())
}

/// How far the centre of `tool` keeps from a wall it cuts beside, leaving `stock` on it: its radius and the stock, mm.
///
/// # Errors
///
/// [`InputRefusal::NotFinite`] for a stock not finite; [`InputRefusal::StockPastTool`] for a stock that takes the centre
/// onto the wall or past it.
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

/// THE WAY ROUND for the cutter standing `stand` of the loop it is laid from: climb with a clockwise spindle keeps the cutter on the left of
/// its motion, so a cutter left of its chain runs along it.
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

/// Pieces fed as one kind of move.
pub(crate) struct Along<'a> {
    /// The kind of every move along them.
    pub(crate) kind: MoveKind,
    /// The pieces, in the order run.
    pub(crate) pieces: &'a [Piece],
}

/// One pass at a level: where it goes down and comes up, the pieces it is fed along in their order, its level and the
/// retract plane it goes down from and up to.
pub(crate) struct Pass<'a> {
    /// Where the cutter plunges.
    pub(crate) down: Point2,
    /// Where it rises.
    pub(crate) up: Point2,
    /// The pieces fed, each run as its kind.
    pub(crate) along: &'a [Along<'a>],
    /// The level.
    pub(crate) z: f64,
    /// The retract plane.
    pub(crate) retract: f64,
}

/// THE MOVES OF ONE PASS: a rapid over its start at the retract plane, the plunge to its level, every piece fed as its
/// kind, the rise to the retract plane over its end.
pub(crate) fn pass(writer: &mut ToolpathWriter, pass: &Pass<'_>) -> Result<(), MoveRefusal> {
    writer.push(rapid(MoveKind::Rapid, Point3::at(pass.down, pass.retract))?)?;
    writer.push(Move::new(
        MoveKind::Plunge,
        Motion::Line { to: Point3::at(pass.down, pass.z), feed: FeedRef::Plunge },
    )?)?;
    for along in pass.along {
        for piece in along.pieces {
            writer.push(fed(along.kind, *piece, pass.z)?)?;
        }
    }
    writer.push(rapid(MoveKind::Retract, Point3::at(pass.up, pass.retract))?)?;
    Ok(())
}

/// A rapid of `kind` to `to`.
pub(crate) fn rapid(kind: MoveKind, to: Point3) -> Result<Move, MoveRefusal> {
    Move::new(kind, Motion::Rapid { to })
}

/// The fed move of `kind` along `piece` at the level `z`, at the cutting feed.
pub(crate) fn fed(kind: MoveKind, piece: Piece, z: f64) -> Result<Move, MoveRefusal> {
    let to = Point3::at(piece.end(), z);
    let motion = match piece {
        Piece::Line(_) => Motion::Line { to, feed: FeedRef::Cut },
        Piece::Arc(arc) => {
            Motion::Arc { arc: ArcTo { to, centre: arc.centre, turn: turn_of(arc) }, feed: FeedRef::Cut }
        }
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
