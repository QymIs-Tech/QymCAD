//! The one Levenberg-Marquardt engine of the program, shared by the sketch solver ([`Damping::Pivoted`]), the assembly
//! solver ([`Damping::Curvature`]) and the refinement of mesh fits. The damping chooses how a step is solved: by the
//! sparse Cholesky factor of the normal equations summed by a sort, or - the sketch's - as the released sketch solver
//! solved it, a dense elimination refusing small pivots and the sums in the released order.
//!
//! A problem is a [`Residuals`]: rows of residuals over unknowns and their Jacobian as [`SparseRows`]. [`minimise`]
//! drives the residuals towards zero from a start and says how it stopped ([`LmVerdict`]); judging whether the
//! residual left is small enough is the caller's, because a sketch and an assembly measure it against different
//! tolerances ([`crate::tol::SKETCH_RESIDUAL`], [`crate::tol::ASM_RESIDUAL`]).
//!
//! Time is the caller's: the engine asks a [`Clock`] before every step and never reads a wall clock itself, so the
//! same input gives the same bits on any machine, and a test passes a clock that runs out after a counted number of
//! asks.

use qymcad_phrase::{Phrase, Said, Tone, key};

use crate::Relative;
use crate::linalg::{self, DenseMatrix, Entry, FEW_COLUMNS, LinalgRefusal, Shape, SparseRows};

mod pivoted;

/// A column of the normal matrix whose damped diagonal is at or under this has nothing to say about its unknown: no
/// row holds it, so it is left out of the step. Absolute: the unknowns of the sketch are millimetres, and a column
/// some row holds has a diagonal of the order of 1.
const EMPTY_COLUMN: f64 = 1e-12;

/// [`Damping::Uniform`]: the damping halves after an accepted step and grows four times after a refused one, within
/// these bounds. The lower bound also lifts a damping of zero (the polish of a solved sketch) back into play when a
/// step is refused; the upper keeps a stalled run from turning into pure gradient descent of unusable length.
const UNIFORM_SHRINK: f64 = 0.5;
const UNIFORM_GROW: f64 = 4.0;
const UNIFORM_FLOOR: f64 = 1e-12;
const UNIFORM_CEILING: f64 = 1e6;

/// [`Damping::Curvature`]: the damping falls to 0.3 after an accepted step (never under the floor) and grows eight
/// times after a refused one; past the limit no step lowers the cost and the run ends.
const CURVATURE_SHRINK: f64 = 0.3;
const CURVATURE_GROW: f64 = 8.0;
const CURVATURE_FLOOR: f64 = 1e-12;
const CURVATURE_LIMIT: f64 = 1e12;

/// [`Damping::Curvature`]: the least curvature a direction is damped with, as a share of the largest diagonal entry.
/// Damped by its own zero curvature, a direction no row holds keeps only 1e-12 of the damping, and rounding noise of
/// the right side turns into motion. Measured: a mate leaving five degrees of freedom moves a body 0.8 along a free
/// axis on the first step without the floor, against a needed travel of 5.7.
const CURVATURE_SHARE: f64 = 1e-6;

/// [`Damping::Curvature`]: the least curvature when every diagonal entry is zero.
const CURVATURE_EMPTY: f64 = 1e-12;

/// One step [`Residuals::advance`] takes: the point it starts from and the step, both of length
/// [`Residuals::unknowns`].
#[derive(Clone, Copy, Debug)]
pub struct Stride<'a> {
    /// The point the step starts from.
    pub from: &'a [f64],
    /// The step taken.
    pub by: &'a [f64],
}

