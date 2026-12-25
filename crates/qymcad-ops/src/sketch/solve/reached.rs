//! THE ONE SOLVE OF A SKETCH AN EDIT CHANGED, as a settle writes it and as a check of a value asks it: the sketch
//! prepared, the points held, the solve, the touchings carried past an end held and the second solve. The one job owned
//! here: what the check of a value says is what the first solve of its run does, from one memory
//! ([`SettleLayouts`]), so the run after the check is answered from what the check solved.

use qymcad_doc::{ConstraintRec, Id, IdAlloc, Refusal, SketchPointRec, SketchRec};
use qymcad_solver::sketch::{SketchProblem, SketchResult, SketchSolution};
use qymcad_threads::ThreadBudget;

use super::back::{read_back, unreached, write_back};
use super::marks::{NumberRead, numbers_read};
use super::{
    Evaluations, HoldKept, Holds, Marked, Pace, SettleLayouts, SolveSaid, Solver, Solving, moved_dimensions,
    solve_said, solve_settled, still_for_values, touched,
};
use crate::sketch::index::ConstraintIndex;
use crate::sketch::rect::SizeRead;
use crate::sketch::refusals::corner_does_not_fit;
use crate::sketch::relaid;
use crate::sketch::sizes::{Moved, Turned, leg_past_its_side, past_a_side, seat_two_distances};
use crate::sketch::touch::held_past_ends;
use crate::{DerivedFacts, TrialProbe};

/// What the solve of a changed sketch is posed from.
#[derive(Clone, Copy)]
pub(super) struct Posing<'p> {
    /// The values before the edit and now.
    pub(super) values: Evaluations<'p>,
    /// The sketch before the edit; `None` for one the edit made.
    pub(super) was: Option<&'p SketchRec>,
    /// The threads the solves run on.
    pub(super) threads: &'p ThreadBudget,
    /// How far the solves go.
    pub(super) pace: Pace<'p>,
    /// When the points held stay held: [`HoldKept::Always`] is a frame of a gesture, which tries no point still and
    /// leaves a touching carried past an end to the release.
    pub(super) hold: HoldKept,
}

/// Where a solve lands: the draft of a run, or the copy of a check.
pub(super) trait Landing {
    /// Whether a solve that does not reach refuses, for a sketch that held before.
    fn refuses(&self) -> bool;
    /// The id of a constraint the solve lays.
    fn fresh(&mut self) -> Id<ConstraintRec>;
}

/// The landing of a check: every value not reached refuses, and the ids are the copy's own.
struct OnCopy {
    ids: IdAlloc,
}

impl Landing for OnCopy {
    fn refuses(&self) -> bool {
        true
    }

    fn fresh(&mut self) -> Id<ConstraintRec> {
        self.ids.fresh()
    }
}

/// THE CHECK OF A CHANGE OF VALUES AGAINST THE SKETCHES THAT READ THEM: every sketch whose typed values come out
/// otherwise in the revision the scratch made than in the one it began on (a parameter it reads set anew), solved as
/// the settle of the run solves it ([`solved_into`]) from the memory of that settle ([`TrialProbe::settle`]) with its
/// projections written where `facts` lay them, refuses the change where it held before and holds no more, so the check
/// of a value answers what the first solve of its run does. The run solves again only while a named measure moves with
/// the solve; the check does not.
///
/// # Errors
///
/// The refusal of a sketch that no longer holds: `sketch-value-not-reached` at the value left off.
pub(crate) fn values_reached(
    ran: &crate::scratch::Scratched,
    probe: &dyn TrialProbe,
    facts: &dyn DerivedFacts,
) -> Result<(), Refusal> {
    let crate::scratch::Scratched { began: base, now: Some(after) } = ran else { return Ok(()) };
    let settle = probe.settle();
    let values = Evaluations { before: &base.evaluation, now: &after.evaluation };
    let before = base.view();
    let view = after.view();
    for id in touched(base, view, values.now) {
        let (Some(was), Some(now)) = (before.sketch(id), view.sketch(id)) else { continue };
        let posing =
            Posing { values, was: Some(was), threads: settle.budget(), pace: Pace::Whole, hold: HoldKept::WhereSolved };
        let mut copy = now.clone();
        relaid::write_back(&mut copy, &relaid::relaid(now, facts));
        let mut landing = OnCopy { ids: IdAlloc::past(1, copy.constraints.iter().map(|c| c.id.raw()).max()) };
        settle.kept().holding(id, |layouts| solved_into(&mut copy, posing, layouts, &mut landing))?;
    }
    Ok(())
}

