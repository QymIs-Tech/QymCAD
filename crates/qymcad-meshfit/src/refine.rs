//! The two least-squares jobs of the recognition, both run by the program's one Levenberg-Marquardt engine
//! ([`lm::minimise`]):
//!
//! - [`refine`] / [`refined`]: the numbers of a fitted surface brought onto the corners of its region. The corners of
//!   a CAD mesh lie on the surface, so the minimum is the exact surface; a first guess from the triangles' middles is
//!   off by the tessellation's own sag.
//! - [`settle`]: a point brought onto the surfaces it should lie on as nearly as they allow, on a leash round where it
//!   started.

use qymcad_math::linalg::{Entry, SparseRows};
use qymcad_math::lm::{self, Damping, LmOutcome, LmSettings, LmVerdict, NoDeadline, Residuals, StopWhen, Stride};
use qymcad_math::{Point3, Relative, tol};

use qymcad_value::real;

/// A first fit is refined on a few corners in one run of up to 23 steps, and taken - then refined in full - if that
/// brings it within this many tolerances. The run stops at the third step if the miss has not halved. Measured: a
/// torus from a print program's mesh went 0.33 -> 0.0096 in three steps and on to 4e-6 mm, a cone of a CAD kernel to
/// 1e-7 - far inside one tolerance; on an organic mesh of 225 154 triangles a threshold of ten tolerances let 54 338
/// unions through to the full refine, and 1 606 of 36 875 of them then lay on the surface - the rest took 10 s for
/// nothing.
pub(crate) const SHORT_REFINE_TO: f64 = 1.0;

/// How far past the tolerance a single corner may lie after the short run for the full refine to be worth it. THE
/// WORST CORNER, NOT THE MEAN: two dozen corners of an organic patch take a torus of seven numbers within the
/// tolerance on the mean and still leave a corner out, so the union never lies on it. Measured: 25 114 such fits,
/// 1 576 of them lying on the surface; a fit of a CAD mesh is off by 1e-6 at its worst corner after the short run.
const WORST_OFF: f64 = 1.0;

/// The short run: up to 23 steps on at most 60 corners - enough to tell a torus band of some sixty from an organic
/// patch - given up at the third step when the miss has not halved.
const SHORT_STEPS: u32 = 23;
const SHORT_CORNERS: usize = 60;
const SHORT_GIVE_UP_AT: u32 = 3;

/// A fit within the acceptance on the mean whose worst corner stands past it is run on for this many more steps, to
/// this share of the acceptance; taken only if its worst corner then comes within. The short run stops as soon as the
/// mean is within, and a fit closing in on corners that lie on its surface stopped with its worst corner a hair past:
/// measured on a strip of a wall, seven corners over 60 deg of a cylinder of 10, a mean of 0.000228 against 0.000228
/// accepted, the worst corner 0.000281 off. A fit of an organic patch stays where it is and is still turned down:
/// stopping the short run at half the acceptance instead let strips of cylinders through on a smooth handle of
/// 178 032 triangles: 680 cylinders, against 390 with the short run stopped at the acceptance.
/// Given up at the fourth step when the mean has not halved: a fit that closes in on its corners halves it, one of an
/// organic patch stays put. Run to its end on every fit past the acceptance, the handle took 45.9 s against 38.4 with no
/// closing run; given up at the second or third step, the strip of a wall stopped short of its cylinder.
const CLOSING_STEPS: u32 = 6;
const CLOSING_TO: f64 = 10.0;
const CLOSING_GIVE_UP_AT: u32 = 4;

/// The full run: 20 steps on up to 1500 corners, to a hundredth of the acceptance. Stopped at a tenth, a fit begun far
/// off kept its corners a tenth of the acceptance off though they lay on the surface exactly: on a strip of a wall
/// over 60 deg of a cylinder of 10, its worst corner 2.3e-5 off.
const FULL_STEPS: u32 = 20;
const FULL_CORNERS: usize = 1500;
/// The share of the acceptance the full run stops at.
const FULL_TIGHTER: f64 = 100.0;

/// The damping a refine starts from: Marquardt's scaling by the diagonal, small enough that a fit already close takes
/// nearly a Gauss-Newton step.
const REFINE_DAMPING: f64 = 1e-3;

/// A point settles in at most 50 steps; three surfaces meeting at a corner settle in under ten.
const SETTLE_STEPS: u32 = 50;

/// The damping a settle starts from.
const SETTLE_DAMPING: f64 = 1e-6;

/// A settled point's residuals: their length under 1e-13 mm is rounding of the surfaces themselves.
const SETTLED: f64 = 1e-13;

/// ON A LEASH OF FOUR TIMES THE WORST RESIDUAL AT THE START. Faces meeting at 30 deg or steeper - the sharp edge -
/// move a corner by at most 1/sin 30 x sqrt 3 = 3.5 times its distance; farther than that only faces meeting at a
/// graze lead it, and there the exact meeting point says nothing the mesh does. Measured before the leash: a corner of
/// a set of printed gears went 90 mm off its mesh corner, of a seam test object 201 mm.
const LEASH: f64 = 4.0;

