//! The solve of a sketch: the one caller of [`qymcad_solver::sketch::solve`] and [`qymcad_solver::sketch::diagnose`].
//! The settle solves every sketch the edit changed ([`solve_touched`]) and writes the solved points and radii back
//! through the edit; the verdict is read before the geometry, and a value the solve could not reach refuses the run,
//! placed at that value. Reported behaviour: the width of an ellipse whose axis end was tied was taken and silently
//! not applied (#290).
//!
//! The check of a new constraint ([`independence`]) solves the sketch with it and asks the rank of the rows at the
//! solution: a constraint the others already hold, or one that argues with them, is refused before it is written.
//!
//! The settle solves on the thread budget the session gave it; a check and an apply ask the solve of the session's
//! probe ([`TrialProbe::solve_sketch`]). Both reach the solver through [`solve_sketch_on`], and no solve makes a pool
//! of threads of its own.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_doc::{
    ConstraintKind, ConstraintRec, DimensionValue, DocState, DocView, Edit, EntityKind, EntityRec, Evaluation, Id,
    IdAlloc, Refusal, SketchItem, SketchPointRec, SketchRec, ValueKey,
};
use qymcad_math::tol;
use qymcad_solver::sketch::{
    ConstraintKey, Diagnosis, KeptLayout, KeyedConstraint, SketchProblem, SketchRefusal, SketchResult, SketchSolution,
    SolveRequest, residuals,
};
use qymcad_threads::ThreadBudget;

use super::contours::{ContourPass, KeptCurves, Refound};
use super::index::ConstraintIndex;
use super::translate::{KeptProblem, RowKey, sketch_problem};
use super::{follow, relaid};
use crate::{DerivedFacts, ReadAnswer, SolveAnswer, TrialProbe, solve_sketch_on};

mod back;
mod judge;
mod kept;
mod marks;

pub(super) use back::write_back;
use back::{read_back, unreached};
pub(crate) use kept::KeptSettles;
pub use marks::SolvedMarks;

pub(super) use judge::{
    Independence, Judged, Judging, Pin, candidate_holds, candidate_misfit, independence, pin_holding, reference_rows,
    refused, standing_of,
};
pub use judge::{RepeatedPins, repeated_pins};

/// Solves every sketch the edit changed, and every sketch a value read by it changed for, against the revision the edit
/// started from, writes the solved points back and lays the driven copies again from their sources. Before the solve,
/// the curves of the projections that follow their body are written where the last rebuild laid them again
/// ([`relaid`]), and the contours are found from those curves. A sketch whose constraints do not all hold refuses the
/// run, unless it did not hold before the edit either: then the best reached is written, so a sketch left unsolved by a
/// file stays open to the edit that mends it. The solves run on `threads`, the settle's budget.
pub(crate) fn solve_touched(edit: &mut Edit<'_>, settling: Settling<'_>, kept: &KeptSettles) -> Result<(), Refusal> {
    let touched = touched(edit.base(), edit.view().as_view(), settling.evaluation);
    for id in touched {
        let mut layouts = kept.take(id);
        let settled = settle_sketch(edit, id, settling, &mut layouts, kept.marks());
        kept.put(id, layouts);
        settled?;
    }
    Ok(())
}

/// WHETHER `sketch` SOLVES with the numbers of `evaluation`, asked of `probe`, prepared as a settle prepares it (the
/// centres of rectangles in their middles, the touchings followed): a sketch with nothing to solve solves, and a solve
/// not answered judges nothing - it is taken as solving.
pub(super) fn solves(sketch: &SketchRec, evaluation: &Evaluation, probe: &dyn TrialProbe) -> bool {
    let mut copy = sketch.clone();
    prepared(&mut copy, &mut None);
    solve_said(&copy, evaluation, Solver::Probe(probe)) != SolveSaid::Fails
}

/// `sketch` PREPARED FOR A SOLVE, by a settle and a check alike: the centres of its rectangles in their middles, its
/// touchings followed, the index of its constraints caught up in `kept` ([`ConstraintIndex`]), which names the points
/// a settle holds for a size.
fn prepared(sketch: &mut SketchRec, kept: &mut Option<ConstraintIndex>) {
    let index = ConstraintIndex::caught_up(kept, sketch);
    super::rect::centres_to_middle(sketch, index.named());
    super::touch::touchings_follow(sketch, kept);
}

/// Who solves the sketch a check or a settle asks about.
#[derive(Clone, Copy)]
pub(crate) enum Solver<'a> {
    /// The session's solver, which may answer that it is busy.
    Probe(&'a dyn TrialProbe),
    /// A solve on the threads given, always answered.
    Threads(&'a ThreadBudget),
}

/// What a solve said of a sketch.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SolveSaid {
    /// It solves, or holds nothing to solve.
    Solves,
    /// Its solve does not reach a solution.
    Fails,
    /// The solver was busy: it judged nothing, and each asker says what that counts as.
    Unanswered,
}

