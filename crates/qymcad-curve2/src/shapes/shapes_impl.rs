//! The bodies of the curve methods declared in `shapes.rs`, and the derivatives and parameter holding the other
//! modules of the crate build on ([`Curve::velocity`], [`Curve::acceleration`], [`Curve::held`], [`Curve::places`]).

use core::f64::consts::{FRAC_PI_2, TAU};

use qymcad_math::{Angle, Box2, Length, Point2, Unit2, Vec2, tol};

use super::{Arc2, ArcRun, Curve, EllipseArc2, Ends2, Segment2, Span, Sweep};
use crate::contour::default_sag;
use crate::{Closure, Winding};

/// How many pieces the length of an ellipse is summed over, each by a five-point Gauss rule: the error of such a
/// rule on a sixteenth of an ellipse of axis ratio 10 is below 1e-12 of its length.
const OVAL_PIECES: u32 = 16;

/// How many pieces each knot span of a spline is summed over for its length.
const SPLINE_PIECES: u32 = 4;

/// How many even pieces a curve is first laid in for each of its spans, before the pieces are halved until they lie
/// within the sag.
const LAY_PER_SPAN: u32 = 4;

/// The fewest pieces a curve is first laid in.
const LAY_LEAST: u32 = 8;

/// How many times a laid piece is halved at the most: 8 pieces halved 16 times are half a million points, a bound
/// no curve reaches at a sag its size is seen by ([`tol::sag_on_screen`]).
const LAY_DEPTH: u32 = 16;

/// A node of the five-point Gauss-Legendre rule on [-1, 1].
struct GaussNode {
    at: f64,
    weight: f64,
}

/// The five-point Gauss-Legendre rule: exact for polynomials up to degree nine.
const GAUSS: [GaussNode; 5] = [
    GaussNode { at: -0.906_179_845_938_664, weight: 0.236_926_885_056_189 },
    GaussNode { at: -0.538_469_310_105_683, weight: 0.478_628_670_499_366 },
    GaussNode { at: 0.0, weight: 0.568_888_888_888_889 },
    GaussNode { at: 0.538_469_310_105_683, weight: 0.478_628_670_499_366 },
    GaussNode { at: 0.906_179_845_938_664, weight: 0.236_926_885_056_189 },
];

/// A piece of a curve being laid: its run of the parameter and the points at the two ends of it.
#[derive(Clone, Copy)]
struct Laying {
    run: Span,
    start: Point2,
    end: Point2,
}

/// A place a curve is laid at and the point there.
#[derive(Clone, Copy)]
struct LaidPlace {
    t: f64,
    at: Point2,
}

/// A share `part / whole` of a run, counted in equal steps.
#[derive(Clone, Copy, Debug)]
struct Share {
    /// The steps taken.
    part: u32,
    /// The steps in the whole run.
    whole: u32,
}

/// The parameter a share of the way along `run`; the whole run ends exactly at `run.to`.
fn along(run: Span, share: Share) -> f64 {
    let Share { part: k, whole: of } = share;
    if k >= of { run.to } else { run.from + (run.to - run.from) * f64::from(k) / f64::from(of) }
}

pub(super) fn at(curve: &Curve, t: f64) -> Point2 {
    match curve {
        Curve::Line(s) => s.from.lerp(s.to, t),
        Curve::Round(arc) => {
            let w = arc.start.to_radians() + arc.sweep.radians() * t;
            arc.centre + Vec2::at_heading(Angle::radians(w)) * arc.radius
        }
        Curve::Oval(oval) => {
            let w = oval.start.to_radians() + oval.sweep.radians() * t;
            oval.centre + oval.major * w.cos() + oval.minor * w.sin()
        }
        Curve::Spline(b) => b.at(curve.held(t)),
    }
}

pub(super) fn tangent(curve: &Curve, t: f64) -> Option<Unit2> {
    curve.velocity(t).unit()
}