/// A least squares problem: `rows` residuals over `unknowns` unknowns.
pub trait Residuals {
    /// The number of unknowns.
    fn unknowns(&self) -> usize;
    /// The number of residual rows.
    fn rows(&self) -> usize;
    /// The residuals at `at` (length [`Residuals::unknowns`]) written into `out` (length [`Residuals::rows`]).
    fn residuals(&self, at: &[f64], out: &mut [f64]);
    /// The Jacobian at `at`: the derivative of residual row `row` by unknown `column`, pushed into `out`, which comes
    /// empty and shaped `rows x unknowns`. Places not pushed are zero; entries at one place sum.
    ///
    /// The derivative is taken along the steps [`Residuals::advance`] takes: a problem on rotations writes it for a
    /// turn applied to the current rotation, not for a change of the stored numbers.
    fn jacobian(&self, at: &[f64], out: &mut SparseRows);
    /// The point `stride.by` away from `stride.from`, written into `out` (all three of length
    /// [`Residuals::unknowns`]). Flat
    /// unknowns write `from + by`. Unknowns that live on rotations or poses apply the step to the current point (a
    /// retraction): adding steps to stored rotation numbers is not the same once a body has turned. Measured: two
    /// revolute mates driven to 45 deg by added steps stay at a residual of 2.4e-7 after all 200 steps, though the
    /// linearised residual left is 1.9e-14.
    fn advance(&self, stride: Stride<'_>, out: &mut [f64]);
}

/// Whether time is left for another step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeLeft {
    /// Another step may run.
    Remains,
    /// The time is out: the best point reached so far is the answer.
    Out,
}

/// The caller's clock. Asked once before every step.
pub trait Clock {
    /// Whether time is left for another step.
    fn left(&self) -> TimeLeft;
}

/// A clock that never runs out: a solve bounded by its step count alone.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoDeadline;

impl Clock for NoDeadline {
    fn left(&self) -> TimeLeft {
        TimeLeft::Remains
    }
}

/// How the damping enters the normal equations and how it follows accepted and refused steps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Damping {
    /// `J^T J + lambda I`, solved over the unknowns some row holds. Halves after an accepted step, grows four times
    /// after a refused one, clamped to `1e-12..1e6`; a system that cannot be factored grows it and tries again.
    ///
    /// The choice of the settle of a mesh fit, and the schedule of [`Damping::Pivoted`]. Scaled by the diagonal, the
    /// damping vanishes along degenerate directions: the solve does not reach the minimum within its steps, the next
    /// solve carries on descending, and a sketch drifts between solves.
    Uniform {
        /// The damping of the first step. Zero is a pure Gauss-Newton polish from a solved start.
        start: f64,
    },
    /// `J^T J + lambda max(diag, floor)`, the floor a share of the largest diagonal entry; the step is then cut to the
    /// directions the rows determine (the row space of `J`). Falls to 0.3 after an accepted step, grows eight times
    /// after a refused one, and the run ends when it passes `1e12`.
    ///
    /// The assembly solver's choice. The cut matters there: diagonal damping leaves a direction no row holds a tiny
    /// weight, and noise of the right side turns into a step along it. Measured without the cut on two tangent spheres
    /// at a residual of 2e-2: a step of 9.6 into nothing, and all 200 steps spent while a solution was reachable.
    Curvature {
        /// The damping of the first step.
        start: f64,
    },
    /// `J^T J + lambda I` with the schedule of [`Damping::Uniform`], each step solved as the released sketch solver
    /// solved it ([`PivotedSteps`]): by Gauss-Jordan elimination with partial pivoting on the dense normal matrix up to
    /// a number of unknowns, refusing a pivot at or under its share - the damping then grows and the step is tried
    /// again - and past it by the sparse factor, the entries of a row at one column added first and its noughts left
    /// out, the damping summed before the products, the order of the sums kept from step to step.
    ///
    /// The sketch solver's choice. A polish of an under-constrained sketch starts undamped on a matrix whose free
    /// motions carry only the pull towards the start (1e-18 on the diagonal); a factor that accepts such a pivot divides
    /// the rounding of the right side by it and moves the points along their free motions by up to 1e-4 mm on every
    /// solve. Refused, the damping settles at 1e-12 and the free motions stay where the settle left them.
    Pivoted(PivotedSteps),
}

/// How [`Damping::Pivoted`] steps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PivotedSteps {
    /// The damping of the first step. Zero is a pure Gauss-Newton polish from a solved start.
    pub start: f64,
    /// Up to this many unknowns a step is solved on the dense normal matrix; past it by the sparse factor.
    pub dense_up_to: usize,
    /// A pivot of the dense elimination at or under this makes the damped system singular.
    pub pivot: f64,
    /// The squared length of the coordinates the problem holds fixed: the length of the point the rule of a short
    /// step reads ([`StopWhen::step`]) takes them in, and is read at the point the step reached.
    pub held_squares: f64,
}