/// THE READING OF `problem` by `solver`: its solve and the rank of its rows at the solution; `None` when the solver was
/// busy. What a settle asks to judge the rows it laid itself, on the threads it solves on.
pub(super) fn reading_by(problem: &SketchProblem, solver: Solver<'_>) -> Option<std::sync::Arc<crate::SketchReading>> {
    match solver {
        Solver::Probe(probe) => match probe.read_sketch(problem) {
            ReadAnswer::Read(reading) => Some(reading),
            ReadAnswer::Busy => None,
        },
        Solver::Threads(threads) => Some(std::sync::Arc::new(crate::read_sketch_on(
            problem,
            threads,
            &mut qymcad_solver::sketch::DiagnosisMemo::default(),
        ))),
    }
}

/// THE ONE READING OF WHETHER `sketch` SOLVES with the numbers of `evaluation`, solved by `solver` as it stands: a
/// sketch with nothing to solve solves.
fn solve_said(sketch: &SketchRec, evaluation: &Evaluation, solver: Solver<'_>) -> SolveSaid {
    let problem = problem_by(sketch, evaluation, solver);
    if problem.constraints.is_empty() {
        return SolveSaid::Solves;
    }
    match solution_by(&problem, solver) {
        Some(solution) if matches!(solution.result(), SketchResult::Solved { .. }) => SolveSaid::Solves,
        Some(_) => SolveSaid::Fails,
        None => SolveSaid::Unanswered,
    }
}

/// THE PROBLEM `sketch` PUTS TO THE SOLVER with the numbers of `evaluation`, bit for bit what [`sketch_problem`]
/// builds: the probe's patched from the problem it built last ([`TrialProbe::sketch_problem`]), else built whole.
pub(super) fn problem_by(sketch: &SketchRec, evaluation: &Evaluation, solver: Solver<'_>) -> SketchProblem {
    match solver {
        Solver::Probe(probe) => probe.sketch_problem(sketch, evaluation),
        Solver::Threads(_) => sketch_problem(sketch, evaluation),
    }
}

/// THE SOLVE OF `problem` by `solver`, the solve an edit lands; `None` when the solver was busy.
pub(super) fn solution_by(problem: &SketchProblem, solver: Solver<'_>) -> Option<SketchSolution> {
    match solver {
        Solver::Probe(probe) => match probe.solve_sketch(problem) {
            SolveAnswer::Solved(solution) => Some(solution),
            SolveAnswer::Busy => None,
        },
        Solver::Threads(threads) => Some(solve_sketch_on(problem, threads)),
    }
}

/// THE CHECK OF A CHANGE OF VALUES AGAINST THE SKETCHES THAT READ THEM: every sketch whose typed values come out
/// otherwise in the revision `after` than in `base` (a parameter it reads set anew), solved by `probe` with the numbers
/// the commit of `after` worked out, refuses the change where it
/// held before and holds no more - the refusal the settle of the run meets ([`unreached`]), so the check of a value
/// answers what its run will do. A solve not answered judges nothing.
///
/// # Errors
///
/// The refusal of a sketch that no longer holds: `sketch-value-not-reached` at the value left off.
pub(crate) fn values_reached(ran: &crate::scratch::Scratched, probe: &dyn TrialProbe) -> Result<(), Refusal> {
    let crate::scratch::Scratched { began: base, now: Some(after) } = ran else { return Ok(()) };
    let evaluation = &after.evaluation;
    let before = base.view();
    let view = after.view();
    for id in touched(base, view, evaluation) {
        let (Some(was), Some(now)) = (before.sketch(id), view.sketch(id)) else { continue };
        // prepared as the settle prepares it, so the check meets the touchings the run holds past an end
        let mut copy = now.clone();
        let mut index = None;
        prepared(&mut copy, &mut index);
        let held = || solve_said(was, &base.evaluation, Solver::Probe(probe)) == SolveSaid::Solves;
        let problem = probe.sketch_problem(&copy, evaluation);
        if problem.constraints.is_empty() {
            continue;
        }
        let Some(solution) = solution_by(&problem, Solver::Probe(probe)) else { continue };
        reached_into(&mut copy, Solved { problem: &problem, solution: &solution }, held)?;
        // the second solve of the settle, after a touching held past an end, is checked as the run does it
        let mut ids = IdAlloc::past(1, copy.constraints.iter().map(|c| c.id.raw()).max());
        if super::touch::held_past_ends(&mut copy, &mut index, &mut || ids.fresh())? {
            let problem = probe.sketch_problem(&copy, evaluation);
            let Some(again) = solution_by(&problem, Solver::Probe(probe)) else { continue };
            reached_into(&mut copy, Solved { problem: &problem, solution: &again }, held)?;
        }
    }
    Ok(())
}

