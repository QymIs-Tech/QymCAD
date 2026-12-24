//! From one cut over a part to the next: low, where the way there keeps off the part, else up to the retract plane and
//! down again. The one job owned here: that choice and its moves, one for every finishing of a surface.

use qymcad_math::{Length, Point2, Point3, tol};

use crate::course::Course;
use crate::cut::{down_over, rapid};
use crate::entry::plunge;
use crate::over::Over;
use crate::surface::Dropped;
use crate::{FeedRef, FeedTable, Heights, Motion, Move, MoveKind, MoveRefusal, Start, ToolpathWriter};

/// How the cutter goes from cut to cut over a part.
#[derive(Clone, Copy)]
pub(crate) struct Links<'a> {
    /// The part.
    pub(crate) over: Over<'a>,
    /// The heights gone up to.
    pub(crate) heights: Heights,
    /// The longest way gone low, seen from above; `None` for none: up after every cut.
    pub(crate) low_within: Option<Length>,
}

/// Whether the cutter went low.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Went {
    /// It stands at the place asked.
    Low,
    /// It has not moved: the way low is barred, too long or not asked.
    Nowhere,
}

/// A way low: the moves of it, in their order.
pub(crate) struct Low {
    moves: Vec<Move>,
}

/// From the end of a cut to the beginning of the next.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Gap {
    /// Where the cut before ends.
    pub(crate) from: Point3,
    /// Where the next one begins.
    pub(crate) to: Point3,
}

impl Low {
    /// Its moves written.
    pub(crate) fn run(self, writer: &mut ToolpathWriter) -> Result<(), MoveRefusal> {
        self.moves.into_iter().try_for_each(|step| writer.push(step))
    }
}

impl Links<'_> {
    /// THE WAY LOW over `gap`: straight where it does not go down steeper than along, else up to the higher of the two,
    /// across and straight down, each checked against the part; `None` where neither keeps off it, or it is too long or
    /// not asked. Nothing is moved, so the ways of many gaps are looked for at once.
    pub(crate) fn way_low(&self, gap: Gap) -> Result<Option<Low>, MoveRefusal> {
        let Gap { from, to } = gap;
        let along = from.flat().distance(to.flat());
        if self.low_within.is_none_or(|within| along > within.mm) {
            return Ok(None);
        }
        let stays = |from, to| self.over.stays(Course::Straight { from, to });
        if from.z - to.z <= along && stays(from, to) {
            return Ok(Some(Low { moves: vec![fed(MoveKind::LeadIn, to)?] }));
        }
        let high = from.z.max(to.z);
        let (up, over) = (Point3::at(from.flat(), high), Point3::at(to.flat(), high));
        if !stays(up, over) {
            return Ok(None);
        }
        Ok(Some(Low { moves: vec![fed(MoveKind::Retract, up)?, fed(MoveKind::LeadIn, over)?, down(to)?] }))
    }

    /// To `to` from where the cutter stands by the way low ([`Links::way_low`]); nothing moved where there is none.
    pub(crate) fn low(&self, writer: &mut ToolpathWriter, to: Point3) -> Result<Went, MoveRefusal> {
        let Start::At(from) = writer.at() else { return Ok(Went::Nowhere) };
        let Some(low) = self.way_low(Gap { from, to })? else { return Ok(Went::Nowhere) };
        low.run(writer)?;
        Ok(Went::Low)
    }

    /// Up from where the cutter stands to the retract plane, across, and down to the feed height over `at`; the first
    /// time over the part at the clearance.
    pub(crate) fn above(&self, writer: &mut ToolpathWriter, at: Point2) -> Result<(), MoveRefusal> {
        match writer.at() {
            Start::At(from) if from.z < self.heights.retract() - tol::SAME_POINT.mm => {
                writer.push(rapid(MoveKind::Retract, Point3::at(from.flat(), self.heights.retract()))?)?;
            }
            Start::At(_) => {}
            Start::Unknown => writer.push(rapid(MoveKind::Rapid, Point3::at(at, self.heights.clearance()))?)?,
        }
        down_over(writer, at, self.heights)
    }

    /// The way to `to`, low where it may be, else from above and straight down.
    pub(crate) fn to(&self, writer: &mut ToolpathWriter, to: Point3) -> Result<(), MoveRefusal> {
        match self.low(writer, to)? {
            Went::Low => Ok(()),
            Went::Nowhere => {
                self.above(writer, to.flat())?;
                plunge(writer, to)
            }
        }
    }
}

/// Up to the clearance of `heights` from the last cut.
pub(crate) fn away(writer: &mut ToolpathWriter, heights: Heights) -> Result<(), MoveRefusal> {
    match writer.at() {
        Start::At(from) => writer.push(rapid(MoveKind::Retract, Point3::at(from.flat(), heights.clearance()))?),
        Start::Unknown => Ok(()),
    }
}

/// A straight move of `kind` to `to` at the feed of the cut.
fn fed(kind: MoveKind, to: Point3) -> Result<Move, MoveRefusal> {
    Move::new(kind, Motion::Line { to, feed: FeedRef::Cut })
}

/// Straight down to `to`.
fn down(to: Point3) -> Result<Move, MoveRefusal> {
    Move::new(MoveKind::Plunge, Motion::Line { to, feed: FeedRef::Plunge })
}

/// The straight feeds along `path`, its first place left out: the cutter stands there. A move that would sink faster
/// than the feed into the material runs at that feed - a cutter coming down a wall cuts by its tip.
pub(crate) fn fed_along(writer: &mut ToolpathWriter, kind: MoveKind, path: &[Point3]) -> Result<(), MoveRefusal> {
    let FeedTable { cut, plunge } = writer.feeds();
    for pair in path.windows(2) {
        let [from, to] = pair else { continue };
        let sinks = (from.z - to.z) * cut.mm_per_min() > from.distance(*to) * plunge.mm_per_min();
        let feed = if sinks { FeedRef::Plunge } else { FeedRef::Cut };
        writer.push(Move::new(kind, Motion::Line { to: *to, feed })?)?;
    }
    Ok(())
}

/// A part standing in the way of the rapids.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TooHigh {
    /// The highest the tip runs over it, Z.
    pub(crate) part: f64,
    /// The height the cutter feeds from, Z.
    pub(crate) feed: f64,
}

/// Whether the cutter over the part stands everywhere under the height it feeds from: the tip never higher than the top
/// of the part and what is left on it.
pub(crate) fn under_flight(over: &Dropped<'_>, heights: Heights) -> Result<(), TooHigh> {
    let part = over.surface().span().max.z + over.leave().floor.mm.max(0.0);
    let feed = heights.feed();
    if part < feed { Ok(()) } else { Err(TooHigh { part, feed }) }
}
