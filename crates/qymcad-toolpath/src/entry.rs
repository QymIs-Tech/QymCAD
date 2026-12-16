//! How a cutter gets down into solid material: straight down, or down a slope along the loop it is about to cut. An end
//! mill cuts with its sides and little or not at all at the middle of its end, so it goes down while it moves. The one
//! job owned here: the moves from the level above a pass to its level.

use qymcad_math::{Point3, tol};

use crate::cut::fed;
use crate::piece::{Piece, reversed};
use crate::{FeedRef, Motion, Move, MoveKind, MoveRefusal, ToolpathWriter};

/// How the cutter goes down to the level of a pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Entry {
    /// Straight down: a cutter that cuts at its point - an engraver, a cone.
    Plunge,
    /// Down a slope along the closed loop it is about to cut, as many laps as the slope asks: an end mill. A pass along
    /// an open chain has no lap and is entered straight down.
    Ramp,
}

/// How far down a ramp goes for a millimetre along it: the tangent of 3 deg, within the 2 to 5 deg a flat end mill of
/// two or three flutes takes in wood, plastics and aluminium.
const SLOPE: f64 = 0.0524;

/// The most laps a ramp goes down by: round a loop too short for [`SLOPE`] the ramp is as steep as these laps make it,
/// rather than a thousand laps of a tenth of a millimetre.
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
}

/// THE MOVES DOWN A RAMP, the cutter standing over the start of the loop: whole laps round it, each piece as much lower
/// as [`SLOPE`] lets it, level once the bottom is reached; it ends where it began, at the level of the pass, with the
/// loop still to be cut level.
pub(crate) fn ramp(writer: &mut ToolpathWriter, descent: Descent<'_>) -> Result<(), MoveRefusal> {
    let Descent { course, above, z } = descent;
    let lap: f64 = course.iter().map(|piece| piece.length()).sum();
    if lap <= tol::SAME_POINT.mm {
        return Ok(());
    }
    let slope = SLOPE.max((above - z) / (lap * MOST_LAPS));
    let mut at = above;
    while at > z + tol::SAME_POINT.mm {
        for piece in course {
            at = (at - piece.length() * slope).max(z);
            writer.push(fed(MoveKind::Ramp, *piece, at)?)?;
        }
    }
    Ok(())
}

/// THE MOVES DOWN A RAMP ALONG A STRETCH THAT DOES NOT CLOSE, the cutter standing over its start: there and back along
/// it as many times as [`SLOPE`] asks, so it ends over the start again, at the level of the pass, with the whole
/// stretch still to be cut level.
pub(crate) fn zigzag(writer: &mut ToolpathWriter, descent: Descent<'_>) -> Result<(), MoveRefusal> {
    let Descent { course, above, z } = descent;
    // `None` never for a line or an arc
    let Some(back) = reversed(course) else { return Ok(()) };
    let there_and_back: Vec<Piece> = course.iter().copied().chain(back).collect();
    ramp(writer, Descent { course: &there_and_back, above, z })
}

/// The straight move down to `to` at the feed into the material.
pub(crate) fn plunge(writer: &mut ToolpathWriter, to: Point3) -> Result<(), MoveRefusal> {
    writer.push(Move::new(MoveKind::Plunge, Motion::Line { to, feed: FeedRef::Plunge })?)
}
