//! THE SOLVE DOOR: a sketch split into parts, each solved alone in stages, the answers put together in the order of
//! the parts, and the verdict compared with what was asked.

use std::borrow::Cow;
use std::sync::Arc;

use qymcad_math::Relative;
use qymcad_math::lm::{Damping, LmSettings, LmVerdict, PivotedSteps, StopWhen, TimeLeft, minimise};
use qymcad_math::{Length, PlaneAxis, Point2, tol};

use super::layout::Layout;
use super::measure::readings;
use super::memory::{Asked, LedAsked, PartAsked, PartMemory, SolveAsked};
use super::parts::{Accepted, Own, Part, accept, parts};
use super::system::{DragAt, PartCtx, Pull, Reading, System, constraint_values};
use super::{
    Budget, DistanceAxis, Drag, Fixedness, PartFailure, PartId, PartOutcome, PartReport, PointKey, PointVar, Role,
    SizeHold, SketchProblem, SketchSolution, SolveRequest, SolveVerdict, SolvedGeometry, SolverConstraint,
};
use crate::parallel::each;
use qymcad_math::lm::norm;
use qymcad_value::count32;

/// Up to this many unknowns a step of a run is solved on the dense normal matrix. A sketch part of a few shapes -
/// nearly every part there is - is solved dense; the dense matrix of 8 000 unknowns (an array of 1 000 rectangles) is
/// 512 MB and its elimination 5e11 operations a step.
const DENSE_UP_TO: usize = 200;

/// A pivot of the dense elimination under this makes the damped system singular ([`Damping::Pivoted`]).
const PIVOT: f64 = 1e-12;

/// The length of the residual vector at or under which a run stops, and at or under which a part is taken as settled
/// before its first step: one rule for both (the released loop read the sum of squares under 1e-24, the same length).
const SETTLED: f64 = 1e-12;

/// A step shorter than this share of the length of the point (all its coordinates, the fixed ones too, at least 1)
/// ends the run, taken or refused: the damping only grows from a refused one and every next step is shorter still. A
/// circle with its diameter to change took all 120 steps of a settle without the rule for a refused step, 5 with it.
const STEP_SHARE: f64 = 1e-14;

/// Below this share of the span of the sketch a run counts as having found a solution: the polish runs only then,
/// and the holds are let go only when that finds one. Relative: on a 500 mm part the residual a settle leaves is above
/// any fixed threshold, the polish never ran, and a dimension landed 2e-4 off.
const NEAR_SHARE: f64 = 1e-4;

/// Below this share of the farthest any unknown went from the start a run counts as having found a solution too: the
/// pull towards the start leaves a residual that grows with the way gone, 4e-6 of it on a rectangle of 40 x 30 made
/// 10 000 wide. By the span before the edit alone the polish never ran: a side made 3 000 came out 2 999.9933, one made
/// 10 000 was refused, and a lone segment made 10 000 turned over to the other side.
const NEAR_BY_WAY: f64 = 1e-5;

/// Below this residual nothing is left to try: no side of an axis dimension is flipped.
const SOLVED: f64 = 1e-4;

/// The steps of a polish.
const POLISH_STEPS: u32 = 40;

/// The least radius a run leaves a circle at: a radius driven to nought or below by a contradiction is lifted back to
/// a thousandth of a millimetre, below anything drawable, so the circle stays a circle and the next solve can grow it.
const LEAST_RADIUS: f64 = 0.001;

/// The most axis dimensions whose side is flipped in one solve.
const FLIPS: usize = 6;

/// A flipped start is taken only when it lowers the residual by more than this.
const FLIP_GAIN: f64 = 1e-9;

/// An axis dimension off by more than this share of the extent of the sketch (at least [`LEAST_OFF`]) is a candidate
/// for a flip. Relative: a fixed 0.05 mm never fired on a metre-sized frame.
const OFF_SHARE: f64 = 1e-4;

/// The least miss of an axis dimension that is a candidate for a flip.
const LEAST_OFF: f64 = 1e-6;

