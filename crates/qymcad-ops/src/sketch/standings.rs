//! The standing of every constraint of a sketch, as the badges show it: holding, arguing with the others, or held by
//! them already. The one job owned here is reading those standings off one solve of the sketch and the rank of its
//! rows at the solution, by the rule the check of a new constraint judges by ([`super::solve::standing_of`]), so a
//! badge stands red or yellow exactly where a new constraint of that kind would be refused.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_doc::{ConstraintKind, ConstraintRec, Evaluation, Id, SketchPointRec, SketchRec};
use qymcad_solver::sketch::{ConstraintKey, freedom_taken};

use super::solve::{Independence, Judged, Judging, Pin, pin_holding, standing_of};
use super::translate::{pk, sketch_problem};
use crate::TrialProbe;

/// Where one constraint of a sketch stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ConstraintStanding {
    /// It holds something the others do not.
    Holds,
    /// It argues with the others: they cannot all hold.
    Conflict,
    /// The others hold it already.
    Redundant,
}

/// The standings of the constraints of a sketch, by constraint. A pin is judged by the rule of pins the check of a new
/// pin judges by (a point pinned already, or a point of the frame, is held already): it has no row of the solve. Any
/// other constraint the solve has no row of (the distance of a held offset, which lays copies after the solve; the
/// equal sides and the corners on the circle of a regular polygon, which its turned corners hold) has none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConstraintStandings {
    by_constraint: BTreeMap<Id<ConstraintRec>, ConstraintStanding>,
}

impl ConstraintStandings {
    /// The standing of `constraint`; none for one the solve has no row of.
    #[must_use]
    pub fn of(&self, constraint: Id<ConstraintRec>) -> Option<ConstraintStanding> {
        self.by_constraint.get(&constraint).copied()
    }

    /// Every constraint with a row, by id, with its standing.
    pub fn iter(&self) -> impl Iterator<Item = StandingOf> + '_ {
        self.by_constraint.iter().map(|entry| StandingOf { constraint: *entry.0, standing: *entry.1 })
    }
}

/// One constraint and where it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StandingOf {
    /// The constraint.
    pub constraint: Id<ConstraintRec>,
    /// Where it stands.
    pub standing: ConstraintStanding,
}

/// What the standings of a sketch came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SketchStandings {
    /// The sketch was solved and every constraint with a row judged.
    Judged(ConstraintStandings),
    /// No solve answered (the probe's threads are busy): ask again.
    Unjudged,
}

/// THE STANDINGS of the constraints of `sketch`, its values read from `evaluation`: the sketch solved by `probe`'s
/// solve ([`TrialProbe::solve_sketch`], the solve an edit lands) and each constraint judged by the rank of the rows at
/// the solution, by the rule the check of a new constraint refuses by: in a set of rows that contradict each other, or
/// left off at the solution, it argues ([`ConstraintStanding::Conflict`]); among the driving rows the others hold
/// already, it repeats ([`ConstraintStanding::Redundant`]); else it holds. A pin repeats where a pin laid before it, or
/// the frame of the sketch, holds its point. A sketch with no row (no constraint, or pins alone) is judged without a
/// solve.
#[must_use]
pub fn sketch_standings(sketch: &SketchRec, evaluation: &Evaluation, probe: &dyn TrialProbe) -> SketchStandings {
    let problem = probe.sketch_problem(sketch, evaluation);
    // pins have no rows: a sketch of pins alone is judged without a solve
    let reading = if problem.constraints.is_empty() {
        None
    } else {
        match super::solve::reading_by(&problem, crate::ProblemOf::Sketch, super::solve::Solver::Probe(probe)) {
            Some(reading) => Some(reading),
            None => return SketchStandings::Unjudged,
        }
    };
    // what the solve says of every row worked out once, not once a constraint
    let judged = reading
        .as_ref()
        .map(|read| Judged::of(&Judging { problem: &problem, solution: &read.solution, diagnosis: &read.diagnosis }));
    let rowed: BTreeSet<ConstraintKey> = problem.constraints.iter().map(|row| row.key).collect();
    let by_constraint = sketch
        .constraints
        .iter()
        .filter_map(|constraint| {
            let key = ConstraintKey { raw: constraint.id.raw() };
            let judged = if let ConstraintKind::Fixed { point } = constraint.kind {
                pin_holding(sketch, point, Pin::Laid(constraint.id))
            } else {
                judged.as_ref().filter(|_| rowed.contains(&key)).map(|judged| standing_of(judged, key))?
            };
            Some((constraint.id, standing(judged)))
        })
        .collect();
    SketchStandings::Judged(ConstraintStandings { by_constraint })
}

