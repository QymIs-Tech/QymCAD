//! The exact plane curves and the methods every other module of the crate builds on: point at a parameter, tangent,
//! ends, length, the laid polyline, reversal and a piece between two parameters.
//!
//! Parameters: a segment runs `t` in [0, 1]; an arc and an elliptic arc run the angle (eccentric angle for an ellipse)
//! from `start` through `sweep`, `t` in [0, 1] mapping onto it; a spline runs its own knot range. A whole circle or
//! ellipse has no ends ([`Sweep::Whole`]); its parameter wraps.

use serde::{Deserialize, Serialize};

use qymcad_math::{Angle, Box2, Length, Point2, Unit2, Vec2};

use crate::BSpline;

/// A straight piece between two points.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Segment2 {
    /// Where it starts.
    pub from: Point2,
    /// Where it ends.
    pub to: Point2,
}

/// A segment shorter than this squared (1e-15 mm long) has no run to share out: its nearest place is its start. A
/// line of 1e-14 mm a solve left of a line drawn to no length still answers a point past its end with its end.
const NO_RUN_SQUARED: f64 = 1e-30;

impl Segment2 {
    /// The share of the run from `from` to `to`, in [0, 1], of the point of the segment nearest to `p`; 0 for a
    /// segment of no length.
    #[must_use]
    pub fn nearest_share(self, p: Point2) -> f64 {
        let run = self.to - self.from;
        let squared = run.dot(run);
        if squared < NO_RUN_SQUARED { 0.0 } else { ((p - self.from).dot(run) / squared).clamp(0.0, 1.0) }
    }

    /// How far `p` stands from the whole straight through the segment, past its ends too; from `from` for a segment
    /// of no length.
    #[must_use]
    pub fn line_distance(self, p: Point2) -> f64 {
        let run = self.to - self.from;
        let length = run.length();
        if length <= 0.0 { p.distance(self.from) } else { run.cross(p - self.from).abs() / length }
    }

    /// How far `p` stands from the segment: from its nearest place ([`Segment2::nearest_share`]).
    #[must_use]
    pub fn distance(self, p: Point2) -> f64 {
        p.distance(self.from.lerp(self.to, self.nearest_share(p)))
    }
}

/// How far an arc runs.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Sweep {
    /// The whole closed curve; it has no ends.
    Whole,
    /// A part of it, signed: positive runs counter-clockwise. Never zero, never a whole turn or more.
    Part(Angle),
}

/// The angles an arc runs between: the angle of its start and the angle of its end (eccentric angles on an ellipse).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArcRun {
    /// The angle of the start.
    pub from: Angle,
    /// The angle of the end.
    pub to: Angle,
}

/// A circle or an arc of one.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Arc2 {
    /// The centre.
    pub centre: Point2,
    /// The radius, above zero.
    pub radius: f64,
    /// The angle of the start point, from the +X axis.
    pub start: Angle,
    /// How far it runs.
    pub sweep: Sweep,
}

/// Two conjugate semi-diameters of an ellipse about `centre`: its points `centre + along cos t + across sin t` - what
/// an affine map makes of a circle or of an ellipse ([`EllipseArc2::of_conjugate`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Conjugate {
    /// The centre.
    pub centre: Point2,
    /// The semi-diameter at `t = 0`.
    pub along: Vec2,
    /// The semi-diameter at `t = pi / 2`.
    pub across: Vec2,
}

/// An ellipse or an arc of one.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EllipseArc2 {
    /// The centre.
    pub centre: Point2,
    /// The semi-major axis as a displacement from the centre.
    pub major: Vec2,
    /// The semi-minor axis as a displacement from the centre, square to `major`.
    pub minor: Vec2,
    /// The eccentric angle of the start point.
    pub start: Angle,
    /// How far it runs, in eccentric angle.
    pub sweep: Sweep,
}

impl EllipseArc2 {
    /// THE ELLIPSE OF TWO CONJUGATE SEMI-DIAMETERS by its square axes, the longer first, its eccentric angles running
    /// from `start` through `sweep` of the conjugate parameter; `None` when the two lie along one line and make no
    /// ellipse. Turned by `t0` with `tan 2 t0 = 2 p.q / (p.p - q.q)`, the axes are `p cos t0 + q sin t0` and
    /// `q cos t0 - p sin t0`, and the point at `t` of the conjugate pair stands at `t - t0` of the axes. The first is
    /// the longer: `|p cos t + q sin t|^2 = (p.p + q.q) / 2 + (p.p - q.q) / 2 cos 2t + p.q sin 2t` is largest at that
    /// `t0`, the half angle of `atan2(2 p.q, p.p - q.q)`. The one door for a stretched circle of a drawing and for the
    /// rounding of a corner by two distances.
    #[must_use]
    pub fn of_conjugate(pair: Conjugate, start: Angle, sweep: Sweep) -> Option<EllipseArc2> {
        let Conjugate { centre, along: p, across: q } = pair;
        // the sine of the angle between them within the tolerance of parallel directions: one line, no ellipse
        if p.cross(q).abs() <= qymcad_math::tol::PARALLEL.to_radians() * p.length() * q.length() {
            return None;
        }
        let t0 = 0.5 * (2.0 * p.dot(q)).atan2(p.dot(p) - q.dot(q));
        let (sin, cos) = t0.sin_cos();
        let one = p * cos + q * sin;
        let other = q * cos - p * sin;
        Some(EllipseArc2 { centre, major: one, minor: other, start: Angle::radians(start.to_radians() - t0), sweep })
    }

