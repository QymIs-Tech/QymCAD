//! The judge of a constraint against the sketch it is put in: solved with it, the rank of the rows at the solution
//! says whether it holds something of its own, repeats the others or argues with them.

use super::super::translate::{Owner, owner_of};
use super::{
    BTreeMap, BTreeSet, ConstraintKey, ConstraintKind, ConstraintRec, Diagnosis, Evaluation, Id, KeyedConstraint,
    RowKey, SketchPointRec, SketchProblem, SketchRec, SketchRefusal, SketchSolution, TrialProbe, residuals, tol,
};
use qymcad_doc::Refusal;
use qymcad_math::work::{WorkKind, did};
use qymcad_solver::sketch::{Role, SolverConstraint, parts_with};

/// What the check of a new constraint found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::sketch) enum Independence {
    /// It holds something the others do not.
    Holds,
    /// The others hold it already.
    Redundant,
    /// It argues with the others: they cannot all hold.
    Conflicts,
    /// No solve answered (the probe's threads are busy), so it was not judged. A check
    /// lets it through: the settle solves the sketch after the write and refuses a sketch that does not hold. A tie a
    /// drawn shape would lay is left out.
    Unjudged,
}

/// Whether the row `key` of `problem` adds a hold: solved with it, the rank of the rows at the solution says whether
/// it repeats what the others hold or argues with them. Judged on the whole sketch: it is asked once a check of a row
/// the sketch holds already, and answered by the memory of the sketch.
pub(in crate::sketch) fn independence(
    problem: &SketchProblem,
    key: ConstraintKey,
    probe: &dyn TrialProbe,
) -> Independence {
    let Some(reading) = super::reading_by(problem, super::ProblemOf::Sketch, super::Solver::Probe(probe)) else {
        return Independence::Unjudged;
    };
    standing_of(&Judged::of(&Judging { problem, solution: &reading.solution, diagnosis: &reading.diagnosis }), key)
}

/// A solve of a sketch problem and what the rank of its rows says at the solution: what [`standing_of`] reads.
#[derive(Clone, Copy)]
pub(in crate::sketch) struct Judging<'j> {
    /// The problem solved.
    pub(in crate::sketch) problem: &'j SketchProblem,
    /// Its solution.
    pub(in crate::sketch) solution: &'j SketchSolution,
    /// The rank of its rows at the solution.
    pub(in crate::sketch) diagnosis: &'j Diagnosis,
}

/// WHAT [`standing_of`] READS OF A [`Judging`], worked out once for every row judged: the rows of the sets that argue,
/// the rows left off at the solution, the rows the solve refused, and the rank's redundant rows. Worked out row by row,
/// the standings of a sketch walk the whole problem once for each of its constraints - 2 800 passes over the rows of
/// a grid of 400 squares after every edit.
pub(in crate::sketch) struct Judged<'j> {
    /// The rank of the rows at the solution.
    diagnosis: &'j Diagnosis,
    /// The rows whose residual at the solution is past the tolerance of a sketch.
    missed: BTreeSet<ConstraintKey>,
    /// The rows the solve refused to take ([`refused`]).
    refused: BTreeSet<ConstraintKey>,
    /// The rows of every set of rows that contradict each other.
    arguing: BTreeSet<ConstraintKey>,
}