/// How far a point lies off a surface described by numbers, and how that moves with each number.
pub(crate) trait Miss {
    /// How many numbers describe the surface.
    fn unknowns(&self) -> usize;
    /// How far `v` lies off the surface `q` describes, signed; the derivative by each number of `q` is written into
    /// `slope` (as long as `q`).
    fn at(&self, q: &[f64], v: Point3, slope: &mut [f64]) -> f64;
}

/// The misses of a set of corners as a least squares problem.
struct OnCorners<'a> {
    corners: Vec<Point3>,
    miss: &'a dyn Miss,
}

impl Residuals for OnCorners<'_> {
    fn unknowns(&self) -> usize {
        self.miss.unknowns()
    }

    fn rows(&self) -> usize {
        self.corners.len()
    }

    fn residuals(&self, at: &[f64], out: &mut [f64]) {
        let mut slope = vec![0.0; self.miss.unknowns()];
        for (row, corner) in out.iter_mut().zip(&self.corners) {
            *row = self.miss.at(at, *corner, &mut slope);
        }
    }

    fn jacobian(&self, at: &[f64], out: &mut SparseRows) {
        let mut slope = vec![0.0; self.miss.unknowns()];
        for (row, corner) in self.corners.iter().enumerate() {
            self.miss.at(at, *corner, &mut slope);
            for (column, value) in slope.iter().enumerate() {
                out.push(Entry { row, column, value: *value });
            }
        }
    }

    fn advance(&self, stride: Stride<'_>, out: &mut [f64]) {
        let Stride { from: at, by: step } = stride;
        for ((next, here), by) in out.iter_mut().zip(at).zip(step) {
            *next = here + by;
        }
    }
}

/// When a refine run is dropped early.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum GiveUp {
    /// Never: the run goes to its end or its target.
    Never,
    /// After `steps` steps, when the root mean square miss is still above `above`.
    After { steps: u32, above: f64 },
}

/// One refine run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Run {
    /// The most steps.
    pub(crate) steps: u32,
    /// The most corners used, evenly picked.
    pub(crate) most: usize,
    pub(crate) give_up: GiveUp,
    /// The root mean square miss at which the run stops: close enough.
    pub(crate) enough: f64,
}

/// The root mean square miss of the corners from the surface `q` describes.
pub(crate) fn rms(q: &[f64], corners: &[Point3], miss: &dyn Miss) -> f64 {
    let mut slope = vec![0.0; miss.unknowns()];
    qymcad_math::fit::rms(corners.iter().map(|v| miss.at(q, *v, &mut slope)))
}

/// Refines `q` on the corners by `run`; the root mean square miss it reached on the corners used, infinite when the
/// engine met a value that is not finite (then `q` is left as it was).
pub(crate) fn refine(q: &mut [f64], corners: &[Point3], miss: &dyn Miss, run: &Run) -> f64 {
    let every = corners.len().div_ceil(run.most.max(1)).max(1);
    let problem = OnCorners { corners: corners.iter().step_by(every).copied().collect(), miss };
    let scale = real(problem.corners.len()).sqrt().max(1.0);
    let settings = |steps: u32| LmSettings {
        steps,
        damping: Damping::Curvature { start: REFINE_DAMPING },
        stop: StopWhen { residual: run.enough * scale, step: Relative::of(0.0), gain: 0.0 },
    };
    let first_steps = match run.give_up {
        GiveUp::Never => run.steps,
        GiveUp::After { steps, .. } => steps.min(run.steps),
    };
    let outcome = lm::minimise(&problem, q, &settings(first_steps), &NoDeadline);
    let Some(now) = taken(q, &outcome, scale) else { return f64::INFINITY };
    let rest = run.steps - first_steps;
    let gave_up = matches!(run.give_up, GiveUp::After { above, .. } if now > above);
    if gave_up || rest == 0 || now <= run.enough {
        return now;
    }
    let outcome = lm::minimise(&problem, q, &settings(rest), &NoDeadline);
    taken(q, &outcome, scale).unwrap_or(f64::INFINITY)
}

/// The point an outcome reached written into `q`, and its root mean square miss; `None` (and `q` untouched) when the
/// run met a value that is not finite or a shape it did not expect.
fn taken(q: &mut [f64], outcome: &LmOutcome, scale: f64) -> Option<f64> {
    let broken = matches!(outcome.verdict, LmVerdict::NotFinite | LmVerdict::Mismatched { .. });
    if broken || !outcome.residual.is_finite() || outcome.at.len() != q.len() {
        return None;
    }
    q.copy_from_slice(&outcome.at);
    Some(outcome.residual / scale)
}