/// What a settle keeps from frame to frame: the splits of the problem with the points held for a size and of the
/// problem as it stands, and the curves its contours were found from.
#[derive(Clone, Debug, Default)]
pub(crate) struct SettleLayouts {
    /// The split of the problem with the points held for a size.
    held: KeptLayout,
    /// The split of the problem as it stands.
    plain: KeptLayout,
    /// The split of the problem with every point held but those a value typed anew sizes ([`still_for_values`]):
    /// fixed otherwise than the other two, so kept apart from them.
    still: KeptLayout,
    /// The problem of the sketch the settle before put to the solver, patched to the next ([`KeptProblem`]).
    problem: KeptProblem,
    /// The index of the constraints of the sketch the settle before read, caught up to the next ([`ConstraintIndex`]).
    index: Option<ConstraintIndex>,
    /// The curves the frame before found its contours from.
    curves: KeptCurves,
    /// The mark of the problem given out that `plain` solved last ([`KeptProblem::given`]); `None` where it solved
    /// another problem last.
    plain_mark: Option<u64>,
    /// The problem given out that `held` solved last, and the points it held; `None` where it solved another last.
    held_mark: Option<HeldMark>,
}

/// Which of the two problems of a settle is solved.
#[derive(Clone, Copy)]
enum Posed<'k> {
    /// With the points `keys` held for a size held still.
    Held(&'k BTreeSet<qymcad_solver::sketch::PointKey>),
    /// As it stands.
    Plain,
}

/// The problem given out that the split of the points held for a size solved last, and the points it held.
#[derive(Clone, Debug)]
struct HeldMark {
    mark: u64,
    keys: BTreeSet<qymcad_solver::sketch::PointKey>,
}

impl SettleLayouts {
    /// What the whole pass of the contours finds in `sketch`, where the last frame found it ([`KeptCurves`]).
    pub(super) fn found_for(
        &self,
        sketch: &SketchRec,
        relaid: &BTreeMap<Id<EntityRec>, qymcad_curve2::Curve>,
    ) -> Option<&[super::contours::Found]> {
        self.curves.found_for(sketch, relaid)
    }
}

impl SettleLayouts {
    /// The solve of `problem`, posed as `posed`, asked by `request`: answered by the split of that problem kept.
    /// The problem as it stands, given out under a mark, is posed as what changed in it since the problem solved last
    /// through `plain` where that was the one it was patched from ([`qymcad_solver::sketch::Touched`]).
    fn solve(&mut self, problem: &SketchProblem, posed: Posed<'_>, solving: Solving<'_>) -> SketchSolution {
        let request = request_of(solving);
        match posed {
            Posed::Held(keys) => {
                // what the step touched, and every point held now and not before or before and not now
                let touched = solving.given.and_then(|given| given.since).and_then(|change| {
                    let was = self.held_mark.as_ref().filter(|was| was.mark == change.from)?;
                    let mut touched = change.touched.clone();
                    touched.points.extend(was.keys.symmetric_difference(keys).copied());
                    Some(touched)
                });
                let solution = self.held.solve_touched(problem, touched.as_ref(), &request);
                self.held_mark = solving.given.map(|given| HeldMark { mark: given.mark, keys: keys.clone() });
                solution
            }
            Posed::Plain => {
                let since = solving.given.and_then(|given| given.since).filter(|c| Some(c.from) == self.plain_mark);
                let solution = self.plain.solve_touched(problem, since.map(|c| &c.touched), &request);
                self.plain_mark = solving.given.map(|given| given.mark);
                solution
            }
        }
    }
}