    /// The eccentric angle of `p`: the `t` of the point `centre + cos t major + sin t minor` on the ray from the centre
    /// to `p`, in (-pi, pi]. A point off the ellipse is taken along that ray, not to its nearest point, so a click
    /// beside an ellipse names the angle the person aimed at. THE door for this angle: a stored span and an arc being
    /// drawn are read by it alike. Both semi-axes must have a size; a zero one gives an angle of no meaning.
    #[must_use]
    pub fn eccentric_of(&self, p: Point2) -> Angle {
        let d = p - self.centre;
        let across = d.dot(self.minor) / self.minor.dot(self.minor);
        let along = d.dot(self.major) / self.major.dot(self.major);
        Angle::radians(across.atan2(along))
    }
}

/// THE plane curve of the program.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Curve {
    /// A straight piece.
    Line(Segment2),
    /// A circle or a circular arc.
    Round(Arc2),
    /// An ellipse or an elliptic arc.
    Oval(EllipseArc2),
    /// A clamped cubic B-spline.
    Spline(BSpline),
}

/// The two ends of an open curve.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ends2 {
    /// The start point.
    pub start: Point2,
    /// The end point.
    pub end: Point2,
}

/// A run of a curve's parameter, `from` to `to` (for a closed curve `to < from` wraps through the seam).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Span {
    /// Where the piece starts.
    pub from: f64,
    /// Where the piece ends.
    pub to: f64,
}

/// What every module of this crate may ask of a curve. Implemented in this file only.
impl Curve {
    /// The point at parameter `t`.
    #[must_use]
    pub fn at(&self, t: f64) -> Point2 {
        shapes_impl::at(self, t)
    }

    /// The unit tangent at `t`, in the running direction; `None` where the curve has a cusp or zero speed.
    #[must_use]
    pub fn tangent(&self, t: f64) -> Option<Unit2> {
        shapes_impl::tangent(self, t)
    }

    /// The ends, or `None` for a whole circle or ellipse or a closed spline.
    #[must_use]
    pub fn ends(&self) -> Option<Ends2> {
        shapes_impl::ends(self)
    }

    /// The parameter range: [0, 1] for line, arc, ellipse; the knot range for a spline.
    #[must_use]
    pub fn range(&self) -> Span {
        shapes_impl::range(self)
    }

    /// The length.
    #[must_use]
    pub fn length(&self) -> f64 {
        shapes_impl::length(self)
    }

    /// THE BOX OF THE CURVE: exact for a segment and an arc of a circle, the box of its laid points for an ellipse and
    /// a spline.
    #[must_use]
    pub fn bounds(&self) -> Box2 {
        shapes_impl::bounds(self)
    }

    /// A BOX THE CURVE CANNOT LEAVE, read off its numbers without laying it: the ends of a segment, the square of the
    /// whole circle of an arc, the square both half axes of an ellipse reach, the poles of a spline. Wider than
    /// [`Curve::bounds`]: a curve whose box here lies inside another box does not reach out of that one.
    #[must_use]
    pub fn held_in(&self) -> Box2 {
        let about = |centre: Point2, reach: f64| {
            let reach = Vec2 { x: reach, y: reach };
            Box2::of_points([centre - reach, centre + reach])
        };
        match self {
            Curve::Line(line) => Box2::of_points([line.from, line.to]),
            Curve::Round(arc) => about(arc.centre, arc.radius.abs()),
            Curve::Oval(oval) => about(oval.centre, oval.major.length() + oval.minor.length()),
            Curve::Spline(spline) => Box2::of_points(spline.poles().iter().copied()),
        }
    }

    /// The points of the curve laid with sag at most `sag` (see `qymcad_math::tol::sag_for_radius`), first and last
    /// point exactly at the ends.
    #[must_use]
    pub fn polyline(&self, sag: Length) -> Vec<Point2> {
        shapes_impl::polyline(self, sag)
    }

    /// [`Curve::polyline`] WITH HOW FAR ALONG EACH POINT STANDS, 0 at the start and 1 at the end, by the length laid:
    /// what a height that runs evenly along the curve is read at.
    #[must_use]
    pub fn polyline_along(&self, sag: Length) -> Vec<PointAlong> {
        let points = self.polyline(sag);
        let whole: f64 = points.windows(2).map(|pair| pair[0].distance(pair[1])).sum();
        let mut gone = 0.0;
        let mut last = points.first().copied();
        let along = |at: Point2| {
            gone += last.map_or(0.0, |last| last.distance(at));
            last = Some(at);
            PointAlong { at, share: if whole > 0.0 { gone / whole } else { 0.0 } }
        };
        points.into_iter().map(along).collect()
    }

    /// The same curve run the other way. A whole circle or ellipse stays as it is.
    #[must_use]
    pub fn reversed(&self) -> Curve {
        shapes_impl::reversed(self)
    }

    /// The piece between two parameters; on a closed curve a span with `to < from` runs through the seam.
    #[must_use]
    pub fn piece(&self, span: Span) -> Curve {
        shapes_impl::piece(self, span)
    }

    /// True when every number of the curve is finite and its sizes are above zero.
    #[must_use]
    pub fn is_finite(&self) -> bool {
        shapes_impl::is_finite(self)
    }

    /// True when the curve has no ends (whole circle, whole ellipse, closed spline).
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.ends().is_none()
    }
}

/// A point of a curve laid as lines ([`Curve::polyline_along`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointAlong {
    /// The point.
    pub at: Point2,
    /// How far along the curve it stands, from 0 to 1.
    pub share: f64,
}

/// The bodies of the methods above, kept in a private module so this file reads as the types and their signatures.
mod shapes_impl;

pub(crate) use shapes_impl::gauss_over;
