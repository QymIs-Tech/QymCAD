//! One curve of every kind, for the probes that ask every kind the same question, and the kind of a curve in words.

use qymcad_curve2::{Arc2, Closure, Curve, EllipseArc2, Segment2, Sweep};
use qymcad_math::{Angle, Point2, Vec2};

use crate::kit::{points, spline};

/// A kind of the table: its name and its curve.
pub(crate) struct Kind {
    pub(crate) name: &'static str,
    pub(crate) curve: Curve,
}

/// One curve of every kind, open and closed.
pub(crate) fn kinds() -> Vec<Kind> {
    vec![
        Kind { name: "line", curve: line!(p!(-12.0, 1.0) => p!(12.0, 1.0)) },
        Kind { name: "circle", curve: round(Sweep::Whole) },
        Kind { name: "arc", curve: round(Sweep::Part(Angle::HALF_TURN)) },
        Kind { name: "ellipse", curve: ellipse(Sweep::Whole) },
        Kind { name: "arc of an ellipse", curve: ellipse(Sweep::Part(Angle::HALF_TURN)) },
        Kind {
            name: "open spline",
            curve: spline(points(&[[-10.0, -3.0], [-3.0, 4.5], [3.0, -4.5], [10.0, 3.0]]), Closure::Open),
        },
        Kind {
            name: "closed spline",
            curve: spline(points(&[[-9.0, 0.0], [0.0, 3.0], [9.0, 0.0], [0.0, -3.0]]), Closure::Closed),
        },
    ]
}

/// An ellipse of semi-axes 8 and 4 about the origin, whole or the part `sweep`.
fn ellipse(sweep: Sweep) -> Curve {
    Curve::Oval(EllipseArc2 {
        centre: Point2::ORIGIN,
        major: Vec2 { x: 8.0, y: 0.0 },
        minor: Vec2 { x: 0.0, y: 4.0 },
        start: Angle::ZERO,
        sweep,
    })
}

/// A circle of radius 5 about the origin, whole or the part `sweep`.
fn round(sweep: Sweep) -> Curve {
    Curve::Round(Arc2 { centre: Point2::ORIGIN, radius: 5.0, start: Angle::ZERO, sweep })
}

/// The kind of a curve in words.
pub(crate) fn kind_of(c: &Curve) -> &'static str {
    match c {
        Curve::Line(_) => "line",
        Curve::Round(_) => "round",
        Curve::Oval(_) => "oval",
        Curve::Spline(_) => "spline",
    }
}