/// The settle of the sketch `id`, one the edit changed: the curves of its projections written where the last rebuild
/// laid them, the sketch solved and written back, its driven copies laid, its contours found again. A sketch whose
/// constraints do not all hold refuses the run, unless it did not hold before the edit either.
pub(super) fn settle_sketch(
    edit: &mut Edit<'_>,
    id: Id<SketchRec>,
    settling: Settling<'_>,
    layouts: &mut SettleLayouts,
    marks: Option<&SolvedMarks>,
) -> Result<(), Refusal> {
    let Settling { evaluation, threads, facts, pace, contours } = settling;
    let Some(mut sketch) = edit.view().sketch(id).cloned() else {
        return Ok(());
    };
    // a dimension typed anew or laid: what it sizes moves, the rest is tried still first
    let index = ConstraintIndex::caught_up(&mut layouts.index, &sketch);
    let values = Evaluations { before: &edit.base().evaluation, now: evaluation };
    let moved = moved_dimensions(values, &sketch, index.dimensions());
    let relaid = relaid::relaid(&sketch, facts);
    relaid::write_back(&mut sketch, &relaid);
    prepared(&mut sketch, &mut layouts.index);
    let given = layouts.problem.given(&sketch, evaluation);
    let problem = &given.problem;
    let named = ConstraintIndex::caught_up(&mut layouts.index, &sketch).named();
    let held = super::rect::held_for_size(&sketch, edit.base().view().sketch(id), None, named);
    let frame = matches!(pace, Pace::Frame(_)) || contours == ContourPass::Frame;
    let marked = Marked { mark: given.mark, since: given.since.as_ref() };
    let solving = Solving {
        threads,
        pace,
        hold: if frame { HoldKept::Always } else { HoldKept::WhereSolved },
        given: Some(marked),
    };
    let still = if frame { Vec::new() } else { still_for_values(&sketch, &moved) };
    let holds = Holds { still: &still, size: &held };
    let solved =
        if problem.constraints.is_empty() { None } else { Some(solve_settled(problem, holds, solving, layouts)) };
    let mut written = sketch;
    let judge = Judge { id, pace, threads };
    if let Some(solution) = &solved {
        reached_into(&mut written, Solved { problem, solution }, || judge.refuses(edit))?;
        // a touching the solve carried past an end of a curve is held at that end, and the sketch solved again - by a
        // whole solve, as the released one held it (`solve_sketch_drag`); a frame of a gesture follows the touching
        // and leaves the hold to the release
        if !frame && super::touch::held_past_ends(&mut written, &mut layouts.index, &mut || edit.new_id())? {
            let problem = sketch_problem(&written, evaluation);
            // a problem not given out: the plain split solves it whole
            let again = solve_settled(&problem, holds, Solving { given: None, ..solving }, layouts);
            // the second solve is read as the first: one that does not reach refuses the run alike
            reached_into(&mut written, Solved { problem: &problem, solution: &again }, || judge.refuses(edit))?;
        }
    }
    if let Some(slot) = edit.sketches().get_mut(id) {
        *slot = written;
    }
    follow::copies(edit, id, evaluation)?;
    let refound = Refound { sketch: id, evaluation, relaid: &relaid, pass: contours };
    super::contours::refresh(edit, &refound, &mut layouts.curves)?;
    // the sketch as the settle leaves it, marked where it stands solved: the rebuild's copy answers at once ([`marks`])
    if let Some(marks) = marks
        && !frame
        && let Some(stored) = edit.view().sketch(id)
    {
        mark_if_standing(stored, marks::Read { projected: &relaid, evaluation }, layouts, marks);
    }
    Ok(())
}

/// `stored`, the sketch as a settle leaves it, marked in `marks` where it stands solved by the one rule of the copy
/// ([`standing`]), its problem read from the problem the settle kept without a mark ([`KeptProblem::peeked`]) and its
/// constraints by the index the settle kept: what the rebuild's copy would find of it, found once here.
fn mark_if_standing(stored: &SketchRec, read: marks::Read<'_>, layouts: &mut SettleLayouts, marks: &SolvedMarks) {
    let problems = &layouts.problem;
    let mut patched = |copy: &SketchRec| problems.peeked(copy, read.evaluation);
    let by = StandingRead { index: &mut layouts.index, problem_of: &mut patched };
    if matches!(standing(stored, read, by), Standing::Stands) {
        marks.put(stored, read);
    }
}

/// A solve of a settle and the problem it solved.
#[derive(Clone, Copy)]
struct Solved<'s> {
    problem: &'s SketchProblem,
    solution: &'s SketchSolution,
}

/// What a solve of the settle of the sketch `id` is read by: how far the solves go, the threads.
#[derive(Clone, Copy)]
struct Judge<'j> {
    id: Id<SketchRec>,
    pace: Pace<'j>,
    threads: &'j ThreadBudget,
}

impl Judge<'_> {
    /// Whether a solve of the settle that did not reach refuses the run: it does, but a frame of a drag (a compromise
    /// with the pointer until the release solves it), a dimension laid that argues with the others (laid, the sketch
    /// showing the conflict), and a sketch that did not hold before the edit either.
    fn refuses(self, edit: &Edit<'_>) -> bool {
        matches!(self.pace, Pace::Whole) && !lays_dimension(edit, self.id) && held_before(edit, self.id, self.threads)
    }
}