pub(super) fn ends(curve: &Curve) -> Option<Ends2> {
    match curve {
        Curve::Line(s) => Some(Ends2 { start: s.from, end: s.to }),
        Curve::Round(arc) => match arc.sweep {
            Sweep::Whole => None,
            Sweep::Part(_) => Some(Ends2 { start: curve.at(0.0), end: curve.at(1.0) }),
        },
        Curve::Oval(oval) => match oval.sweep {
            Sweep::Whole => None,
            Sweep::Part(_) => Some(Ends2 { start: curve.at(0.0), end: curve.at(1.0) }),
        },
        Curve::Spline(b) => match b.closure() {
            Closure::Closed => None,
            Closure::Open => {
                let poles = b.poles();
                Some(Ends2 { start: poles[0], end: poles[poles.len() - 1] })
            }
        },
    }
}

pub(super) fn range(curve: &Curve) -> Span {
    match curve {
        Curve::Line(_) | Curve::Round(_) | Curve::Oval(_) => Span { from: 0.0, to: 1.0 },
        Curve::Spline(b) => b.range(),
    }
}

pub(super) fn length(curve: &Curve) -> f64 {
    match curve {
        Curve::Line(s) => s.from.distance(s.to),
        Curve::Round(arc) => arc.radius * arc.sweep.radians().abs(),
        Curve::Oval(_) => {
            let whole = curve.range();
            (0..OVAL_PIECES)
                .map(|k| Span {
                    from: along(whole, Share { part: k, whole: OVAL_PIECES }),
                    to: along(whole, Share { part: k + 1, whole: OVAL_PIECES }),
                })
                .map(|piece| gauss_length(curve, piece))
                .sum()
        }
        Curve::Spline(b) => b.kept_length(|| {
            let range = b.range();
            let mut grid = vec![range.from];
            grid.extend(b.inner_knots());
            grid.push(range.to);
            grid.windows(2)
                .flat_map(|w| {
                    let knot_span = Span { from: w[0], to: w[1] };
                    (0..SPLINE_PIECES).map(move |k| Span {
                        from: along(knot_span, Share { part: k, whole: SPLINE_PIECES }),
                        to: along(knot_span, Share { part: k + 1, whole: SPLINE_PIECES }),
                    })
                })
                .map(|piece| gauss_length(curve, piece))
                .sum()
        }),
    }
}

/// THE BOX OF A CURVE: exact for a segment and an arc of a circle (its ends and the points of the circle on the axes
/// that it runs through), the box of its laid points for an ellipse and a spline (within the sag of the exact box). Laid
/// for every curve and every piece of a walk, the points were 60 % of the regions of a sketch of eleven lines and
/// circles (65 of 119 us of the cut, 220 of 306 us of the walk in a release build).
pub(super) fn bounds(curve: &Curve) -> Box2 {
    match curve {
        Curve::Line(s) => Box2::of_points([s.from, s.to]),
        Curve::Round(arc) => {
            let at = |angle: f64| Point2 {
                x: arc.centre.x + arc.radius * angle.cos(),
                y: arc.centre.y + arc.radius * angle.sin(),
            };
            let (from, span) = match arc.sweep {
                Sweep::Whole => (0.0, TAU),
                Sweep::Part(sweep) => {
                    let (start, sweep) = (arc.start.to_radians(), sweep.to_radians());
                    if sweep >= 0.0 { (start, sweep) } else { (start + sweep, -sweep) }
                }
            };
            let axes = (0..4).map(|k| f64::from(k) * FRAC_PI_2).filter(|q| (q - from).rem_euclid(TAU) <= span);
            Box2::of_points([at(from), at(from + span)].into_iter().chain(axes.map(at)))
        }
        Curve::Spline(spline) => spline.kept_bounds(|| Box2::of_points(curve.polyline(default_sag(curve)))),
        Curve::Oval(_) => Box2::of_points(curve.polyline(default_sag(curve))),
    }
}

/// The length along `run` by the five-point Gauss rule on the speed.
fn gauss_length(curve: &Curve, run: Span) -> f64 {
    gauss_over(run, &|t| curve.velocity(t).length()).abs()
}

