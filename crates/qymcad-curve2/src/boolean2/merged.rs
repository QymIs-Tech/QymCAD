//! The booleans of many polylines one after another. The one job owned here: a polyline kept with the index of its
//! spans and its box, so a hundred holes taken out of one outline index it once and pieces apart are not met at all.

use cavalier_contours::polyline::{BooleanOp, BooleanResult, BooleanResultInfo, PlineBooleanOptions};
use cavalier_contours::polyline::{PlineSource, Polyline};
use cavalier_contours::static_aabb2d_index::{AABB, StaticAABB2DIndex};

use qymcad_math::tol;

use super::Loops;

/// A polyline with the index of its spans and its box.
struct Indexed {
    pline: Polyline<f64>,
    index: StaticAABB2DIndex<f64>,
    /// `None` for one of no span.
    span: Option<AABB<f64>>,
}

impl Indexed {
    fn of(pline: Polyline<f64>) -> Indexed {
        Indexed { index: pline.create_approx_aabb_index(), span: pline.extents(), pline }
    }

    /// The boolean of this one with `other`.
    fn with(&self, other: &Polyline<f64>, op: BooleanOp) -> BooleanResult<Polyline<f64>> {
        let options = PlineBooleanOptions { pline1_aabb_index: Some(&self.index), ..PlineBooleanOptions::new() };
        self.pline.boolean_opt(other, op, &options)
    }

    /// Whether the two share some area. Boxes apart by more than [`tol::WELD`], ten times what the library takes for
    /// one place, share none.
    fn overlaps(&self, other: &Indexed) -> bool {
        let gap = tol::WELD.mm;
        let near = match (&self.span, &other.span) {
            (Some(a), Some(b)) => {
                a.min_x <= b.max_x + gap
                    && b.min_x <= a.max_x + gap
                    && a.min_y <= b.max_y + gap
                    && b.min_y <= a.max_y + gap
            }
            (None, _) | (_, None) => false,
        };
        near && !self.with(&other.pline, BooleanOp::And).pos_plines.is_empty()
    }
}

/// Every piece of `from` with each of `cut` taken out.
pub(super) fn subtract(from: Vec<Polyline<f64>>, cut: &[Polyline<f64>]) -> Loops {
    if cut.is_empty() {
        return Loops { outer: from, holes: Vec::new() };
    }
    let mut holes = Vec::new();
    let mut pieces: Vec<Indexed> = from.into_iter().map(Indexed::of).collect();
    for knife in cut {
        let mut next = Vec::with_capacity(pieces.len());
        for piece in pieces {
            let result = piece.with(knife, BooleanOp::Not);
            holes.extend(result.neg_plines.into_iter().map(|r| r.pline));
            match result.result_info {
                // the outline comes back as it was: its index still stands
                BooleanResultInfo::Disjoint | BooleanResultInfo::Pline2InsidePline1 => next.push(piece),
                BooleanResultInfo::InvalidInput
                | BooleanResultInfo::Pline1InsidePline2
                | BooleanResultInfo::Overlapping
                | BooleanResultInfo::Intersected => {
                    next.extend(result.pos_plines.into_iter().map(|r| Indexed::of(r.pline)));
                }
            }
        }
        pieces = next;
    }
    Loops { outer: pieces.into_iter().map(|piece| piece.pline).collect(), holes }
}

/// The union of every polyline, each merged into the first piece of the answer so far it overlaps.
pub(super) fn union(all: impl Iterator<Item = Polyline<f64>>) -> Loops {
    let mut outer: Vec<Indexed> = Vec::new();
    let mut holes = Vec::new();
    for next in all {
        let mut next = Indexed::of(next);
        // Merge `next` into every piece it overlaps, one after another, until it overlaps none.
        while let Some(at) = outer.iter().position(|piece| piece.overlaps(&next)) {
            let mut merged = outer.swap_remove(at).with(&next.pline, BooleanOp::Or);
            holes.extend(merged.neg_plines.into_iter().map(|r| r.pline));
            let Some(one) = merged.pos_plines.pop() else { break };
            outer.extend(merged.pos_plines.into_iter().map(|r| Indexed::of(r.pline)));
            next = Indexed::of(one.pline);
        }
        outer.push(next);
    }
    Loops { outer: outer.into_iter().map(|piece| piece.pline).collect(), holes }
}
