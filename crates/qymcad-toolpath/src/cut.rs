//! The moves every strategy lays alike: the way round a loop for a cutter standing on a side of it, a rapid, and a fed
//! move along a piece at a level. The one job owned here: a piece of a loop made a move, the same for the profile and
//! the pocket.

use qymcad_curve2::OffsetSide;
use qymcad_math::Point3;

use crate::piece::{Piece, turn_of};
use crate::{ArcTo, Direction, FeedRef, Motion, Move, MoveKind, MoveRefusal, SpindleTurn};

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