impl<'j> Judged<'j> {
    /// What `judging` says of every row, worked out once.
    pub(in crate::sketch) fn of(judging: &Judging<'j>) -> Judged<'j> {
        let Judging { problem, solution, diagnosis } = *judging;
        let missed = residuals(problem, solution)
            .iter()
            .filter(|row| row.residual > tol::SKETCH_RESIDUAL.mm)
            .map(|row| row.key)
            .collect();
        let arguing = diagnosis.conflicts.iter().flat_map(|set| set.constraints.iter().copied()).collect();
        Judged { diagnosis, missed, refused: refused(solution), arguing }
    }
}

/// THE STANDING of the row `key` by the rank of the rows at the solution: in a set of rows that contradict each other,
/// left off at the solution, or refused by the solve (a centre with no radius, a point the sketch does not have, a
/// spline it cannot read), it argues; among the rows the others hold already, it repeats; else it holds. The one rule
/// the check of a new constraint and the standings of a sketch's constraints both judge by. A refused constraint holds
/// nothing, and green it would look as if it held its points: the released checks put one with nothing to measure
/// against among the conflicts ("a silent rejection is no better than a silent no-op").
pub(in crate::sketch) fn standing_of(judged: &Judged<'_>, key: ConstraintKey) -> Independence {
    if judged.arguing.contains(&key) || judged.missed.contains(&key) || judged.refused.contains(&key) {
        Independence::Conflicts
    } else if judged.diagnosis.redundant.contains(&key) {
        Independence::Redundant
    } else {
        Independence::Holds
    }
}

/// Which pin [`pin_holding`] judges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::sketch) enum Pin {
    /// A pin asked for, not yet in the sketch: judged against every pin the sketch holds.
    Asked,
    /// A pin the sketch holds: judged against the pins laid before it, so of two pins of one point the first holds.
    Laid(Id<ConstraintRec>),
}

/// Whether a pin of `point` holds anything. A pin has no row of the solve (the point is made one the solve does not
/// move), so the rank of the rows cannot judge it: a point pinned by another pin, or a point of the frame of the
/// sketch, is held already ([`Independence::Redundant`]); any other pin holds. Every pin of a point pinned twice
/// repeats, as the released checks listed them ([`repeated_pins`]). The rule the check of a new pin and the standings
/// of a sketch's pins both judge by.
pub(in crate::sketch) fn pin_holding(sketch: &SketchRec, point: Id<SketchPointRec>, pin: Pin) -> Independence {
    let another = |id: Id<ConstraintRec>| match pin {
        Pin::Asked => true,
        Pin::Laid(laid) => id != laid,
    };
    let pinned = sketch
        .constraints
        .iter()
        .any(|c| another(c.id) && matches!(c.kind, ConstraintKind::Fixed { point: p } if p == point));
    // a pin on a point a projection, an offset or the frame holds already holds nothing: what lays it holds it
    let laid = super::super::translate::held_by_layer(sketch, point);
    if pinned || laid { Independence::Redundant } else { Independence::Holds }
}

/// The pins of the points of a sketch pinned more than once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RepeatedPins {
    /// Every pin of a point pinned more than once, in the order of the constraints.
    pub pins: Vec<Id<ConstraintRec>>,
    /// How many pins such points have past their first.
    pub extra: u32,
}

impl RepeatedPins {
    /// The rows of excess the pins past the first make: two each, one by each coordinate of the point.
    #[must_use]
    pub fn excess(&self) -> u32 {
        self.extra.saturating_mul(2)
    }
}

/// THE PINS OF THE POINTS OF `sketch` PINNED MORE THAN ONCE, as the released checks counted them. A pin is no row of
/// the solve, so the rank does not see it; the released count gave each pin two rows, so a second pin of a point was
/// two rows of excess and every pin of it redundant. A point a projection that follows its body or an offset lays is
/// pinned by what lays it, as one pin of its own. Measured on the released case of a PC (QymBoxPc-Case): sketches 0,
/// 2 and 12 show an excess of 8, 6 and 4.
#[must_use]
pub fn repeated_pins(sketch: &SketchRec) -> RepeatedPins {
    /// The pins of one point: the pins of the sketch and whether a layer lays it.
    #[derive(Default)]
    struct OfPoint {
        pins: Vec<Id<ConstraintRec>>,
        laid: u32,
    }
    let mut by_point: BTreeMap<Id<SketchPointRec>, OfPoint> = BTreeMap::new();
    for constraint in sketch.constraints.iter() {
        if let ConstraintKind::Fixed { point } = constraint.kind {
            by_point.entry(point).or_default().pins.push(constraint.id);
        }
    }
    for point in super::super::translate::laid_by_layer(sketch) {
        by_point.entry(point).or_default().laid = 1;
    }
    let mut out = RepeatedPins::default();
    for of_point in by_point.values() {
        let count = qymcad_value::count32(of_point.pins.len()).saturating_add(of_point.laid);
        if count > 1 {
            out.extra = out.extra.saturating_add(count - 1);
            out.pins.extend(of_point.pins.iter().copied());
        }
    }
    out.pins.sort_unstable();
    out
}