/// THE INTEGRAL OF `f` ALONG `run` by the five-point Gauss rule: exact for a polynomial of degree nine or less (the
/// area a span of a cubic spline sweeps, of degree five), and the length of a piece of an ellipse within the bound of
/// its pieces.
pub(crate) fn gauss_over(run: Span, f: &dyn Fn(f64) -> f64) -> f64 {
    let half = 0.5 * (run.to - run.from);
    let middle = f64::midpoint(run.to, run.from);
    GAUSS.iter().map(|node| node.weight * f(middle + half * node.at)).sum::<f64>() * half
}

pub(super) fn polyline(curve: &Curve, sag: Length) -> Vec<Point2> {
    match curve {
        Curve::Spline(b) => b.laid_points(sag, || laid(curve, sag)),
        Curve::Line(_) | Curve::Round(_) | Curve::Oval(_) => laid(curve, sag),
    }
}

/// The points of `curve` laid within `sag`, its ends exactly at its ends: the point of each place as the laying worked
/// it out, which is the point at that place - worked out again, an arc was laid with its sine and cosine twice.
fn laid(curve: &Curve, sag: Length) -> Vec<Point2> {
    let mut points: Vec<Point2> = curve.laid_places(sag).into_iter().map(|place| place.at).collect();
    match curve.ends() {
        Some(ends) => {
            if let Some(first) = points.first_mut() {
                *first = ends.start;
            }
            if let Some(last) = points.last_mut() {
                *last = ends.end;
            }
        }
        None => {
            if let (Some(first), Some(last)) = (points.first().copied(), points.last_mut()) {
                *last = first;
            }
        }
    }
    points
}

pub(super) fn reversed(curve: &Curve) -> Curve {
    match curve {
        Curve::Line(s) => Curve::Line(Segment2 { from: s.to, to: s.from }),
        Curve::Round(arc) => match arc.sweep {
            Sweep::Whole => curve.clone(),
            Sweep::Part(angle) => {
                let mut back = *arc;
                back.start = Angle::radians(arc.start.to_radians() + angle.to_radians());
                back.sweep = Sweep::Part(Angle::radians(-angle.to_radians()));
                Curve::Round(back)
            }
        },
        Curve::Oval(oval) => match oval.sweep {
            Sweep::Whole => curve.clone(),
            Sweep::Part(angle) => {
                let mut back = *oval;
                back.start = Angle::radians(oval.start.to_radians() + angle.to_radians());
                back.sweep = Sweep::Part(Angle::radians(-angle.to_radians()));
                Curve::Oval(back)
            }
        },
        Curve::Spline(b) => Curve::Spline(b.reversed()),
    }
}

/// A line of no length where the curve stands at `t`: the piece of no length. [`Curve::is_finite`] is false for it.
fn point_piece(curve: &Curve, t: f64) -> Curve {
    let p = curve.at(t);
    Curve::Line(Segment2 { from: p, to: p })
}

pub(super) fn piece(curve: &Curve, span: Span) -> Curve {
    let closed = curve.is_closed();
    // on a closed curve a span running backwards goes on through the seam
    let through_seam = closed && span.to < span.from;
    let width = if through_seam {
        let range = curve.range();
        span.to - span.from + (range.to - range.from)
    } else {
        span.to - span.from
    };
    match curve {
        Curve::Line(_) => Curve::Line(Segment2 { from: curve.at(span.from), to: curve.at(span.to) }),
        Curve::Round(arc) => {
            let whole = arc.sweep.radians();
            let sweep = whole * width;
            if (arc.radius * sweep).abs() <= tol::SAME_POINT.mm {
                return point_piece(curve, span.from);
            }
            let mut out = *arc;
            out.start = Angle::radians(arc.start.to_radians() + whole * span.from);
            out.sweep = Sweep::of_radians(sweep);
            Curve::Round(out)
        }
        Curve::Oval(oval) => {
            let whole = oval.sweep.radians();
            let sweep = whole * width;
            if (oval.major.length().max(oval.minor.length()) * sweep).abs() <= tol::SAME_POINT.mm {
                return point_piece(curve, span.from);
            }
            let mut out = *oval;
            out.start = Angle::radians(oval.start.to_radians() + whole * span.from);
            out.sweep = Sweep::of_radians(sweep);
            Curve::Oval(out)
        }
        Curve::Spline(b) => {
            if through_seam {
                let range = b.range();
                let before = b.piece(Span { from: span.from, to: range.to });
                let after = b.piece(Span { from: range.from, to: span.to });
                return match (before, after) {
                    (Ok(before), Ok(after)) => Curve::Spline(before.joined(&after)),
                    (Ok(one), Err(_)) | (Err(_), Ok(one)) => Curve::Spline(one),
                    (Err(_), Err(_)) => point_piece(curve, span.from),
                };
            }
            match b.piece(span) {
                Ok(piece) => Curve::Spline(piece),
                Err(_) => point_piece(curve, span.from),
            }
        }
    }
}