/// THE ONE READING OF A SOLVE, of a settle and of a check, the first and the one after a touching held past an end
/// alike: what it reached written into `written`; one that did not reach refuses where `refuses` says (asked only
/// then), and is written as far as it got otherwise.
fn reached_into(written: &mut SketchRec, solved: Solved<'_>, refuses: impl FnOnce() -> bool) -> Result<(), Refusal> {
    let Solved { problem, solution } = solved;
    let reached = match solution.result() {
        SketchResult::Solved { geometry } => geometry,
        SketchResult::Unsolved { best, .. } => {
            if refuses() {
                return Err(unreached(written, problem, solution));
            }
            best
        }
    };
    write_back(written, problem, reached);
    read_back(written, problem, reached);
    Ok(())
}

/// The points a settle tries to keep where they stand: those a value typed anew leaves alone, and those held for a
/// size.
#[derive(Clone, Copy)]
struct Holds<'h> {
    /// Every point but what the values typed anew size ([`still_for_values`]); empty when no value moved alone.
    still: &'h [Id<SketchPointRec>],
    /// The points held for a size ([`super::rect::held_for_size`]).
    size: &'h [Id<SketchPointRec>],
}

/// THE SOLVE OF A SETTLE, the nearest change first: with every point a value typed anew does not size held still,
/// where the sketch's own rows hold with them to [`HELD_SOLVED`] - the radius of a rounding of a square with no sizes
/// typed 2 -> 4 moved its side 0.76 when every point was pulled alike, as a person resizing a rounding in a pro-CAD
/// program sees only the rounding change; else the solve holding the points held for a size ([`solve_holding`]).
fn solve_settled(
    problem: &SketchProblem,
    holds: Holds<'_>,
    solving: Solving<'_>,
    layouts: &mut SettleLayouts,
) -> SketchSolution {
    if !holds.still.is_empty() {
        let keys: BTreeSet<_> = holds.still.iter().chain(holds.size).map(|p| super::translate::pk(*p)).collect();
        // solved through a split of its own: the points held here are not those a frame holds
        let solution = layouts.still.solve(&super::translate::held_still(problem, &keys), &request_of(solving));
        if own_residual(problem, &solution) <= HELD_SOLVED && radii_kept(problem, &solution, &keys) {
            return solution;
        }
    }
    solve_holding(problem, holds.size, solving, layouts)
}

/// Whether every circle whose centre `held` holds kept its radius in `solution`: holding a point holds no radius, and
/// a circle beside the one sized could otherwise give way by growing in its place.
fn radii_kept(
    problem: &SketchProblem,
    solution: &SketchSolution,
    held: &BTreeSet<qymcad_solver::sketch::PointKey>,
) -> bool {
    let (SketchResult::Solved { geometry } | SketchResult::Unsolved { best: geometry, .. }) = solution.result();
    (0..problem.radii.len()).all(|k| {
        let radius = &problem.radii[k];
        !held.contains(&radius.centre)
            || geometry.radii.get(k).is_some_and(|now| (radius.value.mm - now.mm).abs() <= tol::SKETCH_WELD.mm)
    })
}

/// The solve of `problem` with the points `held` held still, where the sketch solves with them held
/// ([`super::rect::held_for_size`]); else the solve of `problem` as it is.
fn solve_holding(
    problem: &SketchProblem,
    held: &[Id<SketchPointRec>],
    solving: Solving<'_>,
    layouts: &mut SettleLayouts,
) -> SketchSolution {
    if !held.is_empty() {
        let keys: BTreeSet<_> = held.iter().map(|p| super::translate::pk(*p)).collect();
        let holding = super::translate::held_still(problem, &keys);
        let solution = layouts.solve(&holding, Posed::Held(&keys), solving);
        // SOLVED IS TOLD BY THE SKETCH'S OWN ROWS, not by the hold, a soft pull of which a little is always left under
        // a corner dragged away from it, and to the precision the polish reaches: a side held 0.0009 short of a
        // collinear line by its anchor left 1e-7 and passed at 1e-6. A frame of a
        // gesture keeps the hold whatever it leaves: a frame is a compromise with the pointer until the release solves
        // it, and the release lets the hold go if the sketch does not solve with it.
        if solving.hold == HoldKept::Always || own_residual(problem, &solution) <= HELD_SOLVED {
            return solution;
        }
    }
    layouts.solve(problem, Posed::Plain, solving)
}

/// The request a settle solves with at its pace.
fn request_of(solving: Solving<'_>) -> SolveRequest<'_> {
    let Solving { threads, pace, .. } = solving;
    match pace {
        Pace::Whole => crate::probe::whole_request(threads),
        Pace::Frame(clock) => SolveRequest {
            drag: None,
            budget: qymcad_solver::sketch::Budget { steps: qymcad_solver::sketch::Budget::FRAME_STEPS, clock },
            sizes: qymcad_solver::sketch::SizeHold::Free,
            threads,
        },
    }
}

/// How a settle solves: the threads, the pace and when the points held for a size stay held.
#[derive(Clone, Copy)]
struct Solving<'s> {
    threads: &'s ThreadBudget,
    pace: Pace<'s>,
    hold: HoldKept,
    /// The problem given out to the settle, where the problem solved is that one ([`Marked`]).
    given: Option<Marked<'s>>,
}