/// The size of the whole sketch, which the thresholds of a solve scale with; a part is judged by the size of the
/// whole, as it was inside it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Scale {
    /// The largest coordinate, at least 1.
    pub(crate) span: f64,
    /// The spread of all coordinates.
    pub(crate) extent: f64,
}

impl Scale {
    pub(crate) fn of(points: &[PointVar]) -> Scale {
        Scale::over(points.iter().map(|p| p.at))
    }

    /// The scale of the points given, those at no number left out as the accept leaves them out.
    pub(crate) fn over(points: impl IntoIterator<Item = Point2>) -> Scale {
        let mut span = 0.0_f64;
        let mut low = f64::INFINITY;
        let mut high = f64::NEG_INFINITY;
        for at in points.into_iter().filter(|p| p.is_finite()) {
            span = span.max(at.x.abs()).max(at.y.abs());
            low = low.min(at.x).min(at.y);
            high = high.max(at.x).max(at.y);
        }
        Scale { span: span.max(1.0), extent: if high > low { high - low } else { 0.0 } }
    }

    /// The residual at or under which a part holds: [`tol::SKETCH_RESIDUAL`], tighter on a small sketch.
    pub(crate) fn holds_below(self) -> f64 {
        tol::SKETCH_RESIDUAL.mm.min(NEAR_SHARE * self.span)
    }
}

/// What to do with a part.
#[derive(Clone, Copy)]
enum Job {
    /// Solve it, with the drag where it holds the dragged point.
    Solve { drag: Option<Drag> },
    /// Leave it: a drag solves another part.
    Leave,
}

struct Task<'a> {
    part: &'a Part,
    job: Job,
}

impl Task<'_> {
    /// WHETHER THE PART STANDS AS IT IS, answered without its layout, the threads spread over the parts that solve: a
    /// part holding no constraint and no drag, and a part a drag leaves. A sketch of 566 curves and 40 constraints is
    /// some 500 parts of one free line, each of which would be laid out and read for a residual of nothing; a frame of
    /// a drag among 10 000 lines would lay out and read every one of them.
    fn stands_free(&self) -> bool {
        match self.job {
            Job::Leave => true,
            Job::Solve { drag: Some(_) } => false,
            Job::Solve { drag: None } => self.part.constraints.is_empty(),
        }
    }

    /// WHETHER THE PART HAS NOTHING TO MOVE: every point of it fixed, no radius and no copy in it, no pointer leading
    /// it. With every point held but those a value sizes, each constraint of the others is such a part: 20 480 among
    /// 4 096 rectangles, each laid out and minimised with no unknown.
    fn stands_fixed(&self, accepted: &Accepted<'_>) -> bool {
        let fixed = |i: &usize| accepted.points.get(*i).is_some_and(|p| p.fixed == Fixedness::Fixed);
        let copy = |k: &usize| {
            accepted.constraints.get(*k).is_some_and(|c| matches!(c.constraint, SolverConstraint::Image { .. }))
        };
        matches!(self.job, Job::Solve { drag: None })
            && self.part.radii.is_empty()
            && self.part.points.iter().all(fixed)
            && !self.part.constraints.iter().any(copy)
    }
}

/// What a part came to: where its points and radii came to, its residual and its outcome.
#[derive(Clone, Debug)]
pub(crate) struct PartAnswer {
    placed: Placed,
    residual: f64,
    pub(crate) outcome: PartOutcome,
}

/// Where the points and the radii of a part came to.
#[derive(Clone, Debug)]
enum Placed {
    /// Where they stood: nothing to write back. A part left as it stands is some 500 free lines on the case example,
    /// each copying its points out to write them back where they were.
    Stands,
    /// Its points and radii in the order of the part.
    At { points: Vec<Point2>, radii: Vec<f64> },
}

/// What a solve runs on: the problem, what the accept took of it, its parts, and the keys of the points of each part
/// in the order of the part (what the report of the part names).
#[derive(Clone, Copy)]
pub(crate) struct Taken<'t> {
    pub(crate) problem: &'t SketchProblem,
    pub(crate) accepted: &'t Accepted<'t>,
    pub(crate) parts: &'t [Part],
    pub(crate) keys: &'t [Arc<[PointKey]>],
}