pub(super) fn is_finite(curve: &Curve) -> bool {
    match curve {
        Curve::Line(s) => line_finite(s),
        Curve::Round(arc) => round_finite(arc),
        Curve::Oval(oval) => oval_finite(oval),
        Curve::Spline(b) => spline_finite(b),
    }
}

/// Whether a sweep of a curve of `size` is whole, or a part under a whole turn that runs farther than one point.
fn sweep_fine(sweep: Sweep, size: f64) -> bool {
    match sweep {
        Sweep::Whole => true,
        Sweep::Part(angle) => {
            let radians = angle.to_radians();
            radians.is_finite() && radians.abs() < TAU && size * radians.abs() > tol::SAME_POINT.mm
        }
    }
}

/// Whether a line has finite ends apart.
fn line_finite(s: &Segment2) -> bool {
    s.from.is_finite() && s.to.is_finite() && s.from.distance(s.to) > tol::SAME_POINT.mm
}

/// Whether an arc has a finite centre, radius and start, and a sweep that runs.
fn round_finite(arc: &Arc2) -> bool {
    arc.centre.is_finite()
        && arc.radius.is_finite()
        && arc.radius > tol::SAME_POINT.mm
        && arc.start.to_radians().is_finite()
        && sweep_fine(arc.sweep, arc.radius)
}

/// Whether an ellipse has a finite centre, axes and start, and a sweep that runs.
fn oval_finite(oval: &EllipseArc2) -> bool {
    let major = oval.major.length();
    let minor = oval.minor.length();
    oval.centre.is_finite()
        && major.is_finite()
        && minor.is_finite()
        && major > tol::SAME_POINT.mm
        && minor > tol::SAME_POINT.mm
        && oval.start.to_radians().is_finite()
        && sweep_fine(oval.sweep, major.max(minor))
}

/// Whether a spline has two poles apart.
fn spline_finite(b: &crate::BSpline) -> bool {
    let poles = b.poles();
    poles.first().is_some_and(|first| poles.iter().any(|p| p.distance(*first) > tol::SAME_POINT.mm))
}

impl Curve {
    /// The derivative of the point by the parameter at `t`: the way the curve runs there, as fast as it runs per
    /// unit of its parameter.
    #[must_use]
    pub fn velocity(&self, t: f64) -> Vec2 {
        match self {
            Curve::Line(s) => s.to - s.from,
            Curve::Round(arc) => {
                let sweep = arc.sweep.radians();
                let w = arc.start.to_radians() + sweep * t;
                Vec2 { x: -arc.radius * sweep * w.sin(), y: arc.radius * sweep * w.cos() }
            }
            Curve::Oval(oval) => {
                let sweep = oval.sweep.radians();
                let w = oval.start.to_radians() + sweep * t;
                (oval.minor * w.cos() - oval.major * w.sin()) * sweep
            }
            Curve::Spline(b) => b.velocity(self.held(t)),
        }
    }

    /// The second derivative of the point by the parameter at `t`.
    #[must_use]
    pub fn acceleration(&self, t: f64) -> Vec2 {
        match self {
            Curve::Line(_) => Vec2::ZERO,
            Curve::Round(arc) => {
                let sweep = arc.sweep.radians();
                let w = arc.start.to_radians() + sweep * t;
                Vec2::at_heading(Angle::radians(w)) * (-arc.radius * sweep * sweep)
            }
            Curve::Oval(oval) => {
                let sweep = oval.sweep.radians();
                let w = oval.start.to_radians() + sweep * t;
                (oval.major * w.cos() + oval.minor * w.sin()) * (-sweep * sweep)
            }
            Curve::Spline(b) => b.derivatives(self.held(t)).acceleration,
        }
    }