/// When a run counts as settled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StopWhen {
    /// The length of the residual vector at or under which the problem is solved.
    pub residual: f64,
    /// A step shorter than this share of the length of the point (at least 1) ends the run: the damping only grows
    /// from there and every next step is shorter still. Relative, because a fixed length is coarse on a large part and
    /// stops too early on a small one. Zero turns the rule off.
    pub step: Relative,
    /// An accepted step that lowers the sum of squares by less than this ends the run. Zero turns the rule off.
    pub gain: f64,
}

/// The settings of one run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LmSettings {
    /// The most steps to take, refused ones included.
    pub steps: u32,
    /// The damping and its schedule.
    pub damping: Damping,
    /// When the run counts as settled.
    pub stop: StopWhen,
}

/// How a run ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LmVerdict {
    /// The run settled: the residual fell to [`StopWhen::residual`], or the step or the gain fell under its rule, or
    /// no damping finds a step that lowers the cost. On a contradictory problem the residual left is the least
    /// reachable and stays above zero; the caller compares it with its own tolerance.
    Converged,
    /// Every step of [`LmSettings::steps`] was taken and the run had not settled.
    StepsSpent,
    /// The clock ran out first; the point is the best reached.
    OutOfTime,
    /// The start, its residuals or a Jacobian held a value that is not finite.
    NotFinite,
    /// The start or the Jacobian did not have the shape the problem declares.
    Mismatched {
        /// `rows x unknowns` of the problem.
        expected: Shape,
        /// What was given: the start as one row of its length, or the shape of the Jacobian pushed.
        given: Shape,
    },
}

impl Said for LmVerdict {
    fn phrase(&self) -> Phrase {
        match *self {
            LmVerdict::Converged => Phrase::new(key!("math-lm-converged")),
            LmVerdict::StepsSpent => Phrase::new(key!("math-lm-steps-spent")),
            LmVerdict::OutOfTime => Phrase::new(key!("math-lm-out-of-time")),
            LmVerdict::NotFinite => Phrase::new(key!("math-lm-not-finite")),
            LmVerdict::Mismatched { expected, given } => linalg::with_shapes(
                Phrase::new(key!("math-lm-mismatched")),
                &linalg::TwoShapes { first: expected, second: given },
            ),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            LmVerdict::Converged => Tone::Done,
            LmVerdict::StepsSpent | LmVerdict::OutOfTime => Tone::Warning,
            LmVerdict::NotFinite | LmVerdict::Mismatched { .. } => Tone::Error,
        }
    }
}

/// The end of a run.
#[derive(Clone, Debug, PartialEq)]
pub struct LmOutcome {
    /// The best point reached.
    pub at: Vec<f64>,
    /// The length of the residual vector at [`LmOutcome::at`]. Infinite when the start could not be measured
    /// ([`LmVerdict::Mismatched`] for the start).
    pub residual: f64,
    /// How the run ended.
    pub verdict: LmVerdict,
}

/// Minimises the sum of squares of `problem`'s residuals from `start` by Levenberg-Marquardt.
///
/// Each step solves the damped normal equations `(J^T J + D) d = -J^T r` by sparse Cholesky
/// ([`linalg::solve_spd`]); a step that lowers the sum of squares is taken and the damping falls, a step that does
/// not is refused and the damping grows. The run is sequential and reads every input in a fixed order: the same
/// problem, start and settings give the same bits.
#[must_use]
pub fn minimise(problem: &dyn Residuals, start: &[f64], settings: &LmSettings, clock: &dyn Clock) -> LmOutcome {
    let expected = Shape { rows: problem.rows(), columns: problem.unknowns() };
    if start.len() != expected.columns {
        let given = Shape { rows: expected.rows, columns: start.len() };
        return LmOutcome {
            at: start.to_vec(),
            residual: f64::INFINITY,
            verdict: LmVerdict::Mismatched { expected, given },
        };
    }
    crate::work::did(crate::work::WorkKind::RunMade, 1);
    let mut run = Run::new(problem, start, expected);
    if !run.cost.is_finite() || !start.iter().all(|v| v.is_finite()) {
        return run.end(LmVerdict::NotFinite);
    }
    let stop = settings.stop;
    let mut lambda = settings.damping.start();
    for _ in 0..settings.steps {
        match run.advance(settings, clock, lambda) {
            Next::Damped(next) => lambda = next,
            Next::End(verdict) => return run.end(verdict),
        }
    }
    let verdict = if run.cost.sqrt() <= stop.residual { LmVerdict::Converged } else { LmVerdict::StepsSpent };
    run.end(verdict)
}