/// THE SKETCH SOLVE DOOR. Splits the sketch into parts, solves each part alone (a drag only the part of the dragged
/// point), and returns the geometry with the verdict. The same request gives the same bits on any number of threads.
#[must_use]
pub fn solve(problem: &SketchProblem, request: &SolveRequest<'_>) -> SketchSolution {
    split_solved(problem, request, Sizing { size: Size::Own, memory: None }).solution
}

/// The size a problem split and solved is judged by.
#[derive(Clone, Copy)]
pub(crate) enum Size {
    /// The size of the problem itself.
    Own,
    /// The size of the whole sketch the problem was taken out of.
    Whole(Scale),
}

/// How a problem is split and solved: the size it is judged by, and the remembered answers of the parts.
pub(crate) struct Sizing<'m> {
    pub(crate) size: Size,
    pub(crate) memory: Option<&'m mut PartMemory>,
}

/// A problem split and solved: what the accept took of it, its parts and the solution.
pub(crate) struct SplitSolved<'p> {
    pub(crate) accepted: Accepted<'p>,
    pub(crate) parts: Vec<Part>,
    pub(crate) solution: SketchSolution,
}

/// THE PROBLEM ACCEPTED, SPLIT AND SOLVED as [`solve`] solves it, judged by the size `sizing` gives: of the problem,
/// or of the whole sketch a part of it was taken out of - what the parts a step touched are solved by.
pub(crate) fn split_solved<'p>(
    problem: &'p SketchProblem,
    request: &SolveRequest<'_>,
    sizing: Sizing<'_>,
) -> SplitSolved<'p> {
    let accepted = accept(problem);
    let parts = parts(&accepted);
    let keys = part_keys(&accepted, &parts);
    let scale = match sizing.size {
        Size::Own => Scale::of(&accepted.points),
        Size::Whole(scale) => scale,
    };
    let taken = Taken { problem, accepted: &accepted, parts: &parts, keys: &keys };
    let solution = solve_split(taken, request, Split { scale, memory: sizing.memory });
    SplitSolved { accepted, parts, solution }
}

/// How [`solve_split`] solves: the size of the sketch its thresholds scale with, and the remembered answers of a kept
/// split.
pub(crate) struct Split<'m> {
    /// The size of the whole sketch: of the problem, or of the sketch a part of it was taken from.
    pub(crate) scale: Scale,
    /// The answers of the parts of a kept split.
    pub(crate) memory: Option<&'m mut PartMemory>,
}

/// The keys of the points of every part, in the order of the part.
pub(crate) fn part_keys(accepted: &Accepted<'_>, parts: &[Part]) -> Vec<Arc<[PointKey]>> {
    parts
        .iter()
        .map(|part| part.points.iter().filter_map(|i| accepted.points.get(*i)).map(|p| p.key).collect())
        .collect()
}

/// How the answer of a part is come to.
#[derive(Clone, Copy)]
enum Way<'m> {
    /// As it stands: no constraint and no drag.
    Free,
    /// As it stands, its residual read there: nothing of it can move.
    Fixed,
    /// Remembered by a kept split, from what the part and the solve hold now.
    Kept(&'m PartAnswer),
    /// Worked out.
    Work,
}