    /// The parameter held on the curve: wrapped round a closed curve, clamped to the range of an open one.
    #[must_use]
    pub fn held(&self, t: f64) -> f64 {
        let range = self.range();
        if t.is_nan() {
            return range.from;
        }
        if self.is_closed() {
            range.from + (t - range.from).rem_euclid(range.to - range.from)
        } else {
            t.clamp(range.from, range.to)
        }
    }

    /// The parameters the curve is laid at, from the start of its range to the end, no piece straying from it by
    /// more than `sag` (never finer than [`tol::SAG_DRAWN_MIN`]): a line its two ends; any other curve laid in even
    /// pieces (a spline in even pieces of every span between its knots, however short its run of the parameter) and each
    /// halved until its chord lies within the sag at a quarter, a half and three quarters of it. One look at
    /// the middle alone misses the sag of a spline at a turn of its curvature: 0.03 mm on an S-shaped span.
    pub(crate) fn places(&self, sag: Length) -> Vec<f64> {
        self.laid_places(sag).into_iter().map(|place| place.t).collect()
    }

    /// The places of [`Curve::places`], each with the point there, worked out as `at` works it out.
    fn laid_places(&self, sag: Length) -> Vec<LaidPlace> {
        let range = self.range();
        if let Curve::Line(_) = self {
            return vec![
                LaidPlace { t: range.from, at: self.at(range.from) },
                LaidPlace { t: range.to, at: self.at(range.to) },
            ];
        }
        let sag = sag.mm.max(tol::SAG_DRAWN_MIN.mm);
        let spans = self.knot_spans();
        let pieces = LAY_PER_SPAN.max(LAY_LEAST.div_ceil(qymcad_value::count32(spans.len()).max(1)));
        let mut start = self.at(range.from);
        let mut out = vec![LaidPlace { t: range.from, at: start }];
        for span in spans {
            for k in 0..pieces {
                let run = Span {
                    from: along(span, Share { part: k, whole: pieces }),
                    to: along(span, Share { part: k + 1, whole: pieces }),
                };
                let end = self.at(run.to);
                self.refine(Laying { run, start, end }, sag, LAY_DEPTH, &mut out);
                start = end;
            }
        }
        out
    }

    /// The runs of the parameter the curve is one polynomial or one conic over: the spans between the knots of a
    /// spline, the whole range of any other curve.
    pub(crate) fn knot_spans(&self) -> Vec<Span> {
        let range = self.range();
        let inner = match self {
            Curve::Spline(b) => b.inner_knots(),
            Curve::Line(_) | Curve::Round(_) | Curve::Oval(_) => Vec::new(),
        };
        let mut from = range.from;
        inner.into_iter().chain([range.to]).map(|to| Span { from: core::mem::replace(&mut from, to), to }).collect()
    }

    /// The end of a laid piece pushed, after the places that split it until it lies within `sag`.
    fn refine(&self, laying: Laying, sag: f64, depth: u32, out: &mut Vec<LaidPlace>) {
        let Laying { run, start, end } = laying;
        let chord = end - start;
        let off = [0.25, 0.5, 0.75]
            .iter()
            .map(|share| {
                let p = self.at(run.from + (run.to - run.from) * share);
                match chord.unit() {
                    Some(way) => way.get().cross(p - start).abs(),
                    None => p.distance(start),
                }
            })
            .fold(0.0, f64::max);
        if depth == 0 || off <= sag {
            out.push(LaidPlace { t: run.to, at: end });
        } else {
            let middle = f64::midpoint(run.from, run.to);
            let mid = self.at(middle);
            self.refine(Laying { run: Span { from: run.from, to: middle }, start, end: mid }, sag, depth - 1, out);
            self.refine(Laying { run: Span { from: middle, to: run.to }, start: mid, end }, sag, depth - 1, out);
        }
    }
}

