//! A free form fitted to the points of a region: one bicubic B-spline surface over the whole region, as a smooth wall
//! is laid - not a mosaic of the primitives that lie on it strip by strip. The region is laid flat by projecting it on
//! the plane square to its mean normal, the surface is fitted to its points by least squares, and its spans are
//! doubled until every corner lies within the tolerance.

use qymcad_math::basis::{SpanAt, functions};
use qymcad_math::linalg::{self, DenseMatrix, Entry, Shape, SparseRows};
use qymcad_math::{Angle, Point3, Unit3, Vec3};

use crate::geometry::{across, round_count};
use qymcad_value::real;

/// The degree of the surface in each direction.
const DEGREE: usize = 3;

/// The basis functions not zero at a parameter: one more than the degree.
const SUPPORT: usize = DEGREE + 1;

/// The most spans a direction is given: 21 poles across, 441 in all - past that a region is not one smooth wall, and
/// the solve grows as the cube of the poles.
const MOST_SPANS: usize = 18;

/// How far a normal of the region may turn from the mean before the region stops lying flat on the mean's plane: past
/// a right angle the projection folds the region over itself.
const MOST_TURN: Angle = Angle::radians(75.0 * core::f64::consts::PI / 180.0);

/// The fewest points a surface of one span (16 poles) is fitted to.
const FEWEST_POINTS: usize = 16;

/// How far one direction of the flattened region may outrun the other in giving spans: four times.
const MOST_ASPECT: f64 = 4.0;

/// How much a point amid a triangle weighs against a corner. It stands off the wall by the triangle's sag, always to
/// the same side, and at full weight it pulled the surface off the corners by half of that: measured on a vault of 60
/// x 60 cells, the corners stayed 0.0062 off every surface up to 18 x 18 spans, against a sag of 0.0055. Its weight is
/// to keep the surface from bowing across a big triangle, not to hold it.
const AMID_WEIGHT: f64 = 0.05;

/// The smoothing of the poles: a millionth of the fit's weight per point, on the second differences of the poles, so
/// a pole no point reaches follows its neighbours rather than being left undetermined.
const SMOOTHING: f64 = 1e-6;

/// The least extent of a flattened region along an axis, so a region with no width still divides.
const LEAST_EXTENT: f64 = 1e-12;

/// A place on a [`SurfaceSpline`]: both numbers in [0, 1] over the region it was fitted to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Param {
    /// Along the first direction.
    pub u: f64,
    /// Along the second direction.
    pub v: f64,
}

/// Where a flattened region starts along one axis of its plane, and how long it runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParamSpan {
    /// The coordinate of the start.
    pub start: f64,
    /// The length.
    pub length: f64,
}

/// How a region was laid flat for its fit: the two axes of the plane and the span of the region along each. A point
/// `q` of the region sits at `u = (q . first - u.start) / u.length`, `v = (q . second - v.start) / v.length`, where
/// the surface passes within the tolerance of it - so an edge of the region is laid on the surface by the same rule,
/// with no search.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplineFrame {
    /// The axis `u` runs along.
    pub first: Unit3,
    /// The axis `v` runs along; `first x second` is the region's mean normal, pointing out.
    pub second: Unit3,
    /// The span of the region along `first`.
    pub u: ParamSpan,
    /// The span of the region along `second`.
    pub v: ParamSpan,
}

impl SplineFrame {
    /// Where point `q` lies in the parameters of a surface laid in this frame.
    #[must_use]
    pub fn param_of(self, q: Point3) -> Param {
        let at = q.to_vec();
        Param {
            u: (at.dot(self.first.get()) - self.u.start) / self.u.length,
            v: (at.dot(self.second.get()) - self.v.start) / self.v.length,
        }
    }
}

/// A bicubic B-spline surface: clamped uniform knots in each direction, the poles row by row (`poles_u` of them along
/// `u` in a row, `poles_v` rows), as the kernel's B-spline surface takes them. Made only by the fit, so the counts,
/// the knots and the poles always agree.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceSpline {
    knots_u: Vec<f64>,
    knots_v: Vec<f64>,
    poles_u: usize,
    poles_v: usize,
    poles: Vec<Point3>,
    frame: SplineFrame,
}

/// The weights of the basis functions not zero at a parameter, and the first pole they weigh.
struct Basis {
    first: usize,
    weights: [f64; SUPPORT],
}

impl SurfaceSpline {
    /// The knots along `u`, clamped: four zeros, the inner knots, four ones.
    #[must_use]
    pub fn knots_u(&self) -> &[f64] {
        &self.knots_u
    }

    /// The knots along `v`.
    #[must_use]
    pub fn knots_v(&self) -> &[f64] {
        &self.knots_v
    }