/// A judgement of the rank rule as a standing; the rule judges a sketch that was solved, so it never answers unjudged.
fn standing(judged: Independence) -> ConstraintStanding {
    match judged {
        Independence::Conflicts => ConstraintStanding::Conflict,
        Independence::Redundant => ConstraintStanding::Redundant,
        Independence::Holds | Independence::Unjudged => ConstraintStanding::Holds,
    }
}

/// The freedom a sketch leaves at its solution: how many degrees of freedom the constraints leave, which points a
/// motion they allow still moves (the points the sheet draws as movable), and how many sets of constraints argue.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SketchFreedom {
    /// Degrees of freedom left: unknowns less the rank of the constraint rows.
    pub free: u32,
    /// Constraint rows the others hold already, two of them for each pin of a point past its first
    /// ([`super::repeated_pins`]).
    pub redundant: u32,
    /// The sets of constraints that cannot hold together, and each constraint the solve refused to take.
    pub conflicts: u32,
    /// The points some motion the constraints allow still moves.
    pub free_points: BTreeSet<Id<SketchPointRec>>,
    /// The circles whose radius some motion the constraints allow still changes, by their centres: a circle whose
    /// centre is held but whose radius is free is not defined.
    pub free_radii: BTreeSet<Id<SketchPointRec>>,
    /// The parts of the sketch (sets of points no constraint ties to another set) the solve left unsolved: their
    /// constraints do not all hold, or they have no answer.
    pub unsolved: u32,
}

/// What the freedom of a sketch came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FreedomAnswer {
    /// The sketch was solved and its freedom counted.
    Counted(SketchFreedom),
    /// No solve answered (the probe's threads are busy): ask again.
    Uncounted,
}

/// THE FREEDOM of `sketch`, its values read from `evaluation`: solved by `probe`'s solve (the solve an edit lands)
/// and diagnosed at the solution by the rank of its rows, the one count the line of the degrees of freedom, the
/// movable points of the sheet and the standings of its constraints read.
#[must_use]
pub fn sketch_freedom(sketch: &SketchRec, evaluation: &Evaluation, probe: &dyn TrialProbe) -> FreedomAnswer {
    let problem = probe.sketch_problem(sketch, evaluation);
    let Some(reading) =
        super::solve::reading_by(&problem, crate::ProblemOf::Sketch, super::solve::Solver::Probe(probe))
    else {
        return FreedomAnswer::Uncounted;
    };
    let diagnosis = &reading.diagnosis;
    let free_points =
        sketch.points.iter().map(|point| point.id).filter(|id| diagnosis.free_points.contains(&pk(*id))).collect();
    let free_radii =
        sketch.points.iter().map(|point| point.id).filter(|id| diagnosis.free_radii.contains(&pk(*id))).collect();
    // a constraint the solve refused is a conflict of its own, as its standing says, unless a set holds it already
    let refused = super::solve::refused(&reading.solution)
        .into_iter()
        .filter(|key| !diagnosis.conflicts.iter().any(|set| set.constraints.contains(key)))
        .count();
    FreedomAnswer::Counted(SketchFreedom {
        free: diagnosis.freedom.free,
        redundant: diagnosis.freedom.redundant.saturating_add(super::solve::repeated_pins(sketch).excess()),
        conflicts: qymcad_value::count32(diagnosis.conflicts.len() + refused),
        free_points,
        free_radii,
        unsolved: reading.solution.unsolved_parts(),
    })
}

/// Whether a dimension can be made a reference and leave the sketch as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AsReference {
    /// The others hold what it holds: the rank of the rows of its part does not grow with it.
    Fits,
    /// It holds something no other constraint holds: as a reference it would let the geometry go.
    TakesFreedom,
}

/// WHETHER THE DIMENSION `constraint` OF `sketch` CAN BE MADE A REFERENCE, its values read from `evaluation`: it can
/// when the rank of the rows of its part, at the geometry the sketch holds, does not grow with it - the others hold
/// what it holds, so taken off the driving rows it lets nothing go. A dimension that is a reference already, or has no
/// row of the solve, fits. The released ruler of a dimension that argues judged it so (`dim_redundant`) and refused
/// the one that defined the geometry.
#[must_use]
pub fn as_reference(sketch: &SketchRec, evaluation: &Evaluation, constraint: Id<ConstraintRec>) -> AsReference {
    let problem = sketch_problem(sketch, evaluation);
    if freedom_taken(&problem, ConstraintKey { raw: constraint.raw() }) == 0 {
        AsReference::Fits
    } else {
        AsReference::TakesFreedom
    }
}