/// The length of a vector of residuals or steps, its squares summed in order: the one length of a vector of numbers,
/// which the solvers read their residuals by.
#[must_use]
pub fn norm(v: &[f64]) -> f64 {
    sum_of_squares(v).sqrt()
}

/// The length of the point with `held_squares` of the coordinates held fixed, at least 1.
fn point_length(x: &[f64], held_squares: f64) -> f64 {
    (sum_of_squares(x) + held_squares).sqrt().max(1.0)
}

impl Damping {
    fn start(self) -> f64 {
        match self {
            Damping::Uniform { start } | Damping::Curvature { start } => start.max(0.0),
            Damping::Pivoted(steps) => steps.start,
        }
    }

    fn shrink(self, lambda: f64) -> f64 {
        match self {
            Damping::Uniform { .. } | Damping::Pivoted(_) => lambda * UNIFORM_SHRINK,
            Damping::Curvature { .. } => (lambda * CURVATURE_SHRINK).max(CURVATURE_FLOOR),
        }
    }

    /// The damping after a refused step; `None` when no damping is left to try.
    fn grow(self, lambda: f64) -> Option<f64> {
        match self {
            Damping::Uniform { .. } | Damping::Pivoted(_) => {
                Some((lambda * UNIFORM_GROW).clamp(UNIFORM_FLOOR, UNIFORM_CEILING))
            }
            Damping::Curvature { .. } => {
                let grown = lambda * CURVATURE_GROW;
                (grown <= CURVATURE_LIMIT).then_some(grown)
            }
        }
    }

    /// The damped diagonal of the normal matrix.
    fn damped(self, diagonal: &[f64], lambda: f64) -> Vec<f64> {
        match self {
            Damping::Uniform { .. } | Damping::Pivoted(_) => diagonal.iter().map(|d| d + lambda).collect(),
            Damping::Curvature { .. } => {
                let largest = diagonal.iter().copied().fold(0.0_f64, f64::max);
                let floor = if largest > 0.0 { largest * CURVATURE_SHARE } else { CURVATURE_EMPTY };
                diagonal.iter().map(|d| d + lambda * d.max(floor)).collect()
            }
        }
    }
}

/// Why no step came out of the normal equations.
enum StepRefusal {
    /// The damped system cannot be factored: grow the damping and try again.
    Unsolvable,
    /// The run ends with this verdict.
    Verdict(LmVerdict),
}

/// What became of a step tried.
enum Tried {
    /// The step lowered the sum of squares by `gain` and was taken.
    Accepted { gain: f64 },
    /// The step did not lower the sum of squares.
    Refused,
}

/// The normal equations at a point: the lower triangle of `J^T J` summed by place, its diagonal and `J^T r`.
struct Normal {
    lower: Vec<Entry>,
    diagonal: Vec<f64>,
    gradient: Vec<f64>,
}

/// The state of one run.
struct Run<'p> {
    problem: &'p dyn Residuals,
    expected: Shape,
    x: Vec<f64>,
    r: Vec<f64>,
    cost: f64,
    /// The order the products of a pivoted step are summed in, kept from step to step.
    plan: pivoted::SumPlan,
}

/// Whether a run goes on after a step, and at which damping.
enum Next {
    /// On, at this damping.
    Damped(f64),
    /// The run ends so.
    End(LmVerdict),
}