    /// How many poles a row holds (along `u`).
    #[must_use]
    pub fn poles_u(&self) -> usize {
        self.poles_u
    }

    /// How many rows there are (along `v`).
    #[must_use]
    pub fn poles_v(&self) -> usize {
        self.poles_v
    }

    /// The poles, row by row.
    #[must_use]
    pub fn poles(&self) -> &[Point3] {
        &self.poles
    }

    /// How the region was laid flat.
    #[must_use]
    pub fn frame(&self) -> SplineFrame {
        self.frame
    }

    /// Where point `q` of the region lies in the parameters of the surface.
    #[must_use]
    pub fn param_of(&self, q: Point3) -> Param {
        self.frame.param_of(q)
    }

    /// The point of the surface at `at`, each parameter clamped into [0, 1].
    #[must_use]
    pub fn at(&self, at: Param) -> Point3 {
        let along_u = basis(&self.knots_u, self.poles_u, at.u);
        let along_v = basis(&self.knots_v, self.poles_v, at.v);
        let mut sum = Vec3::ZERO;
        for (b, weight_v) in along_v.weights.iter().enumerate() {
            for (a, weight_u) in along_u.weights.iter().enumerate() {
                let pole = (along_v.first + b) * self.poles_u + along_u.first + a;
                if let Some(p) = self.poles.get(pole) {
                    sum += p.to_vec() * (weight_u * weight_v);
                }
            }
        }
        Point3::from_vec(sum)
    }
}

/// Clamped uniform knots for `spans` spans: `SUPPORT` zeros, the inner knots, `SUPPORT` ones.
fn knots(spans: usize) -> Vec<f64> {
    let mut out = vec![0.0; SUPPORT];
    out.extend((1..spans).map(|i| real(i) / real(spans)));
    out.extend(core::iter::repeat_n(1.0, SUPPORT));
    out
}

/// The basis functions not zero at `t` ([`qymcad_math::basis::functions`]), `t` clamped into [0, 1].
fn basis(knots: &[f64], poles: usize, t: f64) -> Basis {
    let t = t.clamp(0.0, 1.0);
    let knot = |i: usize| knots.get(i).copied().unwrap_or(1.0);
    // the span: the last knot interval starting at or before t, never past the last real one
    let mut span = DEGREE;
    while span + 1 < poles && knot(span + 1) <= t {
        span += 1;
    }
    Basis { first: span - DEGREE, weights: functions(knots, SpanAt { span, t }, DEGREE) }
}

/// The points a wall is fitted through, with the normal at each, and how many of them (the first) are corners held
/// firmly.
pub(crate) struct Samples<'a> {
    pub(crate) points: &'a [Point3],
    pub(crate) normals: &'a [Unit3],
    pub(crate) firm: usize,
}

/// How near the surface the points must lie: the firm ones within `firm`, the rest within `loose`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Within {
    pub(crate) firm: f64,
    pub(crate) loose: f64,
}

/// THE FREE FORM THROUGH THE SAMPLES, every firm point within `within.firm` of it and every other within
/// `within.loose`; `None` where the points do not lie flat enough to be laid on one plane, or no surface of up to
/// `MOST_SPANS` spans holds them.
pub(crate) fn fit_held(samples: &Samples<'_>, within: Within) -> Option<SurfaceSpline> {
    if samples.points.len() < FEWEST_POINTS {
        return None;
    }
    let mean = samples.normals.iter().fold(Vec3::ZERO, |sum, n| sum + n.get()).unit()?;
    let least = MOST_TURN.cos();
    if samples.normals.iter().any(|n| n.get().dot(mean.get()) < least) {
        return None;
    }
    // the region laid flat: two axes square to the mean normal, the coordinates along them scaled into [0, 1]
    let axes = across(mean);
    let span_of = |axis: Unit3| {
        let low = samples.points.iter().map(|p| p.to_vec().dot(axis.get())).fold(f64::MAX, f64::min);
        let high = samples.points.iter().map(|p| p.to_vec().dot(axis.get())).fold(f64::MIN, f64::max);
        ParamSpan { start: low, length: (high - low).max(LEAST_EXTENT) }
    };
    let frame = SplineFrame { first: axes.x, second: axes.y, u: span_of(axes.x), v: span_of(axes.y) };
    let params: Vec<Param> = samples.points.iter().map(|p| frame.param_of(*p)).collect();
    // spans in proportion to the region's extent, doubled until it holds
    let aspect = (frame.u.length / frame.v.length).clamp(1.0 / MOST_ASPECT, MOST_ASPECT).sqrt();
    let mut spans = 1.0;
    loop {
        let along_u = round_count(spans * aspect).clamp(1, MOST_SPANS);
        let along_v = round_count(spans / aspect).clamp(1, MOST_SPANS);
        let surface = solve(samples, &params, Spans { u: along_u, v: along_v }, frame)?;
        if holds(&surface, samples, &params, within) {
            return Some(surface);
        }
        if along_u >= MOST_SPANS && along_v >= MOST_SPANS {
            return None;
        }
        spans *= 2.0;
    }
}

