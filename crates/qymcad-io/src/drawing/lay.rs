//! Laying the curves of a drawing file under the place an entity stands in: one rule for DXF and IGES alike.
//!
//! A place is an [`Affine3`] (an INSERT, a subfigure instance, a transform entity). A place that keeps circles
//! circles (a turn, an even scale, a mirror, in the drawing plane) keeps an arc an arc; any other makes of a circle
//! the ellipse it becomes, and an ellipse stays an ellipse under any place (an affine map takes an ellipse to an
//! ellipse). A cubic with even weights is the spline it is, clamped where the file leaves its ends free; a rational
//! spline or one of another degree is evaluated by de Boor's rule on homogeneous points and fitted by the cubic spline
//! of the sketch within [`READ_TOLERANCE`], or, where no fit is found, laid as a run of segments whose corners lie on
//! the curve.

use qymcad_curve2::{Approximation, Arc2, BSpline, Closure, Curve, EllipseArc2, Segment2, Span, Sweep};
use qymcad_math::{Affine3, Angle, Length, Point2, Point3, Vec2};

use crate::drawing::Pen;
use crate::refusal::FileRefusal;

/// How far a curve read from a drawing and laid as a cubic spline may stand from the curve of the file. Laid out
/// as segments, a curve of a drawing was a run of up to 65,536 lines a person could not drag, and a body had a face
/// for each; 0.001 mm is below what a drawing is drawn to.
const READ_TOLERANCE: Length = Length::mm(1e-3);

/// How far a chord of a run of segments may stray from the curve.
const CHORD: f64 = 0.01;

/// The segments a run starts with before it halves where it strays.
const RUN_START: u32 = 32;

/// The most points of one run: past this the run stops halving.
const RUN_MOST: usize = 1 << 16;

/// The share of the run of a parameter below which a span is not halved again.
const RUN_NARROWEST: f64 = 1e-9;

/// Two lengths of a place within this share of each other are one scale; two axes whose dot product is within this
/// share of their lengths are square.
const UNIFORM: f64 = 1e-12;

/// How far out of the drawing plane a place may tilt an axis and still keep arcs arcs.
const IN_PLANE: f64 = 1e-9;

/// A point of the file under a place, flattened onto the drawing plane.
pub(crate) fn at(place: Affine3, p: Point3) -> Point2 {
    let q = place.point(p);
    Point2 { x: q.x, y: q.y }
}

/// A displacement under a place, flattened onto the drawing plane.
fn along(place: Affine3, v: Vec2) -> Vec2 {
    let q = place.linear.apply(qymcad_math::Vec3 { x: v.x, y: v.y, z: 0.0 });
    Vec2 { x: q.x, y: q.y }
}

/// The even scale of a place that keeps circles circles, and whether it mirrors.
#[derive(Clone, Copy)]
pub(crate) struct Uniform {
    pub(crate) scale: f64,
    pub(crate) mirrored: bool,
}

/// The even scale of `place` in the drawing plane, or `None` when it stretches unevenly, shears or tilts the plane.
pub(crate) fn uniform(place: Affine3) -> Option<Uniform> {
    let x = place.linear.x;
    let y = place.linear.y;
    let (sx, sy) = (x.length(), y.length());
    let square = (x.x * y.x + x.y * y.y).abs() <= UNIFORM * sx * sy;
    let even = (sx - sy).abs() <= UNIFORM * sx.max(sy);
    let flat = x.z.abs() <= IN_PLANE * sx.max(1.0) && y.z.abs() <= IN_PLANE * sy.max(1.0);
    (square && even && flat && sx > 0.0).then_some(Uniform { scale: sx, mirrored: x.x * y.y - x.y * y.x < 0.0 })
}