impl<'p> Run<'p> {
    /// One step of the run at the damping `lambda`: the run ends converged, out of time or refused, or goes on at the
    /// damping the step leaves - lower after a step taken, higher after one refused or a system it could not solve.
    fn advance(&mut self, settings: &LmSettings, clock: &dyn Clock, lambda: f64) -> Next {
        let damping = settings.damping;
        let stop = settings.stop;
        let grown = |lambda: f64| damping.grow(lambda).map_or(Next::End(LmVerdict::Converged), Next::Damped);
        if self.cost.sqrt() <= stop.residual {
            return Next::End(LmVerdict::Converged);
        }
        if clock.left() == TimeLeft::Out {
            return Next::End(LmVerdict::OutOfTime);
        }
        let delta = match self.step(damping, lambda) {
            Ok(delta) => delta,
            Err(StepRefusal::Verdict(verdict)) => return Next::End(verdict),
            Err(StepRefusal::Unsolvable) => return grown(lambda),
        };
        let step_length = norm(&delta);
        let before = step_length < stop.step.share * norm(&self.x).max(1.0);
        let tried = self.try_step(&delta);
        // the pivoted run reads the length of the point where the step left it, the coordinates held fixed taken in
        let short = match damping {
            Damping::Pivoted(steps) => step_length < stop.step.share * point_length(&self.x, steps.held_squares),
            Damping::Uniform { .. } | Damping::Curvature { .. } => before,
        };
        match tried {
            Tried::Accepted { gain } if short || gain < stop.gain => Next::End(LmVerdict::Converged),
            Tried::Accepted { .. } => Next::Damped(damping.shrink(lambda)),
            Tried::Refused if short => Next::End(LmVerdict::Converged),
            Tried::Refused => grown(lambda),
        }
    }