/// Refines `q` in a short run, dropping it early if it is not closing in, and if that brings it within `accept` with
/// no corner past it, in full; whether it came within.
pub(crate) fn refined(q: &mut [f64], corners: &[Point3], miss: &dyn Miss, accept: f64) -> bool {
    let first = rms(q, corners, miss);
    let short = Run {
        steps: SHORT_STEPS,
        most: SHORT_CORNERS,
        give_up: GiveUp::After { steps: SHORT_GIVE_UP_AT, above: first / 2.0 },
        enough: accept,
    };
    if refine(q, corners, miss, &short) > accept {
        return false;
    }
    let mut slope = vec![0.0; miss.unknowns()];
    let past = |q: &[f64], slope: &mut [f64]| corners.iter().any(|v| miss.at(q, *v, slope).abs() > WORST_OFF * accept);
    if past(q, &mut slope) {
        // the mean of the corners the run itself is given, so the giving up compares like with like
        let every = corners.len().div_ceil(SHORT_CORNERS).max(1);
        let picked: Vec<Point3> = corners.iter().step_by(every).copied().collect();
        let now = rms(q, &picked, miss);
        let closing = Run {
            steps: CLOSING_STEPS,
            most: SHORT_CORNERS,
            give_up: GiveUp::After { steps: CLOSING_GIVE_UP_AT, above: now / 2.0 },
            enough: accept / CLOSING_TO,
        };
        refine(q, corners, miss, &closing);
        if past(q, &mut slope) {
            return false;
        }
    }
    let full = Run {
        steps: FULL_STEPS,
        most: FULL_CORNERS,
        give_up: GiveUp::Never,
        enough: accept / (SHORT_REFINE_TO * FULL_TIGHTER),
    };
    refine(q, corners, miss, &full);
    true
}

/// Residuals a point should bring to zero: how far it lies off each surface it should lie on.
pub(crate) trait Meeting {
    /// How many numbers the point has.
    fn unknowns(&self) -> usize;
    /// How many residuals there are.
    fn rows(&self) -> usize;
    /// The residuals at `at`, written into `out`.
    fn residuals(&self, at: &[f64], out: &mut [f64]);
}

/// A meeting on a leash round its start: a step that would take the point farther is cut back to the leash.
struct Leashed<'a> {
    meeting: &'a dyn Meeting,
    origin: Vec<f64>,
    leash: f64,
}

impl Residuals for Leashed<'_> {
    fn unknowns(&self) -> usize {
        self.meeting.unknowns()
    }

    fn rows(&self) -> usize {
        self.meeting.rows()
    }

    fn residuals(&self, at: &[f64], out: &mut [f64]) {
        self.meeting.residuals(at, out);
    }

    /// The derivatives by central differences: the surfaces' own derivatives differ by kind, and a settle runs a few
    /// steps on a handful of numbers.
    fn jacobian(&self, at: &[f64], out: &mut SparseRows) {
        let size = lm::norm(at);
        let h = tol::DIFFERENCE_STEP * (1.0 + size);
        let rows = self.meeting.rows();
        let mut up = vec![0.0; rows];
        let mut down = vec![0.0; rows];
        let mut moved = at.to_vec();
        for column in 0..at.len() {
            moved[column] = at[column] + h;
            self.meeting.residuals(&moved, &mut up);
            moved[column] = at[column] - h;
            self.meeting.residuals(&moved, &mut down);
            moved[column] = at[column];
            for (row, (high, low)) in up.iter().zip(&down).enumerate() {
                out.push(Entry { row, column, value: (high - low) / (2.0 * h) });
            }
        }
    }

    fn advance(&self, stride: Stride<'_>, out: &mut [f64]) {
        let Stride { from: at, by: step } = stride;
        for ((next, here), by) in out.iter_mut().zip(at).zip(step) {
            *next = here + by;
        }
        let off = out.iter().zip(&self.origin).map(|(x, o)| (x - o) * (x - o)).sum::<f64>().sqrt();
        if off > self.leash {
            let back = self.leash / off;
            for (x, o) in out.iter_mut().zip(&self.origin) {
                *x = o + (*x - o) * back;
            }
        }
    }
}

/// The numbers nearest `start` that bring every residual of `meeting` to zero as nearly as they allow, kept within
/// [`LEASH`] times the worst residual at `start`; `start` itself when the engine met a value that is not finite.
pub(crate) fn settle(start: &[f64], meeting: &dyn Meeting) -> Vec<f64> {
    let mut first = vec![0.0; meeting.rows()];
    meeting.residuals(start, &mut first);
    let worst = first.iter().fold(0.0_f64, |m, r| m.max(r.abs()));
    let problem = Leashed { meeting, origin: start.to_vec(), leash: LEASH * worst };
    let settings = LmSettings {
        steps: SETTLE_STEPS,
        damping: Damping::Uniform { start: SETTLE_DAMPING },
        stop: StopWhen { residual: SETTLED, step: Relative::of(0.0), gain: 0.0 },
    };
    let outcome = lm::minimise(&problem, start, &settings, &NoDeadline);
    if matches!(outcome.verdict, LmVerdict::NotFinite | LmVerdict::Mismatched { .. }) {
        start.to_vec()
    } else {
        outcome.at
    }
}
