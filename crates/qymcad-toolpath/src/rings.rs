//! The rings a pocket is cleared by, put in the order they are cut and joined at their level: an innermost loop is
//! entered by a ramp, every loop round it is reached from it across the floor just cut, so the cutter goes down into
//! solid material once for each innermost loop rather than at every ring. The one job owned here: the order of the
//! loops and the way onto each.

use qymcad_math::{Length, Point2, tol};

use crate::piece::{Piece, begun_at, nearest};

/// How the cutter gets onto a loop at its level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Reach {
    /// Down a ramp along the loop itself: nothing beside it is cut yet.
    Ramp,
    /// Across from a place of a loop cut already at this level, one stepover inside it.
    Across {
        /// The place.
        from: Point2,
    },
}

/// A loop of the pocket in its turn: closed, begun where the cutter comes onto it.
#[derive(Debug)]
pub(crate) struct Visit {
    /// The loop.
    pub(crate) pieces: Vec<Piece>,
    /// The way onto it.
    pub(crate) reach: Reach,
}

impl Visit {
    /// Where the loop begins and ends.
    pub(crate) fn start(&self) -> Option<Point2> {
        self.pieces.first().map(|piece| piece.start())
    }
}

/// THE LOOPS OF THE RINGS IN THEIR TURN, `rings` from the outermost in and `stepover` apart: the innermost ring first,
/// within a ring the loop next to the one just cut before the others. A loop that a begin of a loop inside it, or its
/// own, stands within a stepover of is reached across: every place of a ring stands exactly a stepover from the next
/// ring out, as both are offsets of the same walls, and the way across, no longer than the stepover, stays inside the
/// outer of the two. `None` never for lines and arcs.
pub(crate) fn turns(rings: Vec<Vec<Vec<Piece>>>, stepover: Length) -> Option<Vec<Visit>> {
    let mut visits: Vec<Visit> = Vec::new();
    // where the loops of the ring inside this one begin among the visits
    let mut inner = 0;
    for mut loops in rings.into_iter().rev() {
        let here = visits.len();
        while !loops.is_empty() {
            let last = visits.last().and_then(Visit::start);
            let beside = last.and_then(|last| loops.iter().position(|one| within(one, last, stepover)));
            let pieces = loops.swap_remove(beside.unwrap_or(0));
            let visit = visited(pieces, visits.get(inner..here)?, stepover)?;
            visits.push(visit);
        }
        inner = here;
    }
    Some(visits)
}

/// Whether the loop `pieces` passes within `stepover` of `p`, to within what an offset is laid by.
fn within(pieces: &[Piece], p: Point2, stepover: Length) -> bool {
    nearest(pieces, p).is_some_and(|place| place.distance <= stepover.mm + tol::OFFSET.mm)
}

/// The loop `pieces` with the way onto it from the loops `cut` of the ring inside it, the last of them first: from
/// where one of them begins, else from beside where this loop begins, else by a ramp.
fn visited(pieces: Vec<Piece>, cut: &[Visit], stepover: Length) -> Option<Visit> {
    for from in cut.iter().rev().filter_map(Visit::start) {
        if within(&pieces, from, stepover) {
            let pieces = begun_at(&pieces, nearest(&pieces, from)?.place)?;
            return Some(Visit { pieces, reach: Reach::Across { from } });
        }
    }
    let start = pieces.first()?.start();
    let beside = cut.iter().filter_map(|one| nearest(&one.pieces, start));
    let reach = beside
        .filter(|place| place.distance <= stepover.mm + tol::OFFSET.mm)
        .min_by(|a, b| a.distance.total_cmp(&b.distance))
        .map_or(Reach::Ramp, |near| Reach::Across { from: near.place.point });
    Some(Visit { pieces, reach })
}