    fn new(problem: &'p dyn Residuals, start: &[f64], expected: Shape) -> Run<'p> {
        let x = start.to_vec();
        let mut r = vec![0.0; expected.rows];
        problem.residuals(&x, &mut r);
        let cost = sum_of_squares(&r);
        Run { problem, expected, x, r, cost, plan: pivoted::SumPlan::default() }
    }

    fn end(self, verdict: LmVerdict) -> LmOutcome {
        LmOutcome { residual: self.cost.sqrt(), at: self.x, verdict }
    }

    /// The step at the current point under damping `lambda`.
    fn step(&mut self, damping: Damping, lambda: f64) -> Result<Vec<f64>, StepRefusal> {
        let mut jacobian = SparseRows::new(self.expected);
        self.problem.jacobian(&self.x, &mut jacobian);
        crate::work::did(crate::work::WorkKind::StepTried, 1);
        crate::work::did(crate::work::WorkKind::EntryLaid, jacobian.entries().len());
        if jacobian.shape() != self.expected {
            let given = jacobian.shape();
            return Err(StepRefusal::Verdict(LmVerdict::Mismatched { expected: self.expected, given }));
        }
        if !jacobian.is_finite() {
            return Err(StepRefusal::Verdict(LmVerdict::NotFinite));
        }
        if let Damping::Pivoted(steps) = damping {
            // a step the elimination or the factor refuses grows the damping, whatever refused it
            let asked = pivoted::Asked { lambda, steps: &steps, plan: &mut self.plan };
            return pivoted::step(&jacobian, &self.r, asked).ok_or(StepRefusal::Unsolvable);
        }
        let normal = normal_equations(&jacobian, &self.r);
        let damped = damping.damped(&normal.diagonal, lambda);
        let step = damped_step(&normal, &damped).map_err(refusal_of)?;
        match damping {
            Damping::Uniform { .. } | Damping::Pivoted(_) => Ok(step),
            // a step over rows that hold every unknown lies in their space whole: no decomposition to find its part
            Damping::Curvature { .. }
                if self.expected.columns <= FEW_COLUMNS
                    && linalg::holds_every_unknown(self.expected.columns, &normal.lower) =>
            {
                Ok(step)
            }
            Damping::Curvature { .. } => linalg::row_space_part(&jacobian, &step).map_err(refusal_of),
        }
    }

    /// Tries the point `delta` away (through [`Residuals::advance`]); takes it when it lowers the sum of squares. A trial whose residuals are not finite has a
    /// cost of NaN and is refused like any step that does not help.
    fn try_step(&mut self, delta: &[f64]) -> Tried {
        let mut trial = vec![0.0; self.x.len()];
        self.problem.advance(Stride { from: &self.x, by: delta }, &mut trial);
        let mut residuals = vec![0.0; self.expected.rows];
        self.problem.residuals(&trial, &mut residuals);
        let cost = sum_of_squares(&residuals);
        if cost < self.cost {
            let gain = self.cost - cost;
            self.x = trial;
            self.r = residuals;
            self.cost = cost;
            Tried::Accepted { gain }
        } else {
            Tried::Refused
        }
    }
}

fn refusal_of(refusal: LinalgRefusal) -> StepRefusal {
    match refusal {
        LinalgRefusal::NotPositiveDefinite | LinalgRefusal::Singular => StepRefusal::Unsolvable,
        LinalgRefusal::NotFinite => StepRefusal::Verdict(LmVerdict::NotFinite),
        LinalgRefusal::Mismatched { first, second } => {
            StepRefusal::Verdict(LmVerdict::Mismatched { expected: first, given: second })
        }
    }
}

fn sum_of_squares(r: &[f64]) -> f64 {
    r.iter().map(|v| v * v).sum()
}

/// `J^T J` (its lower triangle, summed by place) and `J^T r`. Every product is summed in row order, so the sums are the
/// same bits on every run.
fn normal_equations(jacobian: &SparseRows, residuals: &[f64]) -> Normal {
    let columns = jacobian.shape().columns;
    let mut by_row = jacobian.entries().to_vec();
    by_row.sort_by(|a, b| a.row.cmp(&b.row).then(a.column.cmp(&b.column)));
    let mut gradient = vec![0.0; columns];
    for entry in &by_row {
        gradient[entry.column] += entry.value * residuals[entry.row];
    }
    let lower =
        if columns <= FEW_COLUMNS { summed_in_a_table(&by_row, columns) } else { summed_by_a_sort(&by_row, columns) };
    let mut diagonal = vec![0.0; columns];
    for entry in lower.iter().filter(|entry| entry.row == entry.column) {
        diagonal[entry.row] = entry.value;
    }
    Normal { lower, diagonal, gradient }
}

/// Hands `take` every product of two entries of one row, the lower triangle of `J^T J`, row after row.
fn products(by_row: &[Entry], mut take: impl FnMut(Entry)) {
    for of_row in by_row.chunk_by(|a, b| a.row == b.row) {
        for left in of_row {
            for right in of_row.iter().filter(|right| right.column <= left.column) {
                take(Entry { row: left.column, column: right.column, value: left.value * right.value });
            }
        }
    }
}

/// The products summed by place through a sort, for a system of many unknowns, most places of it empty.
fn summed_by_a_sort(by_row: &[Entry], columns: usize) -> Vec<Entry> {
    let mut sum = SparseRows::new(Shape { rows: columns, columns });
    products(by_row, |product| sum.push(product));
    sum.summed_by_column()
}

/// The products summed by place in a table of every place, for a system of few unknowns: the same sums in the same
/// order as [`summed_by_a_sort`] gives.
fn summed_in_a_table(by_row: &[Entry], columns: usize) -> Vec<Entry> {
    let mut table: Vec<Option<f64>> = vec![None; columns * columns];
    products(by_row, |product| {
        let place = &mut table[product.column * columns + product.row];
        *place = Some(place.map_or(product.value, |sum| sum + product.value));
    });
    let filled = table.iter().enumerate();
    filled.filter_map(|(at, sum)| sum.map(|value| Entry { row: at % columns, column: at / columns, value })).collect()
}

/// The solution of the damped normal equations over the unknowns some row holds (damped diagonal above
/// [`EMPTY_COLUMN`]); the others do not move.
fn damped_step(normal: &Normal, damped: &[f64]) -> Result<Vec<f64>, LinalgRefusal> {
    let count = damped.len();
    let free: Vec<usize> = (0..count).filter(|unknown| damped[*unknown] > EMPTY_COLUMN).collect();
    let mut place: Vec<Option<usize>> = vec![None; count];
    for (index, unknown) in free.iter().enumerate() {
        place[*unknown] = Some(index);
    }
    let mut system = SparseRows::new(Shape { rows: free.len(), columns: free.len() });
    for entry in normal.lower.iter().filter(|entry| entry.row != entry.column) {
        if let Some(row) = place[entry.row]
            && let Some(column) = place[entry.column]
        {
            system.push(Entry { row, column, value: entry.value });
        }
    }
    for (index, unknown) in free.iter().enumerate() {
        system.push(Entry { row: index, column: index, value: damped[*unknown] });
    }
    let sides: Vec<f64> = free.iter().map(|unknown| -normal.gradient[*unknown]).collect();
    let solved = linalg::solve_spd(&system, &DenseMatrix::column(&sides))?;
    let mut full = vec![0.0; count];
    for (unknown, value) in free.iter().zip(solved.column_values(0).unwrap_or_default()) {
        full[*unknown] = value;
    }
    Ok(full)
}