/// The solve of what the accept took of a problem, split into parts: the rest of [`solve`], and what a kept layout
/// ([`super::KeptLayout`]) solves its split by, with the answers of its parts remembered in `memory`.
pub(crate) fn solve_split(taken: Taken<'_>, request: &SolveRequest<'_>, split: Split<'_>) -> SketchSolution {
    let Taken { problem, accepted, parts, .. } = taken;
    let Split { scale, memory } = split;
    let holds =
        |part: &Part, key: PointKey| part.points.iter().any(|i| accepted.points.get(*i).is_some_and(|p| p.key == key));
    let dragged = request.drag.and_then(|drag| parts.iter().position(|part| holds(part, drag.point)));
    // a fixed point the pointer leads stays where it is: the drag of it moves nothing, as the released solver held it
    let led =
        request.drag.filter(|drag| !problem.points.iter().any(|p| p.key == drag.point && p.fixed == Fixedness::Fixed));
    let tasks: Vec<Task<'_>> = parts
        .iter()
        .enumerate()
        .map(|(k, part)| {
            let job = match dragged {
                Some(d) if d == k => Job::Solve { drag: led },
                Some(_) => Job::Leave,
                None => Job::Solve { drag: None },
            };
            Task { part, job }
        })
        .collect();
    let asking = |place: usize| {
        tasks.get(place).map(|task| PartAsked { part: task.part, accepted, asked: asked_of(task.job, request, scale) })
    };
    let ways = ways_of(&tasks, taken, request, memory.as_deref().map(|memory| Remembered { memory, scale }));
    let solving: Vec<&Task<'_>> =
        tasks.iter().zip(&ways).filter(|(_, way)| matches!(way, Way::Work)).map(|(task, _)| task).collect();
    let posed: usize = solving.iter().map(|task| task.part.points.len()).sum();
    qymcad_math::work::did(qymcad_math::work::WorkKind::PointPosed, posed);
    qymcad_math::work::did(qymcad_math::work::WorkKind::PartWorked, solving.len());
    let mut solved = each(&solving, request.threads, |task| answer(accepted, task, request, scale)).into_iter();
    let answers: Vec<Option<Cow<'_, PartAnswer>>> = tasks
        .iter()
        .zip(&ways)
        .map(|(task, way)| match way {
            Way::Free => Some(Cow::Owned(as_it_stands(task, request))),
            Way::Fixed => Some(Cow::Owned(read_fixed(&task.part.own(accepted), scale))),
            Way::Kept(answer) => Some(Cow::Borrowed(*answer)),
            Way::Work => solved.next().flatten().map(Cow::Owned),
        })
        .collect();
    let solution = gather(taken, &tasks, &answers);
    let worked: Vec<Worked> = answers
        .into_iter()
        .zip(&ways)
        .enumerate()
        .filter_map(|(place, (answer, way))| match (answer, way) {
            (Some(Cow::Owned(answer)), Way::Work) => Some(Worked { place, answer }),
            _ => None,
        })
        .collect();
    if let Some(memory) = memory {
        for Worked { place, answer } in worked {
            if let Some(asked) = asking(place) {
                memory.remember(asked, answer);
            }
        }
    }
    solution
}

/// What a kept split remembers of its parts, and the scale they are asked at.
#[derive(Clone, Copy)]
struct Remembered<'m> {
    memory: &'m PartMemory,
    scale: Scale,
}

/// How the answer of each of `tasks` is come to.
fn ways_of<'m>(
    tasks: &[Task<'_>],
    taken: Taken<'_>,
    request: &SolveRequest<'_>,
    remembered: Option<Remembered<'m>>,
) -> Vec<Way<'m>> {
    let accepted = taken.accepted;
    // a remembered answer of a solve is taken only while the clock is not out: else the part is not begun
    let open = |task: &Task<'_>| match task.job {
        Job::Leave => true,
        Job::Solve { .. } => request.budget.clock.left() != TimeLeft::Out,
    };
    let known = |task: &Task<'_>| {
        let Remembered { memory, scale } = remembered.filter(|_| open(task))?;
        memory.answer(PartAsked { part: task.part, accepted, asked: asked_of(task.job, request, scale) })
    };
    let way = |task: &Task<'_>| {
        if task.stands_free() {
            Way::Free
        } else if open(task) && task.stands_fixed(accepted) {
            Way::Fixed
        } else {
            known(task).map_or(Way::Work, Way::Kept)
        }
    };
    tasks.iter().map(way).collect()
}

/// An answer worked out in a solve, and the place of its part.
struct Worked {
    place: usize,
    answer: PartAnswer,
}

/// What the solve asks of a part with the job `job`, besides the part.
fn asked_of(job: Job, request: &SolveRequest<'_>, scale: Scale) -> Asked {
    match job {
        Job::Leave => Asked::Leave,
        Job::Solve { drag } => Asked::Solve(SolveAsked {
            led: drag.map(|led| LedAsked { point: led.point, to: led.to }),
            steps: request.budget.steps,
            sizes: request.sizes,
            scale,
        }),
    }
}