impl Sweep {
    /// The sweep in radians, signed: a whole turn for [`Sweep::Whole`].
    #[must_use]
    pub fn radians(self) -> f64 {
        match self {
            Sweep::Whole => TAU,
            Sweep::Part(angle) => angle.to_radians(),
        }
    }

    /// The sweep of `radians` radians: the whole curve from a whole turn on.
    #[must_use]
    pub fn of_radians(radians: f64) -> Sweep {
        if radians.abs() >= TAU { Sweep::Whole } else { Sweep::Part(Angle::radians(radians)) }
    }

    /// THE SWEEP OF AN ARC FROM ITS ENDS: from the angle `run.from` to the angle `run.to` the way `winding` turns, in
    /// (0, 2 pi] counter-clockwise or [-2 pi, 0) clockwise. Ends closer than [`tol::DIRECTION`] make a whole turn, so
    /// an arc closed on itself is the whole circle, never one of no length (the rule the document reads its arcs by).
    #[must_use]
    pub fn between(run: ArcRun, winding: Winding) -> Sweep {
        let from = run.from.to_radians();
        let to = run.to.to_radians();
        let radians = match winding {
            Winding::CounterClockwise => {
                let d = (to - from).rem_euclid(TAU);
                if d <= tol::DIRECTION { TAU } else { d }
            }
            Winding::Clockwise => {
                let d = (from - to).rem_euclid(TAU);
                if d <= tol::DIRECTION { -TAU } else { -d }
            }
        };
        Sweep::of_radians(radians)
    }

    /// The same run the other way round: a part of the opposite sign, the whole as it is.
    pub(crate) fn turned_back(self) -> Sweep {
        match self {
            Sweep::Part(angle) => Sweep::Part(Angle::radians(-angle.to_radians())),
            Sweep::Whole => Sweep::Whole,
        }
    }
}

impl Arc2 {
    /// THE SHARE OF THE ARC AT THE DIRECTION OF `p` from its centre: the angle from the start the arc's way, over its
    /// sweep (a whole turn for the whole circle). In [0, 1) on a whole circle; past 1 for a direction outside a part,
    /// up to a whole turn over the sweep.
    #[must_use]
    pub fn share_of(&self, p: Point2) -> f64 {
        let sweep = self.sweep.radians();
        let started = (p - self.centre).heading().to_radians() - self.start.to_radians();
        (started * sweep.signum()).rem_euclid(TAU) / sweep.abs()
    }

    /// THE ARC ABOUT `centre` FROM `ends.start` TO `ends.end`, turning `winding`: its radius the distance of the start
    /// from the centre, its sweep [`Sweep::between`] the angles of the two ends. `None` for a radius within
    /// [`tol::SAME_POINT`].
    #[must_use]
    pub fn from_ends(centre: Point2, ends: Ends2, winding: Winding) -> Option<Arc2> {
        let to_start = ends.start - centre;
        let to_end = ends.end - centre;
        let radius = to_start.length();
        if radius <= tol::SAME_POINT.mm || !radius.is_finite() {
            return None;
        }
        let run = ArcRun { from: to_start.heading(), to: to_end.heading() };
        Some(Arc2 { centre, radius, start: run.from, sweep: Sweep::between(run, winding) })
    }
}

impl EllipseArc2 {
    /// THE ARC OF THIS ELLIPSE FROM `ends.start` TO `ends.end`, turning `winding`: from the eccentric angle of the start
    /// ([`EllipseArc2::eccentric_of`]) by [`Sweep::between`] the eccentric angles of the two. `None` where a semi-axis
    /// is within [`tol::SAME_POINT`], which gives the angles no meaning.
    #[must_use]
    pub fn between_ends(&self, ends: Ends2, winding: Winding) -> Option<EllipseArc2> {
        if self.major.length() <= tol::SAME_POINT.mm || self.minor.length() <= tol::SAME_POINT.mm {
            return None;
        }
        let run = ArcRun { from: self.eccentric_of(ends.start), to: self.eccentric_of(ends.end) };
        Some(EllipseArc2 { start: run.from, sweep: Sweep::between(run, winding), ..*self })
    }
}