/// The mark of the problem a settle was given out ([`KeptProblem::given`]) and what changed in it since the
/// problem it was patched from.
#[derive(Clone, Copy)]
struct Marked<'g> {
    mark: u64,
    since: Option<&'g super::translate::Change>,
}

/// When a solve keeps the points held for a size held.
#[derive(Clone, Copy, PartialEq, Eq)]
enum HoldKept {
    /// Whatever it leaves: a frame of a gesture.
    Always,
    /// Where the sketch's own rows hold with them to [`HELD_SOLVED`]: an edit, the release of a gesture.
    WhereSolved,
}

/// The root of the sum of the squares of the rows of the sketch a solve with the points held for a size may leave and
/// keep them held, mm: the precision the polish reaches. Judged by the verdict, which passes up to 1e-2 mm, a side held
/// 0.0009 mm short of a collinear line by the anchor of its rectangle was kept short.
const HELD_SOLVED: f64 = 1e-9;

/// The root of the sum of the squares of the residuals of the rows of `problem` that hold it (every row but a
/// reference), at the geometry `solution` reached.
fn own_residual(problem: &SketchProblem, solution: &SketchSolution) -> f64 {
    let reference = reference_rows(problem);
    residuals(problem, solution)
        .iter()
        .filter(|r| !reference.contains(&r.key))
        .fold(0.0, |sum, r| sum + r.residual * r.residual)
        .sqrt()
}

/// How far a settle's solves go.
#[derive(Clone, Copy)]
pub(crate) enum Pace<'c> {
    /// Every step a solve takes, sizes held, no clock: what an edit lands and a gesture's release solves.
    Whole,
    /// A frame of a gesture: the steps of a frame, sizes left free as a position is, the caller's clock (half a
    /// second a frame in the released program): a compromise with the pointer the release solves whole.
    Frame(&'c (dyn qymcad_math::lm::Clock + Sync)),
}

/// What the settle solves the touched sketches with.
#[derive(Clone, Copy)]
pub(crate) struct Settling<'s> {
    /// How far the solves go.
    pub(crate) pace: Pace<'s>,
    /// The values of the draft.
    pub(crate) evaluation: &'s Evaluation,
    /// The threads the solves run on: the settle's budget.
    pub(crate) threads: &'s ThreadBudget,
    /// The facts of the latest derived data: the projected curves as the rebuild laid them again.
    pub(crate) facts: &'s dyn DerivedFacts,
    /// How far the contours of the sketches solved are found again.
    pub(crate) contours: ContourPass,
}

/// The sketches to solve: new ones, changed ones, and those whose typed values came out otherwise than in the
/// revision the edit started from (a parameter they read was changed).
fn touched(base: &DocState, view: DocView<'_>, evaluation: &Evaluation) -> Vec<Id<SketchRec>> {
    let before = base.view();
    let moved = MovedValues::between(Evaluations { before: &base.evaluation, now: evaluation });
    view.sketches()
        .iter()
        .filter(|s| match before.sketch(s.id) {
            None => !s.entities.is_empty() || !s.constraints.is_empty(),
            Some(was) => *was != **s || moved.reach(s),
        })
        .map(|s| s.id)
        .collect()
}

/// THE VALUES WHOSE NUMBER MOVED between the revision an edit started from and its draft ([`differs`]), found once for
/// every sketch of the document: read sketch by sketch, every typed value of every sketch is looked up twice on every
/// step.
struct MovedValues {
    keys: BTreeSet<ValueKey>,
}

impl MovedValues {
    /// The values that moved between `values.before` and `values.now`: a key with a number on neither side moved not.
    fn between(values: Evaluations<'_>) -> MovedValues {
        let Evaluations { before, now } = values;
        let keys =
            before.values().keys().chain(now.values().keys()).filter(|key| differs(values, key)).cloned().collect();
        MovedValues { keys }
    }

    /// Whether a typed value of `sketch` moved: a dimension of it, the size or the turn of an ellipse, the turn of a
    /// figure, the height of a text.
    fn reach(&self, sketch: &SketchRec) -> bool {
        self.keys.iter().any(|key| match key {
            ValueKey::Dimension(at) => {
                at.sketch == sketch.id && sketch.constraints.get(at.constraint).is_some_and(|c| c.dimension.is_some())
            }
            ValueKey::SketchItem(at) => at.sketch == sketch.id && typed_item(sketch, at.item),
            ValueKey::Param(_)
            | ValueKey::Feature(_)
            | ValueKey::Datum(_)
            | ValueKey::Joint(_)
            | ValueKey::Connector(_)
            | ValueKey::Relation(_)
            | ValueKey::CompPattern(_) => false,
        })
    }
}