/// The answer of a part that holds no constraint and no drag: as it stands, of no residual - what [`answer`] gives it
/// through [`left`].
fn as_it_stands(task: &Task<'_>, request: &SolveRequest<'_>) -> PartAnswer {
    let outcome = match task.job {
        Job::Leave => PartOutcome::Untouched,
        Job::Solve { .. } if request.budget.clock.left() == TimeLeft::Out => PartOutcome::NotBegun,
        Job::Solve { .. } => PartOutcome::Solved,
    };
    PartAnswer { placed: Placed::Stands, residual: 0.0, outcome }
}

fn answer(accepted: &Accepted<'_>, task: &Task<'_>, request: &SolveRequest<'_>, scale: Scale) -> PartAnswer {
    let own = task.part.own(accepted);
    match task.job {
        Job::Leave => left(&own, PartOutcome::Untouched),
        Job::Solve { drag } => {
            if request.budget.clock.left() == TimeLeft::Out {
                return left(&own, PartOutcome::NotBegun);
            }
            solve_own(&own, drag, request, scale)
        }
    }
}

/// The answer of a part with nothing to move: as it stands, solved where its constraints hold there - what
/// [`solve_own`] ends at with no unknown.
fn read_fixed(own: &Own<'_>, scale: Scale) -> PartAnswer {
    let read = left(own, PartOutcome::Solved);
    let outcome = if !read.residual.is_finite() {
        PartOutcome::Failed { failure: PartFailure::NotFinite }
    } else if read.residual <= scale.holds_below() {
        PartOutcome::Solved
    } else {
        PartOutcome::NotSolved
    };
    PartAnswer { outcome, ..read }
}

/// The context of a part: its layout, the constraints that hold, the drag.
fn context<'p>(own: &'p Own<'p>, layout: &'p Layout, drag: Option<Drag>, sizes: SizeHold) -> PartCtx<'p> {
    // an image row the layout reads its copy through holds by construction: no row of the solve
    let constraints = own
        .constraints
        .iter()
        .filter(|k| k.role != Role::Reference && !layout.reads(&k.constraint))
        .map(|k| &k.constraint)
        .collect::<Vec<_>>();
    let drag =
        drag.and_then(|led| layout.columns(led.point).map(|columns| DragAt { point: led.point, columns, to: led.to }));
    PartCtx { layout, constraints, drag, sizes }
}

/// A part left as it stands, with its residual there.
fn left(own: &Own<'_>, outcome: PartOutcome) -> PartAnswer {
    let laid = Layout::of(&own.points, &own.radii);
    let ctx = context(own, &laid.layout, None, SizeHold::Free);
    let residual = norm(&constraint_values(&ctx, Reading { at: &laid.start, start: &laid.start }));
    PartAnswer { placed: Placed::Stands, residual, outcome }
}

fn solve_own(own: &Own<'_>, drag: Option<Drag>, request: &SolveRequest<'_>, scale: Scale) -> PartAnswer {
    // the copies of a pattern read through their source: an array of copies is solved as its source is, a grid of 400
    // squares by the columns of one square and not by 4 000 of its own
    let ties = super::layout::image_ties(own.constraints.iter().copied(), drag.map(|led| led.point));
    let laid = Layout::condensed(&own.points, &own.radii, &ties);
    let ctx = context(own, &laid.layout, drag, request.sizes);
    if ctx.constraints.is_empty() && ctx.drag.is_none() && laid.layout.reads_none() {
        return left(own, PartOutcome::Solved);
    }
    let stages = Stages { ctx: &ctx, budget: request.budget, scale };
    let ran = stages.all(&laid.start);
    let finite = ran.residual.is_finite() && ran.x.iter().all(|v| v.is_finite());
    if !finite {
        return left(own, PartOutcome::Failed { failure: PartFailure::NotFinite });
    }
    let radii: Vec<f64> = own
        .radii
        .iter()
        .map(|r| laid.layout.radius_column(r.centre).and_then(|c| ran.x.get(c).copied()))
        .map(|v| v.unwrap_or(0.0))
        .collect();
    if radii.iter().any(|r| *r <= 0.0) {
        return left(own, PartOutcome::Failed { failure: PartFailure::RadiusNotPositive });
    }
    // read through the layout: a free point at its columns, a copy where its map takes its source, a fixed one as it is
    let now = super::layout::Now { layout: &laid.layout, x: &ran.x };
    let points = own.points.iter().map(|p| now.point(p.key).unwrap_or(p.at)).collect();
    let outcome = if ran.cut {
        PartOutcome::Cut
    } else if ran.residual <= scale.holds_below() {
        PartOutcome::Solved
    } else {
        PartOutcome::NotSolved
    };
    PartAnswer { placed: Placed::At { points, radii }, residual: ran.residual, outcome }
}

