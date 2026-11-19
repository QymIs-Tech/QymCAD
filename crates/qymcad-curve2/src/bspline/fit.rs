//! Splines fitted to points: least squares on given knots (open or periodic) and the adaptive approximation of a
//! curve of another form (an offset, an ellipse) within a tolerance.

use qymcad_math::{Angle, Length, Point2, Vec2};

use super::{BSpline, DEGREE, ORDER, Place, PlaneSystem, SplineRefusal, basis, span_index};
use crate::{Closure, Ends2, Span};

/// How many even places a span is fitted by, before the places where the curve turns fast.
const FIT_LOOKS: u32 = 8;

/// How many even places from one place a curve is fitted by to the next the fit is checked at: the place and the
/// quarters. Checked at the place and half way only, the offset 4.3 of an open spline of 11 poles was let through a
/// span with a point 0.01005 mm off between the two, past the tolerance of 0.01 mm; checked at the quarters too, the
/// span is cut and the worst point stands 0.003 mm off.
const CHECKS_BETWEEN: u32 = 4;

/// How far the curve may turn between two places it is fitted by.
const FIT_TURN: Angle = Angle::radians(core::f64::consts::PI / 18.0);

/// How far the curve may turn along one span of the first fit. A cubic does not follow a half turn, and a least
/// squares fit missing it rings along the whole curve: the offset 0.5 of a closed spline of 82 nodes, whose normal
/// turns half a turn along one span round a bend of 2.35 mm, stood a median 0.1 mm off on its own knots and was cut
/// up to 415 poles. 30 deg a span keeps every span followable.
const SPAN_TURN: Angle = Angle::radians(core::f64::consts::PI / 6.0);

/// The narrowest span of a fit that is cut again, as a share of the parameter. Where the curve jumps (the offset of
/// a spline turning back on itself, its normal turning half a turn at a point) no cubic follows it however short,
/// and cutting on ran to the most spans, every cut a fit of all of them: 11.5 s for one offset of a spline of three
/// nodes. 1e-6 of the parameter is far below any span a person can see on a curve under 10 m.
const NARROWEST_CUT: f64 = 1e-6;

/// Bends of the curve closer than this share of the parameter to each other or to an end begin one knot, not two:
/// the same 1e-6 as [`NARROWEST_CUT`], so no first knot makes a span the fit would refuse to cut.
const BEND_MARGIN: f64 = NARROWEST_CUT;

/// The chords of a run the turning of a curve along it is read on.
const TURN_CHORDS: u32 = 16;

/// How many times a stretch between two fit places is halved at the most while the curve turns on it too fast.
const FINER_DEPTH: u32 = 10;

/// How many rounds of cutting spans that turn too far run before the first fit.
const SHARP_ROUNDS: u32 = 12;

/// A point a curve is fitted to and the parameter of the curve it should stand at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FitSample {
    /// The parameter, in [0, 1].
    pub t: f64,
    /// The point.
    pub at: Point2,
}

/// A curve to approximate by [`BSpline::approximate`].
pub struct Approximation<'a> {
    /// The point at each parameter from 0 to 1.
    pub at: &'a dyn Fn(f64) -> Point2,
    /// The parameters its bends change at, to begin the knots with.
    pub bends: &'a [f64],
    /// Whether it closes on itself.
    pub closure: Closure,
    /// How far a point stands off it at a parameter: the distance to the point of the curve there, or to the curve
    /// it should stand by.
    pub off: &'a dyn Fn(Point2, f64) -> f64,
    /// How far the fit may stray.
    pub tolerance: Length,
    /// The ends an open fit must pass through exactly, if not the points at 0 and 1.
    pub through: Option<Ends2>,
}

/// What a pole of a fit is: one of the unknowns, by its index among them, or held where the curve must start or end.
#[derive(Clone, Copy, Debug)]
enum Role {
    Free(usize),
    Pinned(Point2),
}

/// A pole and the weight of its basis function at a place of the curve.
#[derive(Clone, Copy, Debug)]
struct Weighted {
    pole: usize,
    weight: f64,
}