/// Whether `item` is a typed value of `sketch` a solve reads: the size or the turn of an ellipse of it, the turn of a
/// figure of it, the height of a text of it.
fn typed_item(sketch: &SketchRec, item: SketchItem) -> bool {
    match item {
        SketchItem::EllipseWidth(curve) | SketchItem::EllipseHeight(curve) | SketchItem::EllipseTurn(curve) => {
            sketch.entities.get(curve).is_some_and(|e| matches!(e.kind, EntityKind::Ellipse { .. }))
        }
        SketchItem::PolygonTurn(figure) => sketch.figures.contains(figure),
        SketchItem::TextHeight(text) => sketch.texts.contains(text),
        SketchItem::Pattern(_) | SketchItem::PolygonSides(_) => false,
    }
}

/// The values of the revision an edit started from and of its draft.
#[derive(Clone, Copy)]
struct Evaluations<'e> {
    /// Before the edit.
    before: &'e Evaluation,
    /// Now.
    now: &'e Evaluation,
}

/// Whether the value `key` has another number now than before.
fn differs(values: Evaluations<'_>, key: &ValueKey) -> bool {
    let Evaluations { before, now } = values;
    match (before.number(key), now.number(key)) {
        (Ok(a), Ok(b)) => (a - b).abs() > tol::VALUE,
        (Ok(_), Err(_)) | (Err(_), Ok(_)) => true,
        (Err(_), Err(_)) => false,
    }
}

/// The dimensions of the sketch whose value has another number now.
fn moved_dimensions(
    values: Evaluations<'_>,
    sketch: &SketchRec,
    dimensions: impl Iterator<Item = Id<ConstraintRec>>,
) -> Vec<Id<ConstraintRec>> {
    dimensions
        .filter(|id| differs(values, &ValueKey::Dimension(DimensionValue { sketch: sketch.id, constraint: *id })))
        .collect()
}

/// THE POINTS A CHANGE OF THE DIMENSIONS `moved` LEAVES ALONE: every point of the sketch but those the dimensions tie,
/// the points of the curves about a centre they size (an arc's ends and centre for its radius) and the points those
/// stand on. Empty when no dimension moved.
fn still_for_values(sketch: &SketchRec, moved: &[Id<ConstraintRec>]) -> Vec<Id<SketchPointRec>> {
    if moved.is_empty() {
        return Vec::new();
    }
    let mut touched: BTreeSet<Id<SketchPointRec>> = BTreeSet::new();
    for constraint in moved.iter().filter_map(|c| sketch.constraints.get(*c)) {
        constraint.kind.each_point(&mut |point| {
            touched.insert(point);
        });
    }
    let centres: Vec<Id<SketchPointRec>> = touched.iter().copied().collect();
    for centre in centres {
        touched.extend(sketch.rounds_about(centre).flat_map(|curve| curve.kind.points()));
    }
    for constraint in sketch.constraints.iter() {
        if let ConstraintKind::Coincident { first, second } = constraint.kind {
            if touched.contains(&first) {
                touched.insert(second);
            } else if touched.contains(&second) {
                touched.insert(first);
            }
        }
    }
    sketch.points.iter().map(|point| point.id).filter(|point| !touched.contains(point)).collect()
}

/// Whether the edit lays a driving dimension new in the sketch `id`: one the check found arguing with the others is
/// laid all the same ([`super::check::standing`]), so the settle writes what the solve reached.
fn lays_dimension(edit: &Edit<'_>, id: Id<SketchRec>) -> bool {
    let base = edit.base();
    let before = base.view().sketch(id);
    let view = edit.view();
    let Some(now) = view.sketch(id) else { return false };
    now.constraints.iter().any(|c| {
        c.dimension.as_ref().is_some_and(|d| d.mode == qymcad_doc::DimMode::Driving)
            && before.is_none_or(|was| was.constraints.get(c.id).is_none())
    })
}

/// Whether the sketch solved in the revision the edit started from (a sketch new in the edit counts as solved).
fn held_before(edit: &Edit<'_>, id: Id<SketchRec>, threads: &ThreadBudget) -> bool {
    let base = edit.base();
    let Some(sketch) = base.view().sketch(id) else {
        return true;
    };
    solve_said(sketch, &base.evaluation, Solver::Threads(threads)) == SolveSaid::Solves
}

