//! Distances on the screen. The one job owned here: how far the pointer is from a drawn shape, in logical points.
//!
//! The screen is a plane like the sheet, and a distance to a piece of a line on it is found by the one nearest-point
//! door of the program ([`Curve::nearest`]), with the screen's points read as plane points. No second segment
//! distance is written here.

use qymcad_curve2::{Curve, Segment2};
use qymcad_math::Point2;
use qymcad_view::{ScreenPoint, ScreenRect, ScreenVec};

/// A straight piece on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenSegment {
    /// Where it starts.
    pub from: ScreenPoint,
    /// Where it ends.
    pub to: ScreenPoint,
}

/// The head of an arrow of a dimension: where its tip stands and the way it points, a unit length on the screen. The
/// drawing lays its two strokes back from the tip against that way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArrowHead {
    /// The tip.
    pub tip: ScreenPoint,
    /// The way it points, of unit length.
    pub way: ScreenVec,
}

/// A screen point read as a point of a plane, for the plane geometry.
pub(crate) fn plane_point(p: ScreenPoint) -> Point2 {
    Point2 { x: p.x, y: p.y }
}

impl ScreenSegment {
    /// How far `p` is from the piece; a piece of no length is its one point.
    #[must_use]
    pub fn distance_to(self, p: ScreenPoint) -> f64 {
        let line = Curve::Line(Segment2 { from: plane_point(self.from), to: plane_point(self.to) });
        let q = plane_point(p);
        line.nearest(q).point.distance(q)
    }
}

/// How far `p` is from the run of pieces through `points`; infinitely far from an empty run, the distance to the one
/// point of a run of one.
pub(crate) fn to_polyline(p: ScreenPoint, points: &[ScreenPoint]) -> f64 {
    match points {
        [] => f64::INFINITY,
        [only] => only.distance(p),
        [_, _, ..] => points
            .windows(2)
            .map(|pair| ScreenSegment { from: pair[0], to: pair[1] }.distance_to(p))
            .fold(f64::INFINITY, f64::min),
    }
}

/// How far `p` is from the rectangle `rect`: nought inside it or on its edge.
pub(crate) fn to_rect(p: ScreenPoint, rect: ScreenRect) -> f64 {
    let dx = (rect.min.x - p.x).max(p.x - rect.max.x).max(0.0);
    let dy = (rect.min.y - p.y).max(p.y - rect.max.y).max(0.0);
    dx.hypot(dy)
}
