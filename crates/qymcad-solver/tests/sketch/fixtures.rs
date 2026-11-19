//! A small builder of sketch problems, the placements every case is tried under, and the requests the tests send.

use std::sync::OnceLock;

use qymcad_math::lm::NoDeadline;
use qymcad_math::{Length, Point2};
use qymcad_solver::sketch::{
    Budget, ConstraintKey, Fixedness, KeyedConstraint, PointKey, PointVar, RadiusVar, Role, SizeHold, SketchProblem,
    SketchResult, SketchSolution, SolveRequest, SolvedGeometry, SolverConstraint,
};
use qymcad_threads::{ThreadBudget, ThreadCount, ThreadPool};

/// The clock of every whole solve of the tests.
pub(crate) static NEVER: NoDeadline = NoDeadline;

/// Where a case is drawn: every coordinate scaled by `scale`, then shifted by `shift` along both axes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Place {
    pub(crate) name: &'static str,
    pub(crate) scale: f64,
    pub(crate) shift: f64,
}

impl Place {
    pub(crate) fn at(self, p: Point2) -> Point2 {
        Point2 { x: p.x * self.scale + self.shift, y: p.y * self.scale + self.shift }
    }

    pub(crate) fn length(self, mm: f64) -> Length {
        Length::mm(mm * self.scale)
    }
}

/// The placements of the matrix: as drawn, a thousand times smaller and larger, and a hundred metres away.
pub(crate) const PLACES: [Place; 4] = [
    Place { name: "plain", scale: 1.0, shift: 0.0 },
    Place { name: "scaled 1e-3", scale: 1e-3, shift: 0.0 },
    Place { name: "scaled 1e3", scale: 1e3, shift: 0.0 },
    Place { name: "shifted 1e5", scale: 1.0, shift: 1e5 },
];

/// A sketch problem being built.
pub(crate) struct Sketch {
    pub(crate) problem: SketchProblem,
    pub(crate) place: Place,
    next: u64,
}

impl Sketch {
    pub(crate) fn new(place: Place) -> Sketch {
        Sketch { problem: SketchProblem::default(), place, next: 1 }
    }

    fn key(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    fn point(&mut self, p: Point2, fixed: Fixedness) -> PointKey {
        let key = PointKey { raw: self.key() };
        self.problem.points.push(PointVar { key, at: self.place.at(p), fixed });
        key
    }

    pub(crate) fn free(&mut self, p: Point2) -> PointKey {
        self.point(p, Fixedness::Free)
    }

    pub(crate) fn fixed(&mut self, p: Point2) -> PointKey {
        self.point(p, Fixedness::Fixed)
    }

    pub(crate) fn radius(&mut self, centre: PointKey, mm: f64) {
        let value = self.place.length(mm);
        self.problem.radii.push(RadiusVar { centre, value });
    }

    pub(crate) fn hold(&mut self, constraint: SolverConstraint) -> ConstraintKey {
        self.with_role(constraint, Role::Driving)
    }

    pub(crate) fn with_role(&mut self, constraint: SolverConstraint, role: Role) -> ConstraintKey {
        let key = ConstraintKey { raw: self.key() };
        self.problem.constraints.push(KeyedConstraint { key, constraint, role });
        key
    }

    pub(crate) fn length(&self, mm: f64) -> Length {
        self.place.length(mm)
    }
}

/// The most threads a test asks a solve to spread over.
const MOST_THREADS: usize = 8;

/// A pool kept for the whole test run, and its budget.
struct Kept {
    _pool: ThreadPool,
    budget: ThreadBudget,
}

/// One pool per thread count a test asks for, started at the first ask and kept to the end of the run, so a request
/// can borrow its budget for `'static`.
static KEPT: [OnceLock<Kept>; MOST_THREADS + 1] = [const { OnceLock::new() }; MOST_THREADS + 1];

/// The budget of `threads` threads, at most [`MOST_THREADS`].
pub(crate) fn budget(threads: usize) -> &'static ThreadBudget {
    let kept = KEPT[threads].get_or_init(|| {
        let pool = ThreadPool::start(ThreadCount::new(threads)).unwrap();
        Kept { budget: pool.budget(), _pool: pool }
    });
    &kept.budget
}

/// A whole solve on `threads` threads: every step, no clock, sizes held.
pub(crate) fn whole(threads: usize) -> SolveRequest<'static> {
    SolveRequest {
        drag: None,
        budget: Budget { steps: Budget::WHOLE_STEPS, clock: &NEVER },
        sizes: SizeHold::Held,
        threads: budget(threads),
    }
}

/// The geometry of a solution, whatever its verdict.
pub(crate) fn answered(solution: &SketchSolution) -> &SolvedGeometry {
    match solution.result() {
        SketchResult::Solved { geometry } | SketchResult::Unsolved { best: geometry, .. } => geometry,
    }
}

/// The problem with every point moved to where the solution put it.
pub(crate) fn moved_to(problem: &SketchProblem, points: &[Point2], radii: &[Length]) -> SketchProblem {
    let mut out = problem.clone();
    for (p, at) in out.points.iter_mut().zip(points) {
        p.at = *at;
    }
    for (r, value) in out.radii.iter_mut().zip(radii) {
        r.value = *value;
    }
    out
}

/// Two things of one kind a check compares, either way round.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Both<T> {
    pub(crate) one: T,
    pub(crate) other: T,
}