/// A circle or an arc of the file under a place: an arc where the place keeps circles, the ellipse it becomes otherwise.
pub(crate) fn round(place: Affine3, arc: Arc2, pen: &mut Pen) -> Result<(), FileRefusal> {
    if let Some(u) = uniform(place) {
        let centre = at(place, Point3::at(arc.centre, 0.0));
        let start_dir = along(place, Vec2::at_heading(arc.start));
        let sweep = match arc.sweep {
            Sweep::Whole => Sweep::Whole,
            Sweep::Part(s) if u.mirrored => Sweep::Part(Angle::radians(-s.to_radians())),
            Sweep::Part(s) => Sweep::Part(s),
        };
        return pen.push(Curve::Round(Arc2 {
            centre,
            radius: arc.radius * u.scale,
            start: start_dir.heading(),
            sweep,
        }));
    }
    let radius = |v: Vec2| v * arc.radius;
    let diameters = Conjugate {
        centre: at(place, Point3::at(arc.centre, 0.0)),
        along: along(place, radius(Vec2 { x: 1.0, y: 0.0 })),
        across: along(place, radius(Vec2 { x: 0.0, y: 1.0 })),
    };
    match diameters.ellipse(arc.start, arc.sweep) {
        Some(e) => pen.push(Curve::Oval(e)),
        None => fitted(place, &Curve::Round(arc), pen),
    }
}

/// An ellipse by two conjugate semi-diameters: its points `centre + along cos t + across sin t`, what a place that
/// stretches unevenly makes of a circle or of an ellipse (an affine map takes an ellipse to an ellipse).
struct Conjugate {
    centre: Point2,
    along: Vec2,
    across: Vec2,
}

impl Conjugate {
    /// The same ellipse by its square axes, the longer first, its eccentric angles run from `start` through `sweep` of
    /// the conjugate parameter; `None` when the two semi-diameters lie along one line and make no ellipse. Turned by
    /// `t0` with `tan 2 t0 = 2 p.q / (p.p - q.q)`, the axes are `p cos t0 + q sin t0` and `q cos t0 - p sin t0`, and a
    /// point at `t` of the conjugate pair stands at `t - t0` of the axes. So a circle of a block inserted 2 x 1 comes
    /// in as the ellipse it is, one curve, not a run of segments or a spline fitted to it.
    fn ellipse(&self, start: Angle, sweep: Sweep) -> Option<EllipseArc2> {
        let (p, q) = (self.along, self.across);
        if p.cross(q).abs() <= UNIFORM * p.length() * q.length() {
            return None;
        }
        let t0 = 0.5 * (2.0 * p.dot(q)).atan2(p.dot(p) - q.dot(q));
        let (sin, cos) = t0.sin_cos();
        let major = p * cos + q * sin;
        let minor = q * cos - p * sin;
        Some(EllipseArc2 { centre: self.centre, major, minor, start: Angle::radians(start.to_radians() - t0), sweep })
    }
}

/// An ellipse of the file under a place: the ellipse it becomes.
pub(crate) fn oval(place: Affine3, e: EllipseArc2, pen: &mut Pen) -> Result<(), FileRefusal> {
    let centre = at(place, Point3::at(e.centre, 0.0));
    if uniform(place).is_some() {
        return pen.push(Curve::Oval(EllipseArc2 {
            centre,
            major: along(place, e.major),
            minor: along(place, e.minor),
            ..e
        }));
    }
    let diameters = Conjugate { centre, along: along(place, e.major), across: along(place, e.minor) };
    match diameters.ellipse(e.start, e.sweep) {
        Some(stretched) => pen.push(Curve::Oval(stretched)),
        None => fitted(place, &Curve::Oval(e), pen),
    }
}

/// The two ends of a line of the file.
#[derive(Clone, Copy)]
pub(crate) struct Ends3 {
    pub(crate) from: Point3,
    pub(crate) to: Point3,
}

/// A line of the file under a place.
pub(crate) fn line(place: Affine3, ends: Ends3, pen: &mut Pen) -> Result<(), FileRefusal> {
    pen.push(Curve::Line(Segment2 { from: at(place, ends.from), to: at(place, ends.to) }))
}