/// Whether every point lies within its distance of `surface`.
fn holds(surface: &SurfaceSpline, samples: &Samples<'_>, params: &[Param], within: Within) -> bool {
    samples.points.iter().zip(params).enumerate().all(|(k, (p, at))| {
        let limit = if k < samples.firm { within.firm } else { within.loose };
        surface.at(*at).distance(*p) <= limit
    })
}

/// The spans of a surface along each direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spans {
    u: usize,
    v: usize,
}

/// The least-squares surface of `spans` through the points at `params` - the firm ones at full weight, the rest at
/// `AMID_WEIGHT` - kept smooth where the region leaves the square of its parameters empty: the second differences of
/// the poles along each direction weigh in a little.
fn solve(samples: &Samples<'_>, params: &[Param], spans: Spans, frame: SplineFrame) -> Option<SurfaceSpline> {
    let knots_u = knots(spans.u);
    let knots_v = knots(spans.v);
    let poles_u = spans.u + DEGREE;
    let poles_v = spans.v + DEGREE;
    let count = poles_u * poles_v;
    let mut normal = vec![0.0; count * count];
    let mut sides = vec![Vec3::ZERO; count];
    for (index, (point, at)) in samples.points.iter().zip(params).enumerate() {
        let weight = if index < samples.firm { 1.0 } else { AMID_WEIGHT };
        let along_u = basis(&knots_u, poles_u, at.u);
        let along_v = basis(&knots_v, poles_v, at.v);
        let mut touched = Vec::with_capacity(SUPPORT * SUPPORT);
        for (row, weight_v) in along_v.weights.iter().enumerate() {
            for (column, weight_u) in along_u.weights.iter().enumerate() {
                touched.push(PoleWeight {
                    pole: (along_v.first + row) * poles_u + along_u.first + column,
                    weight: weight_u * weight_v,
                });
            }
        }
        for first in &touched {
            for second in &touched {
                normal[first.pole * count + second.pole] += weight * first.weight * second.weight;
            }
            sides[first.pole] += point.to_vec() * (weight * first.weight);
        }
    }
    let lambda = SMOOTHING * real(samples.points.len()) / real(count);
    let mut bend = |run: [usize; 3]| {
        let factors = [1.0, -2.0, 1.0];
        for (i, fi) in run.iter().zip(factors) {
            for (j, fj) in run.iter().zip(factors) {
                normal[i * count + j] += lambda * fi * fj;
            }
        }
    };
    for row in 0..poles_v {
        for column in 1..poles_u - 1 {
            bend([row * poles_u + column - 1, row * poles_u + column, row * poles_u + column + 1]);
        }
    }
    for column in 0..poles_u {
        for row in 1..poles_v - 1 {
            bend([(row - 1) * poles_u + column, row * poles_u + column, (row + 1) * poles_u + column]);
        }
    }
    let poles = solve_poles(&normal, &sides)?;
    Some(SurfaceSpline { knots_u, knots_v, poles_u, poles_v, poles, frame })
}

/// A pole and its weight at one point.
struct PoleWeight {
    pole: usize,
    weight: f64,
}

/// The poles solving the normal equations `normal x = sides` (`normal` dense, square, row by row) by the program's one
/// sparse Cholesky solve.
fn solve_poles(normal: &[f64], sides: &[Vec3]) -> Option<Vec<Point3>> {
    let count = sides.len();
    let mut system = SparseRows::new(Shape { rows: count, columns: count });
    for row in 0..count {
        for column in 0..=row {
            let value = normal[row * count + column];
            if value.abs() > 0.0 {
                system.push(Entry { row, column, value });
            }
        }
    }
    let rows: Vec<Vec<f64>> = sides.iter().map(|s| vec![s.x, s.y, s.z]).collect();
    let solved = linalg::solve_spd(&system, &DenseMatrix::from_rows(&rows)?).ok()?;
    let xs = solved.column_values(0)?;
    let ys = solved.column_values(1)?;
    let zs = solved.column_values(2)?;
    Some(xs.iter().zip(&ys).zip(&zs).map(|((x, y), z)| Point3 { x: *x, y: *y, z: *z }).collect())
}

#[cfg(test)]
mod tests;