/// The end of a run: the unknowns, the residual of the constraints there, and whether the clock cut it.
#[derive(Clone)]
struct Ran {
    x: Vec<f64>,
    residual: f64,
    cut: bool,
}

/// The stages of the solve of one part.
struct Stages<'s> {
    ctx: &'s PartCtx<'s>,
    budget: Budget<'s>,
    scale: Scale,
}

impl Stages<'_> {
    fn run(&self, from: &[f64], pull: Pull, steps: u32) -> Ran {
        let pull = pull.over(self.ctx.layout.unknowns());
        let system = System::new(self.ctx, from, pull);
        let pivoted = PivotedSteps {
            start: pull.damping,
            dense_up_to: DENSE_UP_TO,
            pivot: PIVOT,
            held_squares: self.ctx.layout.fixed_squares(),
        };
        let settings = LmSettings {
            steps: steps.max(1),
            damping: Damping::Pivoted(pivoted),
            stop: StopWhen { residual: SETTLED, step: Relative::of(STEP_SHARE), gain: 0.0 },
        };
        let done = minimise(&system, from, &settings, self.budget.clock);
        match done.verdict {
            LmVerdict::NotFinite | LmVerdict::Mismatched { .. } => {
                Ran { x: from.to_vec(), residual: f64::INFINITY, cut: false }
            }
            LmVerdict::Converged | LmVerdict::StepsSpent | LmVerdict::OutOfTime => {
                // The residual is read where the run ended, before a radius is lifted back above nought: the next run
                // and the answer start from the lifted radius, as a circle never has a radius of nought or below.
                let residual = norm(&constraint_values(self.ctx, Reading { at: &done.at, start: from }));
                let mut x = done.at;
                for column in self.ctx.layout.radius_columns() {
                    if let Some(slot) = x.get_mut(column) {
                        *slot = slot.max(LEAST_RADIUS);
                    }
                }
                Ran { x, residual, cut: done.verdict == LmVerdict::OutOfTime }
            }
        }
    }

    /// Settle; retry without the holds where they fought a dimension; polish a solution; flip the side of violated
    /// axis dimensions. A stage cut by the clock ends the solve with the best reached.
    fn all(&self, start: &[f64]) -> Ran {
        if let Some(settled) = self.settled(start) {
            return settled;
        }
        let steps = self.budget.steps;
        let mut best = self.run(start, Pull::SETTLE, steps);
        if best.cut {
            return best;
        }
        if self.ctx.drag.is_none() && !self.found(start, &best) && self.holds_something() {
            let trial = self.run(&best.x, Pull::RELEASED, steps);
            if trial.cut {
                return Ran { cut: true, ..best };
            }
            if self.found(start, &trial) {
                best = trial;
            }
        }
        if self.found(start, &best) {
            // The polish is taken whatever it reaches: it starts on a solution and every step it takes lowers the
            // cost, so it never ends farther from one; the residual kept is the lower of the two.
            let polish = self.run(&best.x, Pull::POLISH, POLISH_STEPS);
            best = Ran { residual: polish.residual.min(best.residual), ..polish };
            if best.cut {
                return best;
            }
        }
        if self.ctx.drag.is_some() || best.residual <= SOLVED {
            return best;
        }
        for flip in self.flips(&best.x) {
            let mut flipped = best.x.clone();
            if let Some(slot) = flipped.get_mut(flip.column) {
                *slot = 2.0 * flip.about - *slot;
            }
            let trial = self.run(&flipped, Pull::SETTLE, steps);
            if trial.cut {
                return Ran { cut: true, ..best };
            }
            if trial.residual < best.residual - FLIP_GAIN {
                best = trial;
                if best.residual <= SOLVED {
                    break;
                }
            }
        }
        best
    }

    /// Whether `ran`, set out from `start`, found a solution, but for what the pull towards the start keeps it off by.
    fn found(&self, start: &[f64], ran: &Ran) -> bool {
        let way = start.iter().zip(&ran.x).map(|(from, to)| (to - from).abs()).fold(0.0, f64::max);
        ran.residual < (NEAR_SHARE * self.scale.span).max(NEAR_BY_WAY * way)
    }

    /// A PART THAT HOLDS ALREADY, as every stage would leave it: where its rows square to less than the settle stops at
    /// and no radius is to be lifted, the settle stops before its first step and so does the polish after it, and the
    /// part comes out as it stands with the residual read there. Not asked under a drag (its row pulls the point) nor
    /// on a clock that is out (the run is cut). Every part of a sketch is solved again after every edit of it: the
    /// settle after the solve of a frame of a drag solves the whole sketch once more, every part of it settled already,
    /// and each part built its system and its Jacobian only to stop before the first step.
    fn settled(&self, start: &[f64]) -> Option<Ran> {
        if self.ctx.drag.is_some() || self.budget.clock.left() == TimeLeft::Out {
            return None;
        }
        if self.ctx.layout.radius_columns().any(|c| start.get(c).is_none_or(|r| *r < LEAST_RADIUS)) {
            return None;
        }
        let values = constraint_values(self.ctx, Reading { at: start, start });
        let residual = norm(&values);
        if residual.is_nan() || residual > SETTLED {
            return None;
        }
        Some(Ran { x: start.to_vec(), residual, cut: false })
    }

    /// Whether a run holds anything softly that may fight a dimension: arms of angle dimensions, or circle sizes.
    fn holds_something(&self) -> bool {
        let angles = self
            .ctx
            .constraints
            .iter()
            .any(|c| matches!(c, SolverConstraint::Angle { .. } | SolverConstraint::AngleLines { .. }));
        let sizes = self.ctx.sizes == SizeHold::Held && self.ctx.layout.radius_columns().next().is_some();
        angles || sizes
    }

    /// The axis dimensions the geometry at `x` misses, as flips of their free point to the other side of the other:
    /// the residual `|delta| - d` has a barrier at zero a local method never crosses. Whichever point of the two is
    /// free is flipped.
    fn flips(&self, x: &[f64]) -> Vec<Flip> {
        let layout = self.ctx.layout;
        let now = super::layout::Now { layout, x };
        let off = (self.scale.extent * OFF_SHARE).max(LEAST_OFF);
        let mut out = Vec::new();
        for constraint in &self.ctx.constraints {
            let SolverConstraint::Distance { between, along, value } = constraint else { continue };
            let axis = match along {
                DistanceAxis::AlongX => PlaneAxis::X,
                DistanceAxis::AlongY => PlaneAxis::Y,
                DistanceAxis::Direct => continue,
            };
            let (Some(a), Some(b)) = (now.point(between.from), now.point(between.to)) else { continue };
            if ((axis.of(a) - axis.of(b)).abs() - value.mm).abs() <= off {
                continue;
            }
            let flip = match (layout.columns(between.to), layout.columns(between.from)) {
                (Some(c), _) => Flip { column: column(axis, c), about: axis.of(a) },
                (None, Some(c)) => Flip { column: column(axis, c), about: axis.of(b) },
                (None, None) => continue,
            };
            out.push(flip);
            if out.len() >= FLIPS {
                break;
            }
        }
        out
    }
}