/// The weights of the four poles at a parameter.
type Weights<'a> = dyn Fn(f64) -> [Weighted; ORDER] + 'a;

/// The role of a pole by its index.
type Roles<'a> = dyn Fn(usize) -> Role + 'a;

impl BSpline {
    /// The curve fitted to `samples` by least squares, its inner knots `inner` (in (0, 1), increasing): an open one
    /// through the first sample and the last, a closed one periodic (curvature unbroken where it closes too), at
    /// least four spans. Each span needs samples of its own.
    ///
    /// # Errors
    /// [`SplineRefusal::NoFit`] where the system has no single answer; a refusal of [`BSpline::new`] for knots that
    /// are not increasing inside (0, 1).
    pub fn fit(samples: &[FitSample], inner: &[f64], closure: Closure) -> Result<BSpline, SplineRefusal> {
        match closure {
            Closure::Open => fit_open(samples, inner),
            Closure::Closed => fit_closed(samples, inner),
        }
    }

    /// The curve approximated by a cubic B-spline within its tolerance: the knots begun at its bends (at least four
    /// spans of a loop), the poles fitted by least squares to places laid by its turning, and a span standing off the
    /// curve by more than the tolerance at a place it is fitted by, or a quarter, half or three quarters of the way to the
    /// next, cut in two, the rest kept
    /// - until every span holds or the spans are 16 times the bends and 256 more, the best fit then.
    ///
    /// # Errors
    /// [`SplineRefusal::NoFit`] where no fit has an answer.
    pub fn approximate(curve: &Approximation<'_>) -> Result<BSpline, SplineRefusal> {
        let least = match curve.closure {
            Closure::Closed => ORDER,
            Closure::Open => 1,
        };
        let mut knots: Vec<f64> =
            curve.bends.iter().copied().filter(|u| *u > BEND_MARGIN && *u < 1.0 - BEND_MARGIN).collect();
        knots.sort_by(f64::total_cmp);
        knots.dedup_by(|a, b| (*a - *b).abs() < BEND_MARGIN);
        while knots.len() + 1 < least {
            let grid = grid_of(&knots);
            let widest = (0..grid.len() - 1)
                .max_by(|a, b| (grid[a + 1] - grid[*a]).total_cmp(&(grid[b + 1] - grid[*b])))
                .unwrap_or(0);
            knots.insert(widest, f64::midpoint(grid[widest], grid[widest + 1]));
        }
        for _ in 0..SHARP_ROUNDS {
            let grid = grid_of(&knots);
            let sharp: Vec<usize> = (0..grid.len() - 1)
                .filter(|k| turn_along(curve.at, Span { from: grid[*k], to: grid[k + 1] }) > SPAN_TURN.to_radians())
                .collect();
            if sharp.is_empty() {
                break;
            }
            for k in sharp.iter().rev() {
                knots.insert(*k, f64::midpoint(grid[*k], grid[k + 1]));
            }
        }
        let most = 16 * (knots.len() + 1) + 256;
        let mut best: Option<BSpline> = None;
        loop {
            let grid = grid_of(&knots);
            let spans = grid.len() - 1;
            let looks: Vec<Vec<f64>> =
                (0..spans).map(|k| fit_places(curve.at, Span { from: grid[k], to: grid[k + 1] })).collect();
            let mut samples: Vec<FitSample> =
                looks.iter().flatten().map(|t| FitSample { t: *t, at: (curve.at)(*t) }).collect();
            if curve.closure == Closure::Open {
                let ends = curve.through.unwrap_or(Ends2 { start: (curve.at)(0.0), end: (curve.at)(1.0) });
                if let Some(first) = samples.first_mut() {
                    first.at = ends.start;
                }
                samples.push(FitSample { t: 1.0, at: ends.end });
            }
            let Ok(fitted) = BSpline::fit(&samples, &knots, curve.closure) else { break };
            let astray: Vec<usize> = (0..spans)
                .filter(|k| grid[k + 1] - grid[*k] > NARROWEST_CUT)
                .filter(|k| {
                    let places = &looks[*k];
                    let nexts = places.iter().skip(1).chain(std::iter::once(&grid[k + 1]));
                    places.iter().zip(nexts).any(|(here, next)| {
                        (0..CHECKS_BETWEEN).any(|part| {
                            let u = here + (next - here) * f64::from(part) / f64::from(CHECKS_BETWEEN);
                            (curve.off)(fitted.at(u), u) > curve.tolerance.mm
                        })
                    })
                })
                .collect();
            let done = astray.is_empty() || spans >= most;
            best = Some(fitted);
            if done {
                break;
            }
            for k in astray.iter().rev() {
                knots.insert(*k, f64::midpoint(grid[*k], grid[k + 1]));
            }
        }
        best.ok_or(SplineRefusal::NoFit)
    }
}

