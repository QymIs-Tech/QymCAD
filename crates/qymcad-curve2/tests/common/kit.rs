//! What the probes of the curves share: a point written short, a spline through nodes, a whole circle,
//! curves tagged by their place, an offset to the left, the parameter a share of the way along a curve, even points
//! along it, and the corners of a box.

use qymcad_curve2::arrange::TaggedCurve;
use qymcad_curve2::{Arc2, BSpline, Closure, Curve, Offset, OffsetSide, Span, SplineThrough, Sweep};
use qymcad_math::{Angle, Box2, Length, Point2, Span2};

/// The point at `x`, `y`.
macro_rules! p {
    ($x:expr, $y:expr) => {
        Point2 { x: $x, y: $y }
    };
}

/// The spline through `nodes`, open or closed.
pub(crate) fn spline(nodes: Vec<Point2>, closure: Closure) -> Curve {
    Curve::Spline(BSpline::through(&SplineThrough { nodes, handles: Vec::new(), closure }).expect("a spline"))
}

/// The points of a list of coordinates.
pub(crate) fn points(xy: &[[f64; 2]]) -> Vec<Point2> {
    xy.iter().map(|q| p!(q[0], q[1])).collect()
}

/// A whole circle.
pub(crate) fn circle(centre: Point2, radius: f64) -> Curve {
    Curve::Round(Arc2 { centre, radius, start: Angle::ZERO, sweep: Sweep::Whole })
}

/// The curves tagged by their place in the list.
pub(crate) fn tagged(curves: Vec<Curve>) -> Vec<TaggedCurve<usize>> {
    curves.into_iter().enumerate().map(|(tag, curve)| TaggedCurve { curve, tag }).collect()
}

/// To the left by `mm`; a negative distance lays the curve to the right.
pub(crate) fn left(mm: f64) -> Offset {
    Offset { distance: Length::mm(mm), side: OffsetSide::Left }
}

/// The parameter a share of the way along `range`.
pub(crate) fn along(range: Span, share: f64) -> f64 {
    range.from + (range.to - range.from) * share
}

/// The parameter a share of the way along the range of `curve`.
pub(crate) fn share_of(curve: &Curve, share: f64) -> f64 {
    along(curve.range(), share)
}

/// `steps + 1` points evenly along the parameter of `curve`, both ends included: the dense search a probe checks the
/// nearest place, a crossing or an offset against.
pub(crate) fn even_points(curve: &Curve, steps: u32) -> Vec<Point2> {
    (0..=steps).map(|k| curve.at(share_of(curve, f64::from(k) / f64::from(steps)))).collect()
}

/// The two corners of a box that holds something.
pub(crate) fn corners(bounds: Box2) -> Span2 {
    match bounds {
        Box2::Spanned(span) => span,
        Box2::Empty => panic!("an empty box, where the probe drew something"),
    }
}