/// A curve of the file laid under a place as the spline fitted to it, a run of segments where no fit is found.
fn fitted(place: Affine3, curve: &Curve, pen: &mut Pen) -> Result<(), FileRefusal> {
    let range = curve.range();
    let point = |u: f64| at(place, Point3::at(curve.at(range.from + (range.to - range.from) * u), 0.0));
    lay_function(&point, &[], pen)
}

/// A curve given by its points over [0, 1] (`bends`: the parameters its pieces change at) as the spline fitted to
/// it, or as a run of segments.
pub(crate) fn lay_function(point: &dyn Fn(f64) -> Point2, bends: &[f64], pen: &mut Pen) -> Result<(), FileRefusal> {
    let ends_finite = point(0.0).is_finite() && point(1.0).is_finite();
    if ends_finite {
        let off = |q: Point2, u: f64| q.distance(point(u));
        let wanted = Approximation {
            at: point,
            bends,
            closure: Closure::Open,
            off: &off,
            tolerance: READ_TOLERANCE,
            through: None,
        };
        if let Ok(spline) = BSpline::approximate(&wanted) {
            return pen.push(Curve::Spline(spline));
        }
    }
    run(point, Span { from: 0.0, to: 1.0 }, pen)
}

/// A curve given by `point` over `span` as segments, halved wherever a chord's middle strays from the curve by more
/// than [`CHORD`]; the corners lie on the curve.
fn run(point: &dyn Fn(f64) -> Point2, span: Span, pen: &mut Pen) -> Result<(), FileRefusal> {
    let width = span.to - span.from;
    let mut ts: Vec<f64> = (0..=RUN_START).map(|k| span.from + width * f64::from(k) / f64::from(RUN_START)).collect();
    let mut k = 0;
    while k + 1 < ts.len() && ts.len() < RUN_MOST {
        let (Some(&t0), Some(&t1)) = (ts.get(k), ts.get(k + 1)) else { break };
        let middle = f64::midpoint(t0, t1);
        if (Segment2 { from: point(t0), to: point(t1) }).line_distance(point(middle)) > CHORD
            && t1 - t0 > RUN_NARROWEST * width.abs()
        {
            ts.insert(k + 1, middle);
        } else {
            k += 1;
        }
    }
    for w in ts.windows(2) {
        if let [a, b] = w {
            pen.push(Curve::Line(Segment2 { from: point(*a), to: point(*b) }))?;
        }
    }
    Ok(())
}

/// A rational B-spline of the file: its degree, knots, weights and poles.
pub(crate) struct Rational {
    pub(crate) degree: usize,
    pub(crate) knots: Vec<f64>,
    pub(crate) weights: Vec<f64>,
    pub(crate) poles: Vec<Point3>,
    /// The run of the parameter drawn, where the file gives one (IGES); the knots' own range otherwise.
    pub(crate) span: Option<Span>,
}

impl Rational {
    /// Whether its numbers make a curve: one more knot than poles and degree together, knots finite and not going
    /// back, a range that is not empty and whose length is a number, weights finite and above zero, poles finite.
    ///
    /// Reported behaviour: the range of the curve was clamped with `t.clamp(lo, hi)`, which panics when the low end
    /// is above the high one or either is not a number - from the UI thread, ending the program.
    pub(crate) fn makes_a_curve(&self) -> bool {
        let n = self.poles.len();
        let p = self.degree;
        let (Some(lo), Some(hi)) = (self.knots.get(p), self.knots.get(n)) else { return false };
        p >= 1
            && n > p
            && self.knots.len() == n + p + 1
            && self.weights.len() == n
            && self.knots.iter().all(|k| k.is_finite())
            && self.knots.windows(2).all(|k| k.first() <= k.get(1))
            && lo < hi
            && (hi - lo).is_finite()
            && self.weights.iter().all(|w| w.is_finite() && *w > 0.0)
            && self.poles.iter().all(|q| q.is_finite())
            && self
                .span
                .is_none_or(|s| s.from.is_finite() && s.to.is_finite() && s.from < s.to && (s.to - s.from).is_finite())
    }