/// The parameters 0, the knots and 1.
fn grid_of(knots: &[f64]) -> Vec<f64> {
    std::iter::once(0.0).chain(knots.iter().copied()).chain(std::iter::once(1.0)).collect()
}

/// A share `part / whole` of a run, counted in equal steps.
#[derive(Clone, Copy, Debug)]
struct Share {
    /// The steps taken.
    part: u32,
    /// The steps in the whole run.
    whole: u32,
}

/// The parameter a share of the way along `run`.
fn along(run: Span, share: Share) -> f64 {
    let Share { part: k, whole: of } = share;
    run.from + (run.to - run.from) * f64::from(k) / f64::from(of)
}

/// How far the curve turns along `run`, read on [`TURN_CHORDS`] chords of it.
fn turn_along(at: &dyn Fn(f64) -> Point2, run: Span) -> f64 {
    let points: Vec<Point2> =
        (0..=TURN_CHORDS).map(|k| at(along(run, Share { part: k, whole: TURN_CHORDS }))).collect();
    let chords: Vec<Vec2> = points.windows(2).map(|w| w[1] - w[0]).filter(|c| c.unit().is_some()).collect();
    chords.windows(2).map(|w| w[0].angle_to(w[1]).to_radians()).sum()
}

/// The places a span is fitted and checked by: its start and the places within it, [`FIT_LOOKS`] even places, each
/// stretch between two of them cut in two while the curve turns on it by more than [`FIT_TURN`]. Round the outside
/// of a bend tighter than the distance an offset turns half a turn between two even places, a fit to those alone did
/// not see the turn: the error stood at 7.8 mm on a spline of 39 nodes offset 3.
fn fit_places(at: &dyn Fn(f64) -> Point2, run: Span) -> Vec<f64> {
    let mut out = Vec::new();
    for k in 0..FIT_LOOKS {
        finer(
            at,
            Span {
                from: along(run, Share { part: k, whole: FIT_LOOKS }),
                to: along(run, Share { part: k + 1, whole: FIT_LOOKS }),
            },
            FINER_DEPTH,
            &mut out,
        );
    }
    out
}

/// The start of `run` pushed, after the places that split it while the curve turns on it by more than [`FIT_TURN`].
fn finer(at: &dyn Fn(f64) -> Point2, run: Span, depth: u32, out: &mut Vec<f64>) {
    let middle = f64::midpoint(run.from, run.to);
    let (start, mid, end) = (at(run.from), at(middle), at(run.to));
    let (first, second) = (mid - start, end - mid);
    let turns = match (first.unit(), second.unit()) {
        (Some(a), Some(b)) => a.get().dot(b.get()) < FIT_TURN.cos(),
        (Some(_) | None, None) | (None, Some(_)) => false,
    };
    if depth > 0 && turns {
        finer(at, Span { from: run.from, to: middle }, depth - 1, out);
        finer(at, Span { from: middle, to: run.to }, depth - 1, out);
    } else {
        out.push(run.from);
    }
}

