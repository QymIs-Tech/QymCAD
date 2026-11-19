//! A small builder of assembly problems and the requests the tests send.

use std::sync::OnceLock;

use qymcad_math::{Angle, Placement, Rotation3, Vec3};
use qymcad_solver::assembly::{
    Anchor, Anchoring, AsmBody, AsmProblem, AsmRequest, AsmResult, AsmSolution, BodyKey, Drive, JointKind, Limits,
    Mate, MateKey, RollKnowledge, Side, WidthMate, group_freedoms,
};
use qymcad_threads::{ThreadBudget, ThreadCount, ThreadPool};

pub(crate) fn turn(axis: Vec3, radians: f64) -> Rotation3 {
    Rotation3::about(axis.unit().unwrap(), Angle::radians(radians))
}

pub(crate) fn at(shift: Vec3) -> Placement {
    Placement::shift(shift)
}

/// A body far from where its joint wants it, and turned: the solve has work to do.
pub(crate) fn far() -> Placement {
    Placement { rotation: turn(Vec3 { x: 1.0, y: 2.0, z: 0.5 }, 1.2), shift: Vec3 { x: 120.0, y: -45.0, z: 30.0 } }
}

pub(crate) struct Assembly {
    pub(crate) problem: AsmProblem,
    next: u64,
}

impl Assembly {
    pub(crate) fn new() -> Assembly {
        Assembly { problem: AsmProblem::default(), next: 100 }
    }

    pub(crate) fn body(&mut self, pose: Placement, anchoring: Anchoring) -> BodyKey {
        self.next += 1;
        let key = BodyKey { raw: self.next };
        self.problem.bodies.push(AsmBody { key, pose, anchoring });
        key
    }

    pub(crate) fn joint(&mut self, kind: JointKind, ends: Ends) -> MateKey {
        self.joint_driven(kind, ends, Drive::default())
    }

    pub(crate) fn joint_driven(&mut self, kind: JointKind, ends: Ends, drive: Drive) -> MateKey {
        self.next += 1;
        let key = MateKey { raw: self.next };
        self.problem.mates.push(Mate {
            key,
            kind,
            first: ends.first,
            second: ends.second,
            side: Side::AsIs,
            drive,
            limits: Limits::default(),
        });
        key
    }

    pub(crate) fn width(&mut self, walls: &Walls) -> MateKey {
        self.next += 1;
        let key = MateKey { raw: self.next };
        self.problem.widths.push(WidthMate {
            key,
            first_wall: walls.first_wall,
            second_wall: walls.second_wall,
            tab: walls.tab,
        });
        key
    }
}

/// The three anchors of a width mate.
#[derive(Clone, Copy)]
pub(crate) struct Walls {
    pub(crate) first_wall: Anchor,
    pub(crate) second_wall: Anchor,
    pub(crate) tab: Anchor,
}

/// The two anchors of a joint.
#[derive(Clone, Copy)]
pub(crate) struct Ends {
    pub(crate) first: Anchor,
    pub(crate) second: Anchor,
}

pub(crate) fn anchor(body: BodyKey, local: Placement) -> Anchor {
    Anchor { body, local, roll: RollKnowledge::Known }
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

pub(crate) fn request(threads: usize) -> AsmRequest<'static> {
    AsmRequest { pull: None, threads: budget(threads) }
}

/// The placements of a solve, whatever its verdict.
pub(crate) fn poses(solution: &AsmSolution) -> Vec<Placement> {
    match solution.result() {
        AsmResult::Held { poses, .. } | AsmResult::Partly { poses, .. } => poses.to_vec(),
    }
}

/// The freedom of one body, read off the freedoms of its group; 0 for a body the problem does not have.
pub(crate) fn freedom(problem: &AsmProblem, body: BodyKey) -> u32 {
    group_freedoms(problem, body).iter().find(|f| f.body == body).map_or(0, |f| f.freedom)
}

/// Two things of one kind a check compares, either way round.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Both<T> {
    pub(crate) one: T,
    pub(crate) other: T,
}