/// The column of the coordinate along `axis`.
fn column(axis: PlaneAxis, columns: super::layout::Columns) -> usize {
    match axis {
        PlaneAxis::X => columns.x,
        PlaneAxis::Y => columns.y,
    }
}

/// One coordinate mirrored about a value.
struct Flip {
    column: usize,
    about: f64,
}

/// The answers of the parts put together into the solution and its verdict.
fn gather(taken: Taken<'_>, tasks: &[Task<'_>], answers: &[Option<Cow<'_, PartAnswer>>]) -> SketchSolution {
    let Taken { problem, accepted, keys, .. } = taken;
    let mut points: Vec<Point2> = problem.points.iter().map(|p| p.at).collect();
    let mut radii: Vec<Length> = problem.radii.iter().map(|r| r.value).collect();
    let mut reports = Vec::with_capacity(tasks.len());
    for (place, (task, answer)) in tasks.iter().zip(answers).enumerate() {
        let unwound;
        let answer: &PartAnswer = if let Some(answer) = answer {
            answer
        } else {
            unwound = left(&task.part.own(accepted), PartOutcome::Failed { failure: PartFailure::Unwound });
            &unwound
        };
        if let Placed::At { points: came, radii: sizes } = &answer.placed {
            for (i, at) in task.part.points.iter().zip(came) {
                if let Some(slot) = accepted.point_places.get(*i).and_then(|place| points.get_mut(*place)) {
                    *slot = *at;
                }
            }
            for (j, value) in task.part.radii.iter().zip(sizes) {
                if let Some(slot) = accepted.radius_places.get(*j).and_then(|place| radii.get_mut(*place)) {
                    *slot = Length::mm(*value);
                }
            }
        }
        // every part holds a point: a free point, the centre of its radius, or a point its constraint names
        // named by its first free point: a fixed point it reads may be read by other parts too
        if let Some(keys) = keys.get(place)
            && let Some(first) = task.part.first_free(accepted).or_else(|| keys.first().copied())
        {
            let id = PartId { first };
            let points = Arc::clone(keys);
            let residual = answer.outcome.reads_residual().then_some(answer.residual);
            reports.push(PartReport { id, points, residual, outcome: answer.outcome });
        }
    }
    let verdict = verdict_of(&reports);
    let moved: Vec<PointVar> = accepted
        .points
        .iter()
        .zip(&accepted.point_places)
        .map(|(p, place)| PointVar { at: points.get(*place).copied().unwrap_or(p.at), fixed: Fixedness::Fixed, ..*p })
        .collect();
    let moved_radii: Vec<super::RadiusVar> = accepted
        .radii
        .iter()
        .zip(&accepted.radius_places)
        .map(|(r, place)| super::RadiusVar { value: radii.get(*place).copied().unwrap_or(r.value), ..*r })
        .collect();
    let readings = readings(&moved, &moved_radii, &accepted.constraints);
    SketchSolution {
        geometry: SolvedGeometry { points, radii, readings },
        verdict,
        parts: reports,
        refusals: accepted.refusals.clone(),
    }
}

