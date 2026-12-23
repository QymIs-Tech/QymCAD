//! WHICH SPANS OF A SPLINE MAY HOLD THE PLACE NEAREST A POINT: a span lies within the box of its own four poles, so a
//! span whose box stands farther from the point than the curve is known to come cannot hold it and is not evaluated.
//! A piece within one span is held the same way, by the poles it has as a cubic of its own ([`BSpline::held_by`]).
//! Reported behaviour: an outline of 1264 spans was read at every span for every point asked, two such outlines took
//! 25 s to meet, and a drawing of them could not be placed on a plane.

use qymcad_math::{Box2, Point2, tol};

use super::{BSpline, DEGREE};
use crate::{CubicBezier, Span};

/// How many even places of the span of the nearest box tell how near the curve comes at the least.
const FIRST_LOOKS: u32 = 8;

/// A span of the parameter and how near its poles let the curve come over it, mm.
struct Reach {
    run: Span,
    least: f64,
}

impl BSpline {
    /// The piece of the spline over `run`, a run within one span between its knots, by its poles as a cubic of its own:
    /// the piece does not leave the hull of the four. Read by the span the middle of the run lies in, so an end that is
    /// a knot is read from the side of the piece.
    pub(crate) fn held_by(&self, run: Span) -> CubicBezier {
        let span = self.span_of(f64::midpoint(run.from, run.to));
        let start = self.derivatives_in(span, run.from);
        let end = self.derivatives_in(span, run.to);
        let third = (run.to - run.from) / 3.0;
        CubicBezier {
            start: start.point,
            start_pull: start.point + start.velocity * third,
            end_pull: end.point - end.velocity * third,
            end: end.point,
        }
    }

    /// The spans between the knots that may hold the place of the spline nearest `p`, in their order: every span the
    /// box of whose poles comes as near as the spline is found to come at even places of the nearest box.
    pub(crate) fn spans_near(&self, p: Point2) -> Vec<Span> {
        let reaches: Vec<Reach> = self
            .knots
            .windows(2)
            .enumerate()
            .skip(DEGREE)
            .take(self.poles.len() - DEGREE)
            .filter(|(_, pair)| pair[0] < pair[1])
            .map(|(at, pair)| Reach {
                run: Span { from: pair[0], to: pair[1] },
                least: Box2::of_points(self.poles[at - DEGREE..=at].iter().copied()).distance(p),
            })
            .collect();
        let Some(first) = reaches.iter().min_by(|a, b| a.least.total_cmp(&b.least)) else { return vec![self.range()] };
        let within = (0..=FIRST_LOOKS)
            .map(|k| first.run.from + (first.run.to - first.run.from) * f64::from(k) / f64::from(FIRST_LOOKS))
            .map(|t| self.at(t).distance(p))
            .fold(f64::INFINITY, f64::min)
            + tol::SAME_POINT.mm;
        reaches.iter().filter(|reach| reach.least <= within).map(|reach| reach.run).collect()
    }
}