/// Whether a constraint not yet in the sketch adds a hold to it, judged on the parts of the sketch it touches
/// ([`Ground`]).
pub(in crate::sketch) fn candidate_holds(
    sketch: &SketchRec,
    evaluation: &Evaluation,
    row: SolverConstraint,
    solver: super::Solver<'_>,
) -> Independence {
    let problem = super::problem_by(sketch, evaluation, solver);
    Ground::of(problem, std::slice::from_ref(&row)).judge(row, solver)
}

/// WHAT ROWS NOT YET IN A SKETCH ARE JUDGED AGAINST: the parts of the sketch any of them touches, taken out once
/// ([`parts_with`]). A row holds, repeats or argues with rows of its own part only, and a sketch solved and ranked
/// whole for each tie a drawing suggests took 30 ms of every move of the pointer over a drawing of 3 236 curves. Rows
/// that argue are cut by the largest residual of the parts, where the whole sketch cuts them by the largest of all: a
/// part unsolved elsewhere does not blur the verdict here.
struct Ground {
    /// The parts, without the rows judged.
    before: SketchProblem,
}

impl Ground {
    /// The parts of `problem` the rows `rows` touch.
    fn of(mut problem: SketchProblem, rows: &[SolverConstraint]) -> Ground {
        let candidates: Vec<KeyedConstraint> =
            (0_u64..).zip(rows).map(|(raw, row)| driving(RowKey::Candidate.key(raw), row.clone())).collect();
        let keys: BTreeSet<ConstraintKey> = candidates.iter().map(|row| row.key).collect();
        problem.constraints.extend(candidates);
        let mut before = parts_with(&problem, &keys);
        before.constraints.retain(|row| !keys.contains(&row.key));
        Ground { before }
    }

    /// Whether `row` adds a hold: the parts solved with it put in, keyed [`RowKey::Candidate`].
    fn judge(&self, row: SolverConstraint, solver: super::Solver<'_>) -> Independence {
        did(WorkKind::RecordWalked, self.before.points.len() + self.before.constraints.len());
        let mut problem = self.before.clone();
        let key = RowKey::Candidate.key(0);
        problem.constraints.push(driving(key, row));
        let Some(reading) = super::reading_by(&problem, super::ProblemOf::Parts, solver) else {
            return Independence::Unjudged;
        };
        let judging = Judging { problem: &problem, solution: &reading.solution, diagnosis: &reading.diagnosis };
        let found = standing_of(&Judged::of(&judging), key);
        let dropped = Dropped { before: &self.before, with: &problem, solved: &reading.solution };
        if found == Independence::Holds && drops_another(&dropped, solver) { Independence::Conflicts } else { found }
    }

    /// `row` taken into the sketch as its constraint `id`: the rows judged after it are judged with it, laid after
    /// the constraints of the person and before the rows of the curves, as the whole problem lays it.
    fn take(&mut self, id: Id<ConstraintRec>, row: SolverConstraint) {
        let rows = &mut self.before.constraints;
        let of_curves = rows.iter().position(|k| matches!(owner_of(k.key), Owner::Row { .. })).unwrap_or(rows.len());
        rows.insert(of_curves, driving(ConstraintKey { raw: id.raw() }, row));
    }
}

/// A row not yet in a sketch and what it is the row of.
pub(in crate::sketch) struct Rowed<T> {
    /// What it is the row of.
    pub(in crate::sketch) of: T,
    /// The row.
    pub(in crate::sketch) row: SolverConstraint,
}

/// ROWS JUDGED ONE AFTER ANOTHER against `problem` and the rows taken before them, on the geometry as it stands: `land`
/// is told what each came to and answers the constraint it stands as from now on, `None` for a row left out.
///
/// # Errors
///
/// The refusal of `land`: the rows after it are not judged.
pub(in crate::sketch) fn judge_in_order<T>(
    problem: SketchProblem,
    rowed: Vec<Rowed<T>>,
    solver: super::Solver<'_>,
    land: &mut dyn FnMut(T, Independence) -> Result<Option<Id<ConstraintRec>>, Refusal>,
) -> Result<(), Refusal> {
    let rows: Vec<SolverConstraint> = rowed.iter().map(|rowed| rowed.row.clone()).collect();
    let mut ground = Ground::of(problem, &rows);
    for Rowed { of, row } in rowed {
        if let Some(taken) = land(of, ground.judge(row.clone(), solver))? {
            ground.take(taken, row);
        }
    }
    Ok(())
}

