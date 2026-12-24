//! The trials a check may ask for: whether a body operation or a node would land, the solve of a sketch problem, and
//! its reading - the solve and the rank of its rows at the solution, remembered by the problem ([`SketchReadings`]).
//!
//! The session gives them ([`TrialProbe`]): it holds the kernel, the rebuild's translator and the program's one
//! [`ThreadBudget`]. A check builds what it asks about and asks; it never holds a kernel or a pool of threads itself.

use std::sync::Arc;

use qymcad_doc::{ComponentRec, Evaluation, FeatureKind, Id, NodePlace, Refusal, SketchRec};
use qymcad_kernel_port::BodyOperation;
use qymcad_math::Latest;
use qymcad_math::lm::NoDeadline;
use qymcad_solver::sketch::{
    Budget, Diagnosis, DiagnosisMemo, Drag, KeptLayout, PointKey, SizeHold, SketchProblem, SketchSolution,
    SolveRequest, diagnose, solve,
};
use qymcad_threads::ThreadBudget;

/// The trials an operation's check may ask for: given by the session, which holds the kernel and the solver.
pub trait TrialProbe {
    /// Whether `op` would land, by the same door and the same intent check the rebuild uses.
    fn trial_body(&self, op: &BodyOperation) -> TrialAnswer;

    /// Whether a node of `kind` put at `place` in the timeline of `part` would land: the session translates the node
    /// by the rebuild's translator against the body the part leaves at `place`, and asks the kernel's trial. What a
    /// check of a node asks where the document cannot judge it (a hole wider than its face, a plane that misses the
    /// body it splits).
    fn try_feature(&self, part: Id<ComponentRec>, place: NodePlace, kind: &FeatureKind) -> TrialAnswer;

    /// The solve of a sketch problem, on the program's thread budget ([`solve_sketch_on`]), with every step the solve
    /// takes and no clock: the answer an edit would land.
    fn solve_sketch(&self, problem: &SketchProblem, of: ProblemOf) -> SolveAnswer;

    /// A frame of a drag of a sketch problem, the point of `drag` led by the pointer ([`drag_sketch_on`]), on the
    /// program's thread budget.
    fn drag_sketch(&self, problem: &SketchProblem, drag: Drag) -> SolveAnswer;

    /// The reading of a sketch problem: its solve ([`TrialProbe::solve_sketch`]) and the rank of its rows at the
    /// solution ([`read_sketch_on`]). The badges of the constraints, the freedom of the sketch and the check of a new
    /// constraint all read it, and the session remembers it by the problem ([`SketchReadings`]), so a sketch shown
    /// every frame is read once per change.
    fn read_sketch(&self, problem: &SketchProblem, of: ProblemOf) -> ReadAnswer;

    /// THE PROBLEM `sketch` PUTS TO THE SOLVER with the numbers of `evaluation`, as [`crate::sketch_problem`] builds
    /// it, bit for bit: the session patches it from the problem it built last ([`SketchReadings::problem`]), so a
    /// check after a step walks what the step wrote, not the sketch.
    fn sketch_problem(&self, sketch: &SketchRec, evaluation: &Evaluation) -> SketchProblem;

    /// THE SETTLE THE RUN OF WHAT IS CHECKED ENDS WITH: a check of a value solves by its memory, and the run after it is
    /// answered from what the check solved.
    fn settle(&self) -> &crate::OpsSettle;
}

/// HOW MUCH OF A SKETCH A PROBLEM HOLDS, told by the asker: what a solve remembers of a sketch part by part lets go of
/// every part the next problem of the sketch does not hold, so parts asked by themselves keep out of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProblemOf {
    /// The whole sketch.
    Sketch,
    /// Parts of it taken out by themselves ([`qymcad_solver::sketch::parts_with`]).
    Parts,
}

/// What a trial answered.
#[derive(Clone, Debug, PartialEq)]
pub enum TrialAnswer {
    /// It would land.
    Fits,
    /// It would be refused, and why.
    Refused(Refusal),
    /// The kernel is busy with a rebuild; ask again.
    Busy,
    /// What the trial reads is not built yet (the body above it is still rebuilding, or never built).
    NotReady,
}

/// What a solve asked of the probe answered.
#[derive(Clone, Debug, PartialEq)]
pub enum SolveAnswer {
    /// The solve ran: the geometry with its verdict.
    Solved(SketchSolution),
    /// The threads are busy; ask again.
    Busy,
}

/// What a reading of a sketch asked of the probe answered.
#[derive(Clone, Debug)]
pub enum ReadAnswer {
    /// The sketch was solved and its rows judged at the solution.
    Read(Arc<SketchReading>),
    /// The threads are busy; ask again.
    Busy,
}