    /// The parameter range: knot `p` to knot `n`.
    fn range(&self) -> Span {
        if let Some(span) = self.span {
            return span;
        }
        let from = self.knots.get(self.degree).copied().unwrap_or(0.0);
        let to = self.knots.get(self.poles.len()).copied().unwrap_or(from);
        Span { from, to }
    }

    /// The point at `t` (inside the range), by de Boor's rule on homogeneous points.
    fn at(&self, param: f64) -> Point3 {
        let degree = self.degree;
        let count = self.poles.len();
        let knot = |index: usize| self.knots.get(index).copied().unwrap_or(0.0);
        let mut span = degree;
        while span + 1 < count && knot(span + 1) <= param {
            span += 1;
        }
        let mut net: Vec<Homogeneous> = (0..=degree)
            .map(|offset| {
                let index = span - degree + offset;
                let weight = self.weights.get(index).copied().unwrap_or(1.0);
                let pole = self.poles.get(index).copied().unwrap_or(Point3::ORIGIN);
                Homogeneous { x: pole.x * weight, y: pole.y * weight, z: pole.z * weight, w: weight }
            })
            .collect();
        for round in 1..=degree {
            for offset in (round..=degree).rev() {
                let index = span - degree + offset;
                let den = knot(index + degree + 1 - round) - knot(index);
                let share = if den.abs() <= f64::MIN_POSITIVE { 0.0 } else { (param - knot(index)) / den };
                if let (Some(&before), Some(here)) = (net.get(offset - 1), net.get(offset).copied())
                    && let Some(slot) = net.get_mut(offset)
                {
                    *slot = before.lerp(here, share);
                }
            }
        }
        let last = net.get(degree).copied().unwrap_or(Homogeneous { x: 0.0, y: 0.0, z: 0.0, w: 1.0 });
        Point3 { x: last.x / last.w, y: last.y / last.w, z: last.z / last.w }
    }

    /// The curve under a place: as the cubic spline it is where it is one with even weights, else fitted.
    pub(crate) fn lay(&self, place: Affine3, pen: &mut Pen) -> Result<(), FileRefusal> {
        let range = self.range();
        let width = range.to - range.from;
        let even = self.weights.iter().all(|w| (w - self.weights.first().copied().unwrap_or(1.0)).abs() <= UNIFORM * w);
        if self.degree == 3 && even && self.span.is_none() {
            // a cubic with even weights is a spline of the sketch as it is: its poles placed (a place is an affine
            // map), clamped where the file leaves its ends free, its knots run from 0 to 1
            let poles = self.poles.iter().map(|q| at(place, *q)).collect();
            if let Ok(clamped) = BSpline::clamped_over(self.knots.clone(), poles, range) {
                let knots = clamped.knots().iter().map(|k| (k - range.from) / width).collect();
                if let Ok(spline) = BSpline::new(knots, clamped.poles().to_vec(), Closure::Open) {
                    return pen.push(Curve::Spline(spline));
                }
            }
        }
        let bends: Vec<f64> = self
            .knots
            .get(self.degree + 1..self.poles.len())
            .unwrap_or_default()
            .iter()
            .map(|k| (k - range.from) / width)
            .collect();
        let point = |u: f64| at(place, self.at(range.from + width * u.clamp(0.0, 1.0)));
        lay_function(&point, &bends, pen)
    }
}

/// A pole with its weight multiplied in.
#[derive(Clone, Copy)]
struct Homogeneous {
    x: f64,
    y: f64,
    z: f64,
    w: f64,
}

impl Homogeneous {
    /// `self` moved `a` of the way to `other`.
    fn lerp(self, other: Homogeneous, a: f64) -> Homogeneous {
        let mix = |p: f64, q: f64| (1.0 - a) * p + a * q;
        Homogeneous {
            x: mix(self.x, other.x),
            y: mix(self.y, other.y),
            z: mix(self.z, other.z),
            w: mix(self.w, other.w),
        }
    }
}