/// How far a constraint of a sketch may stand off where it holds and the sketch still be taken as solved, mm: the
/// rounding of a solve that settled it (its points written to 1e-12) and far under the 0.3 um a file of the report held
/// its points off by.
const STANDS_SOLVED: f64 = 1e-9;

/// THE SKETCH AS ITS CONSTRAINTS PLACE IT, for building, the record itself untouched: `None` at once for a sketch its
/// settle left standing solved, as it is, with what is read beside it ([`SolvedMarks`]); else a copy of `sketch` with
/// the curves of its projections written where `read.projected` lays them and made ready as an edit makes it (the centres of
/// rectangles in their middles, the touchings followed), solved whole on `threads` with the values of `read.evaluation`; no
/// solve is asked of a sketch standing within [`STANDS_SOLVED`] of every constraint. `None` when there is nothing to
/// solve, when the solve does not reach a solution, or when the solution stands where the points stand already. A file
/// whose points stood 0.3 um off their constraints built a film a fraction of a micron thick in a wall where a slot was
/// drawn to its face; the body is built from the solved copy, and the document read back as it was saved stays
/// unedited.
#[must_use]
pub fn solved_copy(sketch: &SketchRec, read: CopyRead<'_>, threads: &ThreadBudget) -> Option<SketchRec> {
    let CopyRead { projected, evaluation, marks } = read;
    // a sketch its settle left standing solved, as it is, with what is read beside it: the check would find the same
    if marks.stands(sketch, marks::Read { projected, evaluation }) {
        return None;
    }
    let mut whole = |copy: &SketchRec| sketch_problem(copy, evaluation);
    let by = StandingRead { index: &mut None, problem_of: &mut whole };
    let Standing::Moves(moving) = standing(sketch, marks::Read { projected, evaluation }, by) else {
        return None;
    };
    let Moving { mut copy, problem } = *moving;
    let solution = solve_sketch_on(&problem, threads);
    let SketchResult::Solved { geometry } = solution.result() else { return None };
    write_back(&mut copy, &problem, geometry);
    read_back(&mut copy, &problem, geometry);
    let moved = copy.points != sketch.points || copy.entities != sketch.entities;
    moved.then_some(copy)
}

/// What [`solved_copy`] reads of a sketch besides the sketch: the curves its projections were laid at, the numbers,
/// and the sketches a settle left standing solved.
#[derive(Clone, Copy)]
pub struct CopyRead<'r> {
    /// The curves of the projections, laid where the bodies stand.
    pub projected: &'r BTreeMap<Id<EntityRec>, qymcad_curve2::Curve>,
    /// The numbers of the document.
    pub evaluation: &'r Evaluation,
    /// The sketches the settle left standing solved ([`SolvedMarks`]).
    pub marks: &'r SolvedMarks,
}

/// Whether a sketch stands where its constraints place it, read as the copy of the rebuild reads it.
enum Standing {
    /// It stands: nothing to solve, or within rounding of every constraint, prepared as it is.
    Stands,
    /// It does not: the copy prepared and its problem, to solve.
    Moves(Box<Moving>),
}

/// What [`standing`] reads a sketch by: the index of its constraints kept, and how its problem is put.
struct StandingRead<'k> {
    index: &'k mut Option<ConstraintIndex>,
    problem_of: &'k mut dyn FnMut(&SketchRec) -> SketchProblem,
}

/// The copy of a sketch prepared and its problem, to solve.
struct Moving {
    copy: SketchRec,
    problem: SketchProblem,
}

/// WHETHER `sketch` STANDS SOLVED with what is read beside it: copied, its projections' curves written, prepared as a
/// settle prepares it, its problem put by `problem_of` - it stands where the problem holds nothing, or where the
/// preparing moved nothing and every row stands within rounding. The one rule the copy of the rebuild and the mark of a
/// settle answer by. The two answer alike because the problem patched is the problem built whole, bit for bit
/// ([`KeptProblem`]), and the index caught up the index read whole ([`ConstraintIndex`]).
fn standing(sketch: &SketchRec, read: marks::Read<'_>, by: StandingRead<'_>) -> Standing {
    let StandingRead { index, problem_of } = by;
    let mut copy = sketch.clone();
    relaid::write_back(&mut copy, read.projected);
    prepared(&mut copy, index);
    let problem = problem_of(&copy);
    if problem.constraints.is_empty() {
        return Standing::Stands;
    }
    // a sketch an edit settled stands within rounding of its constraints: no solve is asked of it
    let standing = qymcad_solver::sketch::residuals_standing(&problem);
    let unmoved = copy.points == sketch.points && copy.entities == sketch.entities;
    if unmoved && standing.iter().all(|r| r.residual < STANDS_SOLVED) {
        return Standing::Stands;
    }
    Standing::Moves(Box::new(Moving { copy, problem }))
}
