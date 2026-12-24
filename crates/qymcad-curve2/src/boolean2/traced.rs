//! What the spans of an answer are traced by: the laid spans of the input on a grid of boxes, each where its spans of
//! the answer can stand. The one job owned here: which laid spans may hold a place of the answer. Tried against every
//! span, an outline of 10 000 chords offset once measures 10^8 pairs.

use qymcad_math::{Box2, Length, Point2};

use super::{Sources, TRACE, Trace};
use crate::arrange::{BoxGrid, typical_side};
use crate::{Curve, Offset, OffsetSide};

/// The fewest laid spans a grid is built for: under it going through them all costs no more than the grid.
const FEW: usize = 32;

/// How much larger than where its answer stands the box of a span is put: the trace itself either side and as much
/// again for the rounding of the offset.
const SLACK: Length = Length::mm(4.0 * TRACE.mm);

/// The laid spans of an input ready to trace an answer at one distance.
pub(crate) struct Traced {
    trace: Trace,
    /// `None` for so few spans that all are gone through.
    grid: Option<BoxGrid<usize>>,
}

impl Traced {
    /// The distance traced.
    pub(super) fn trace(&self) -> Trace {
        self.trace
    }

    /// The places among the laid spans of those that may hold `mid`, in order; `None` where any of them may.
    pub(super) fn near(&self, mid: Point2) -> Option<Vec<usize>> {
        self.grid.as_ref().map(|grid| grid.near(Box2::of_points([mid])))
    }
}

impl<T: Copy> Sources<T> {
    /// The input laid so far, ready to trace an answer at `trace`: built once for all the loops of the answer.
    pub(crate) fn traced(&self, trace: Trace) -> Traced {
        if self.spans.len() < FEW {
            return Traced { trace, grid: None };
        }
        let boxes: Vec<Box2> = self.spans.iter().map(|source| answers_in(&source.curve, trace)).collect();
        Traced { trace, grid: Some(BoxGrid::of_boxes(typical_side(&boxes), &boxes)) }
    }
}

/// The box of the places at `trace` from `curve`, a laid line or arc: of its offset, which is exact for both; about the
/// curve itself where it has none (an arc offset past its centre) or none is asked.
fn answers_in(curve: &Curve, trace: Trace) -> Box2 {
    let by = Offset { distance: Length::mm(trace.distance), side: OffsetSide::Left };
    let about = || curve.bounds().grown(Length::mm(trace.distance.abs() + SLACK.mm));
    if trace.distance.abs() <= TRACE.mm {
        return about();
    }
    match curve.offset(by) {
        Ok(laid) => laid.iter().fold(Box2::Empty, |all, one| all.union(one.bounds())).grown(SLACK),
        Err(_) => about(),
    }
}