pub(crate) fn verdict_of(reports: &[PartReport]) -> SolveVerdict {
    let failed = reports.iter().find_map(|r| match r.outcome {
        PartOutcome::Failed { failure } => Some(SolveVerdict::PartFailed { part: r.id, failure }),
        PartOutcome::Solved
        | PartOutcome::NotSolved
        | PartOutcome::Cut
        | PartOutcome::NotBegun
        | PartOutcome::Untouched => None,
    });
    if let Some(failed) = failed {
        return failed;
    }
    let parts_left = reports.iter().filter(|r| matches!(r.outcome, PartOutcome::Cut | PartOutcome::NotBegun)).count();
    if parts_left > 0 {
        return SolveVerdict::OutOfTime { parts_left: count32(parts_left) };
    }
    let unsolved = reports.iter().any(|r| match r.outcome {
        PartOutcome::NotSolved => true,
        PartOutcome::Solved
        | PartOutcome::Untouched
        | PartOutcome::Cut
        | PartOutcome::NotBegun
        | PartOutcome::Failed { .. } => false,
    });
    if unsolved {
        let residual = reports.iter().filter_map(|r| r.residual).map(|r| r * r).sum::<f64>().sqrt();
        SolveVerdict::NotSolved { residual }
    } else {
        SolveVerdict::Solved
    }
}