/// THE SOLVE OF `sketch`, prepared here and written back into it: with the points a value typed anew does not size held
/// where the rows hold with them, then with those held for a size, then as it stands ([`solve_settled`]); a touching
/// the solve carried past an end of a curve is held at that end and the sketch solved again. A solve that does not
/// reach, or a size that carries a cut of a corner past its side, refuses where `landing` says so and the sketch held
/// before the edit; else the best reached is written.
pub(super) fn solved_into(
    sketch: &mut SketchRec,
    posing: Posing<'_>,
    layouts: &mut SettleLayouts,
    landing: &mut dyn Landing,
) -> Result<(), Refusal> {
    // a dimension typed anew or laid: what it sizes moves, the rest is tried still first
    let index = ConstraintIndex::caught_up(layouts.preparing.index(), sketch);
    let sizes = moved_dimensions(posing.values, sketch, index.dimensions());
    layouts.preparing.prepare(sketch);
    // the solve changes no curve's points and no constraint's ends, so the cuts read here stand after it; out of the
    // layouts while they are read, and back in them whatever the solve answers
    let mut kept = std::mem::take(&mut layouts.cuts);
    let cuts = kept.caught_up(sketch);
    let moved = (!sizes.is_empty()).then_some(Moved { sizes: &sizes, cuts });
    let done = solved_moved(sketch, PosedSizes { posing, moved }, layouts, landing);
    layouts.cuts = kept;
    done
}

/// A posing with the dimensions it moves; `None` where it moves none.
#[derive(Clone, Copy)]
struct PosedSizes<'p> {
    posing: Posing<'p>,
    moved: Option<Moved<'p>>,
}

/// The solve of [`solved_into`] with the sketch prepared and its moved dimensions known.
fn solved_moved(
    sketch: &mut SketchRec,
    PosedSizes { posing, moved }: PosedSizes<'_>,
    layouts: &mut SettleLayouts,
    landing: &mut dyn Landing,
) -> Result<(), Refusal> {
    let Posing { values, was, threads, pace, hold } = posing;
    if let Some(moved) = moved {
        if hold == HoldKept::WhereSolved {
            fits(leg_past_its_side(sketch, moved, values.now), || landing.refuses() && held_before(posing, layouts))?;
        }
        seat_two_distances(sketch, moved, values.now);
    }
    let given = layouts.problem.given(sketch, values.now);
    if given.problem.constraints.is_empty() {
        return Ok(());
    }
    let size = layouts.preparing.held_for_size(SizeRead { now: sketch, before: was, led: None });
    let sizing = moved.filter(|_| hold != HoldKept::Always);
    let still = sizing.map_or_else(Vec::new, |moved| still_for_values(sketch, moved));
    let holds = Holds { still: &still, size: &size };
    let marked = Marked { mark: given.mark, since: given.since.as_ref() };
    let solving = Solving { threads, pace, hold, given: Some(marked) };
    let solution = solve_settled(&given.problem, holds, solving, layouts);
    let solved = Solved { problem: &given.problem, solution: &solution };
    reached_into(sketch, solved, || landing.refuses() && held_before(posing, layouts))?;
    if hold == HoldKept::WhereSolved {
        let past = was.zip(moved).and_then(|(was, moved)| past_a_side(Turned { was, now: sketch }, moved));
        fits(past, || landing.refuses() && held_before(posing, layouts))?;
    }
    // a frame of a gesture follows the touching and leaves the hold to the release
    if hold == HoldKept::Always || !held_past_ends(sketch, layouts.preparing.index(), &mut || landing.fresh())? {
        return Ok(());
    }
    // the problem patched from the one just solved: the splits solve what the hold touched
    let again = layouts.problem.given(sketch, values.now);
    let marked = Marked { mark: again.mark, since: again.since.as_ref() };
    let solution = solve_settled(&again.problem, holds, Solving { given: Some(marked), ..solving }, layouts);
    // the second solve is read as the first: one that does not reach refuses the run alike
    let solved = Solved { problem: &again.problem, solution: &solution };
    reached_into(sketch, solved, || landing.refuses() && held_before(posing, layouts))
}

/// The refusal of a cut of a corner touching a side past its far end, at the end `past` it touches it at, where
/// `refuses` says (asked only then).
fn fits(past: Option<Id<SketchPointRec>>, refuses: impl FnOnce() -> bool) -> Result<(), Refusal> {
    match past {
        Some(end) if refuses() => Err(corner_does_not_fit(Some(end))),
        Some(_) | None => Ok(()),
    }
}

/// A solve and the problem it solved.
#[derive(Clone, Copy)]
struct Solved<'s> {
    problem: &'s SketchProblem,
    solution: &'s SketchSolution,
}

/// What a solve reached written into `written`; one that did not reach refuses where `refuses` says (asked only then),
/// and is written as far as it got otherwise.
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

/// What the solve of the revision an edit started from said, with what it was read from.
#[derive(Clone, Debug)]
pub(super) struct BaseSaid {
    sketch: SketchRec,
    numbers: Vec<NumberRead>,
    said: SolveSaid,
}

/// Whether the sketch solved in the revision the edit started from (a sketch new in the edit counts as solved): solved
/// whole once a revision and remembered, asked again by every figure of a value that is not reached.
fn held_before(posing: Posing<'_>, layouts: &mut SettleLayouts) -> bool {
    let Some(sketch) = posing.was else { return true };
    let numbers = numbers_read(sketch.id, posing.values.before);
    if let Some(base) = layouts.base.as_ref().filter(|base| base.numbers == numbers && base.sketch == *sketch) {
        return base.said == SolveSaid::Solves;
    }
    let said = solve_said(sketch, posing.values.before, Solver::Threads(posing.threads));
    layouts.base = Some(BaseSaid { sketch: sketch.clone(), numbers, said });
    said == SolveSaid::Solves
}