/// `row` as a driving row under `key`.
fn driving(key: ConstraintKey, row: SolverConstraint) -> KeyedConstraint {
    KeyedConstraint { key, constraint: row, role: Role::Driving }
}

/// A sketch solved with a constraint put in, and the sketch without it.
struct Dropped<'d> {
    /// The sketch's own rows.
    before: &'d SketchProblem,
    /// Its rows with the new one.
    with: &'d SketchProblem,
    /// The solve of `with`.
    solved: &'d SketchSolution,
}

/// Whether the new constraint leaves off a row the sketch held without it: the solve takes the new row and lets an
/// old one go. Reported behaviour: a Parallel on two lines held at 45 deg by an angle passed the check and the run
/// refused it, the angle not reached - the check read only the row of the Parallel.
fn drops_another(dropped: &Dropped<'_>, solver: super::Solver<'_>) -> bool {
    let candidate = RowKey::Candidate.key(0);
    let mut left_off = driving_missed(dropped.with, dropped.solved);
    left_off.remove(&candidate);
    if left_off.is_empty() {
        return false;
    }
    let Some(alone) = super::solution_by(dropped.before, super::ProblemOf::Parts, solver) else { return false };
    let missed_alone = driving_missed(dropped.before, &alone);
    left_off.iter().any(|key| !missed_alone.contains(key))
}

/// The driving rows of `problem` the solution leaves off: a reference dimension follows what it measures and is never
/// left off.
fn driving_missed(problem: &SketchProblem, solution: &SketchSolution) -> BTreeSet<ConstraintKey> {
    let reference = reference_rows(problem);
    residuals(problem, solution)
        .iter()
        .filter(|r| !reference.contains(&r.key) && r.residual > tol::SKETCH_RESIDUAL.mm)
        .map(|r| r.key)
        .collect()
}

/// The rows of the reference dimensions of `problem`: they measure and hold nothing.
pub(in crate::sketch) fn reference_rows(problem: &SketchProblem) -> BTreeSet<ConstraintKey> {
    problem.constraints.iter().filter(|k| k.role == Role::Reference).map(|k| k.key).collect()
}

/// THE MISFIT a constraint not yet in the sketch leaves: the sketch's problem solved with the row put in, the root of
/// the sum of the squares of the residuals of its rows at the solution - the number the released dimension tool said
/// when it rolled a value back (`solve_or_roll_back`, `sk-dim-incompatible`). `None` when no solve answered.
pub(in crate::sketch) fn candidate_misfit(
    sketch: &SketchRec,
    evaluation: &Evaluation,
    row: SolverConstraint,
    probe: &dyn TrialProbe,
) -> Option<f64> {
    let mut problem = probe.sketch_problem(sketch, evaluation);
    problem.constraints.push(driving(RowKey::Candidate.key(0), row));
    let solution = super::solution_by(&problem, super::ProblemOf::Sketch, super::Solver::Probe(probe))?;
    let squares: f64 = residuals(&problem, &solution).iter().map(|r| r.residual * r.residual).sum();
    Some(squares.sqrt())
}

/// The constraints the solve of `solution` refused to take: those naming a point the problem does not have, a centre
/// with no radius, a spline it cannot read.
pub(in crate::sketch) fn refused(solution: &SketchSolution) -> BTreeSet<ConstraintKey> {
    solution
        .refusals()
        .iter()
        .filter_map(|refusal| match *refusal {
            SketchRefusal::UnknownPoint { constraint, .. }
            | SketchRefusal::NoRadius { constraint, .. }
            | SketchRefusal::UnreadableSpline { constraint } => Some(constraint),
            SketchRefusal::DuplicatePoint { .. }
            | SketchRefusal::DuplicateRadius { .. }
            | SketchRefusal::RadiusWithoutPoint { .. }
            | SketchRefusal::PointNotFinite { .. } => None,
        })
        .collect()
}
