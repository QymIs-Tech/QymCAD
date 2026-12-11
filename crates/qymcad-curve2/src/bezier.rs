//! Bezier pieces by their control points: what a format of Bezier curves alone draws in (a TrueType glyph, an SVG path,
//! a DXF spline of one span). The one job owned here: a piece by its poles, and a quadratic raised to the cubic it is,
//! so every reader that meets a quadratic lays it as one cubic span of a [`crate::BSpline`].

use qymcad_math::Point2;

/// A cubic Bezier piece by its four control points (what a format of Bezier curves alone takes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubicBezier {
    /// The start point.
    pub start: Point2,
    /// The control point after the start.
    pub start_pull: Point2,
    /// The control point before the end.
    pub end_pull: Point2,
    /// The end point.
    pub end: Point2,
}

/// A quadratic Bezier piece by its three control points (what a TrueType glyph and an SVG path are drawn in).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuadraticBezier {
    /// The start point.
    pub start: Point2,
    /// The one control point.
    pub pull: Point2,
    /// The end point.
    pub end: Point2,
}

impl CubicBezier {
    /// THE QUADRATIC `piece` RAISED to the cubic it is: the same curve, each inner pole two thirds of the way from its
    /// end to the control point.
    #[must_use]
    pub fn raised(piece: QuadraticBezier) -> CubicBezier {
        let QuadraticBezier { start, pull, end } = piece;
        let toward = |from: Point2| from + (pull - from) * (2.0 / 3.0);
        CubicBezier { start, start_pull: toward(start), end_pull: toward(end), end }
    }
}