/// The poles of the least squares fit of `samples`: the weights of the four poles at each place by `weights`, each
/// pole free or pinned by `role`, `unknowns` of them free; the normal equations solved by the linear algebra of the
/// program.
fn least_squares(
    samples: &[FitSample],
    unknowns: usize,
    weights: &Weights<'_>,
    role: &Roles<'_>,
) -> Option<Vec<Point2>> {
    let mut system = PlaneSystem::of_size(unknowns);
    for sample in samples {
        let row = weights(sample.t);
        let mut rest = sample.at.to_vec();
        for entry in &row {
            if let Role::Pinned(pole) = role(entry.pole) {
                rest -= pole.to_vec() * entry.weight;
            }
        }
        for one in &row {
            let Role::Free(one_at) = role(one.pole) else { continue };
            system.sides[one_at] += rest * one.weight;
            for other in &row {
                if let Role::Free(other_at) = role(other.pole)
                    && one_at >= other_at
                {
                    system.add(Place { row: one_at, column: other_at }, one.weight * other.weight);
                }
            }
        }
    }
    let solved = system.solve()?;
    Some(solved.into_iter().map(|v| Point2::ORIGIN + v).collect())
}

/// The open curve fitted to `samples`, clamped, through the first sample and the last.
fn fit_open(samples: &[FitSample], inner: &[f64]) -> Result<BSpline, SplineRefusal> {
    let (Some(first), Some(last)) = (samples.first(), samples.last()) else { return Err(SplineRefusal::NoFit) };
    let (first, last) = (first.at, last.at);
    let mut knots = vec![0.0; ORDER];
    knots.extend_from_slice(inner);
    knots.extend([1.0; ORDER]);
    // the knots are checked before the basis functions read them
    BSpline::new(knots.clone(), vec![first; inner.len() + ORDER], Closure::Open)?;
    let count = inner.len() + ORDER;
    let weights = |t: f64| {
        let t = t.clamp(0.0, 1.0);
        let span = span_index(&knots, t);
        let row = basis::functions(&knots, basis::SpanAt { span, t }, DEGREE);
        std::array::from_fn(|q| Weighted { pole: span - DEGREE + q, weight: row[q] })
    };
    let role = |j: usize| {
        if j == 0 {
            Role::Pinned(first)
        } else if j + 1 == count {
            Role::Pinned(last)
        } else {
            Role::Free(j - 1)
        }
    };
    let free = least_squares(samples, count - 2, &weights, &role).ok_or(SplineRefusal::NoFit)?;
    let mut poles = vec![first];
    poles.extend(free);
    poles.push(last);
    BSpline::new(knots, poles, Closure::Open)
}

/// The closed curve fitted to `samples`, periodic (pole k and pole k + m one pole, m the spans), then clamped at its
/// start. At least four spans.
fn fit_closed(samples: &[FitSample], inner: &[f64]) -> Result<BSpline, SplineRefusal> {
    let mut at = vec![0.0];
    at.extend_from_slice(inner);
    at.push(1.0);
    let spans = at.len() - 1;
    if spans < ORDER || at.windows(2).any(|w| w[1] <= w[0]) {
        return Err(SplineRefusal::NoFit);
    }
    // the knots carried a turn on either side
    let mut knots: Vec<f64> = (0..DEGREE).map(|q| at[spans - DEGREE + q] - 1.0).collect();
    knots.extend_from_slice(&at);
    knots.extend((1..=DEGREE).map(|q| at[q] + 1.0));
    let weights = |t: f64| {
        let t = t.clamp(0.0, 1.0);
        let j = at.partition_point(|k| *k <= t).saturating_sub(1).min(spans - 1);
        let row = basis::functions(&knots, basis::SpanAt { span: j + DEGREE, t }, DEGREE);
        std::array::from_fn(|q| Weighted { pole: (j + q) % spans, weight: row[q] })
    };
    let free = least_squares(samples, spans, &weights, &Role::Free).ok_or(SplineRefusal::NoFit)?;
    let poles: Vec<Point2> = (0..spans + DEGREE).map(|k| free[k % spans]).collect();
    let net = super::Net { knots, poles }.cut(Span { from: 0.0, to: 1.0 }).ok_or(SplineRefusal::NoFit)?;
    BSpline::new(net.knots, net.poles, Closure::Closed)
}