/// A sketch problem solved, and the rank of its rows at the solution: its freedom, free points, redundant rows and
/// conflicts.
#[derive(Clone, Debug, PartialEq)]
pub struct SketchReading {
    /// The solve.
    pub solution: SketchSolution,
    /// The rank of the rows at the solution.
    pub diagnosis: Diagnosis,
}

/// THE READING OF A SKETCH PROBLEM on `threads`: the solve an edit lands ([`solve_sketch_on`]) and the diagnosis at its
/// solution, the parts `memo` holds the answer of not diagnosed again. The one formula behind
/// [`TrialProbe::read_sketch`].
#[must_use]
pub fn read_sketch_on(problem: &SketchProblem, threads: &ThreadBudget, memo: &mut DiagnosisMemo) -> SketchReading {
    let solution = solve_sketch_on(problem, threads);
    let diagnosis = diagnose(problem, &solution, memo);
    SketchReading { solution, diagnosis }
}

/// How many readings a memo keeps: the sketch shown and the trials of the tool in hand, each a problem of its own
/// (the dimension at the number it measures, at the number typed, the sketch with it laid by the preview). Measured: a
/// frame of the dimension tool between an ellipse and a line asked ten readings of at most three problems.
const READINGS_KEPT: usize = 8;

/// THE READINGS OF SKETCHES REMEMBERED by their problem, compared whole: a sketch of the same revision makes the same
/// problem, so the badges, the freedom and the checks of the tool in hand drawn every frame read each problem once
/// per change. Reported behaviour: one frame of a dimension between an ellipse and a line took 28.7 s, the sketch
/// solved and diagnosed afresh three times a frame for its freedom, twice for its badges and fourteen times for the
/// checks of the tool.
///
/// A problem read anew is solved by the split of its sketch kept from the reading before ([`KeptLayout`], the parts
/// a change left as they were answered from its memory, bit for bit) and diagnosed with the diagnoses of its parts
/// remembered ([`DiagnosisMemo`]): ONE MEMORY PER SKETCH, behind the readings and the solves of the checks
/// ([`SketchReadings::solve`]) alike. A sketch is told by the first point of its problem: the ids of points are the
/// document's, one sketch's own. The released program kept the diagnoses of each sketch from change to change in the
/// same way (126 ms and 99 ms a change on 70 000 segments, measured there).
///
/// Parts asked by themselves ([`ProblemOf::Parts`]) are remembered by their problem alone, in a list of their own: ten
/// ties judged a frame neither let go of the memory of their sketch nor of its reading.
#[derive(Debug, Default)]
pub struct SketchReadings {
    kept: Latest<KeptReading, READINGS_KEPT>,
    /// The readings of parts asked by themselves.
    parts: Latest<KeptReading, READINGS_KEPT>,
    /// The solves asked alone ([`SketchReadings::solve`]), each with its problem: a check asks the same problem again
    /// keystroke after keystroke, and the count of a stitch and the stitch itself ask it one after the other.
    solves: Latest<KeptSolve, READINGS_KEPT>,
    memories: Latest<SketchMemory, READINGS_KEPT>,
    /// How many problems were read anew, not found remembered ([`SketchReadings::read_anew`]).
    anew: u64,
    /// The problems of the last sketches asked ([`SketchReadings::problem`]).
    problems: crate::sketch::KeptProblem,
}

/// One problem and its solve.
#[derive(Debug)]
struct KeptSolve {
    problem: SketchProblem,
    solution: SketchSolution,
}

/// One problem and its reading.
#[derive(Debug)]
struct KeptReading {
    problem: SketchProblem,
    reading: Arc<SketchReading>,
}

/// What the readings of one sketch keep from change to change: the split of its problem with the answers of its
/// parts, and the diagnoses of its parts.
#[derive(Debug, Default)]
struct SketchMemory {
    /// The first point of the sketch's problem; `None` for a problem of no point.
    sketch: Option<PointKey>,
    layout: KeptLayout,
    diagnoses: DiagnosisMemo,
}

impl SketchReadings {
    /// The reading of `problem`: the one remembered, else read on `threads` and remembered, the oldest let go past
    /// `READINGS_KEPT`.
    pub fn read(&mut self, problem: &SketchProblem, of: ProblemOf, threads: &ThreadBudget) -> Arc<SketchReading> {
        if let Some(kept) = self.readings_of(of).iter().find(|kept| kept.problem == *problem) {
            return Arc::clone(&kept.reading);
        }
        self.anew = self.anew.saturating_add(1);
        let mut memory = self.memory_of(problem, of);
        let solution = memory.layout.solve(problem, &whole_request(threads));
        let diagnosis = diagnose(problem, &solution, &mut memory.diagnoses);
        self.remember(memory, of);
        let reading = Arc::new(SketchReading { solution, diagnosis });
        self.readings_of(of).keep(KeptReading { problem: problem.clone(), reading: Arc::clone(&reading) });
        reading
    }

    /// THE PROBLEM `sketch` PUTS TO THE SOLVER with the numbers of `evaluation`, as [`crate::sketch_problem`] builds
    /// it, bit for bit: patched from the problem asked last where the sketch allows ([`crate::sketch::KeptProblem`]).
    pub fn problem(&mut self, sketch: &SketchRec, evaluation: &Evaluation) -> SketchProblem {
        self.problems.problem(sketch, evaluation)
    }

    /// How many problems [`SketchReadings::read`] read anew, solved and diagnosed, since the readings were made: what
    /// a drag of the sketch's points costs past its own solves, every frame of it a problem of its own.
    #[must_use]
    pub fn read_anew(&self) -> u64 {
        self.anew
    }

    /// The solve of `problem` as an edit lands it ([`solve_sketch_on`]), through the memory of its sketch: what the
    /// check of a change of values and the check of a new dimension solve, each problem asked again keystroke after
    /// keystroke.
    pub fn solve(&mut self, problem: &SketchProblem, of: ProblemOf, threads: &ThreadBudget) -> SketchSolution {
        if let Some(kept) = self.readings_of(of).iter().find(|kept| kept.problem == *problem) {
            return kept.reading.solution.clone();
        }
        if let Some(kept) = self.solves.iter().find(|kept| kept.problem == *problem) {
            return kept.solution.clone();
        }
        let mut memory = self.memory_of(problem, of);
        let solution = memory.layout.solve(problem, &whole_request(threads));
        self.remember(memory, of);
        self.solves.keep(KeptSolve { problem: problem.clone(), solution: solution.clone() });
        solution
    }

    /// The readings remembered of problems of `of`.
    fn readings_of(&mut self, of: ProblemOf) -> &mut Latest<KeptReading, READINGS_KEPT> {
        match of {
            ProblemOf::Sketch => &mut self.kept,
            ProblemOf::Parts => &mut self.parts,
        }
    }

    /// The memory of the sketch of `problem`, taken out; a new one for a sketch not read before and for parts of one.
    fn memory_of(&mut self, problem: &SketchProblem, of: ProblemOf) -> SketchMemory {
        let sketch = problem.points.first().map(|p| p.key);
        let held = match of {
            ProblemOf::Sketch => self.memories.take(|m| m.sketch == sketch),
            ProblemOf::Parts => None,
        };
        held.unwrap_or_else(|| SketchMemory { sketch, ..SketchMemory::default() })
    }

    /// `memory` put back after a problem of `of`; that of parts is let go.
    fn remember(&mut self, memory: SketchMemory, of: ProblemOf) {
        match of {
            ProblemOf::Sketch => self.memories.keep(memory),
            ProblemOf::Parts => {}
        }
    }
}

/// The solve of a sketch problem as an edit lands it: every step the solve takes, no clock, sizes held, on `threads`.
/// The one way this program solves a whole sketch: the settle calls it with its budget, and the session's
/// [`TrialProbe::solve_sketch`] calls it with the program's. The answer does not depend on the threads it runs on.
#[must_use]
pub fn solve_sketch_on(problem: &SketchProblem, threads: &ThreadBudget) -> SketchSolution {
    solve(problem, &whole_request(threads))
}

/// A FRAME OF A DRAG of a sketch problem on `threads`: the part of the point of `drag` solved with the point pulled
/// softly towards the pointer ([`drag_request`]). The one way this program solves a drag: the drag of a run calls it
/// through the session's [`TrialProbe::drag_sketch`], the frame of a held gesture asks the same request of the layout
/// it keeps.
#[must_use]
pub fn drag_sketch_on(problem: &SketchProblem, drag: Drag, threads: &ThreadBudget) -> SketchSolution {
    solve(problem, &drag_request(threads, drag))
}

/// The request of a frame of a drag: the point led by the pointer, the steps of a frame, no clock, a size no
/// constraint sets left free as a position is - the request the released program solved a frame of a drag by.
#[must_use]
pub fn drag_request(threads: &ThreadBudget, drag: Drag) -> SolveRequest<'_> {
    SolveRequest {
        drag: Some(drag),
        budget: Budget { steps: Budget::FRAME_STEPS, clock: &NoDeadline },
        sizes: SizeHold::Free,
        threads,
    }
}

/// The request of the solve of a sketch as an edit lands it ([`solve_sketch_on`]): every step, no clock, sizes held.
pub(crate) fn whole_request(threads: &ThreadBudget) -> SolveRequest<'_> {
    SolveRequest {
        drag: None,
        budget: Budget { steps: Budget::WHOLE_STEPS, clock: &NoDeadline },
        sizes: SizeHold::Held,
        threads,
    }
}
