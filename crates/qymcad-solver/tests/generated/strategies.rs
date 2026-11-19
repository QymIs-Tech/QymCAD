//! The generators of the solvers' inputs: sketches made of independent pieces of known freedom, and assemblies made
//! of chains of joints from one grounded body; the pools the solves spread over.

use std::sync::OnceLock;

use proptest::prelude::*;
use proptest::test_runner::Config;
use qymcad_math::lm::NoDeadline;
use qymcad_math::{Angle, Length, Placement, Point2, Rotation3, Vec3};
use qymcad_solver::assembly::{
    Anchor, Anchoring, AsmBody, AsmProblem, AsmRequest, BodyKey, Drive, JointKind, Limits, Mate, MateKey,
    RollKnowledge, Side,
};
use qymcad_solver::sketch::{
    Budget, ConstraintKey, DistanceAxis, Fixedness, KeyedConstraint, LineKeys, PointKey, PointVar, RadiusVar, Role,
    SizeHold, SketchProblem, SolveRequest, SolverConstraint,
};
use qymcad_threads::{ThreadBudget, ThreadCount, ThreadPool};

/// The cases a property draws: the run's `PROPTEST_CASES` when it is set, else `usual`, a count that keeps the
/// suite of this crate within its budget.
pub(crate) fn config(usual: u32) -> Config {
    let cases = std::env::var("PROPTEST_CASES").ok().and_then(|text| text.parse().ok()).unwrap_or(usual);
    Config { cases, ..Config::default() }
}

/// The clock of every whole solve.
static NEVER: NoDeadline = NoDeadline;

/// The most threads a solve is asked to spread over.
const MOST_THREADS: usize = 4;

/// A pool kept for the whole run, and its budget.
struct Kept {
    _pool: ThreadPool,
    budget: ThreadBudget,
}

/// One pool per thread count, started at the first ask and kept to the end of the run, so a request can borrow its
/// budget for `'static`.
static KEPT: [OnceLock<Kept>; MOST_THREADS + 1] = [const { OnceLock::new() }; MOST_THREADS + 1];

/// The budget of `threads` threads.
pub(crate) fn budget(threads: usize) -> &'static ThreadBudget {
    let kept = KEPT[threads].get_or_init(|| {
        let pool = ThreadPool::start(ThreadCount::new(threads)).unwrap();
        Kept { budget: pool.budget(), _pool: pool }
    });
    &kept.budget
}

/// A whole sketch solve on `threads` threads: every step, no clock, sizes held.
pub(crate) fn whole(threads: usize) -> SolveRequest<'static> {
    SolveRequest {
        drag: None,
        budget: Budget { steps: Budget::WHOLE_STEPS, clock: &NEVER },
        sizes: SizeHold::Held,
        threads: budget(threads),
    }
}

/// An assembly solve on `threads` threads.
pub(crate) fn asm_request(threads: usize) -> AsmRequest<'static> {
    AsmRequest { pull: None, threads: budget(threads) }
}

/// The shape of a piece of a sketch, with its sizes as shares of the piece's scale.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Shape {
    /// A level rectangle of a width and a height: two freedoms left, the shift.
    Rectangle { width: f64, height: f64 },
    /// A triangle by its three sides (two sides and the angle between them as drawn): three freedoms left.
    Triangle { first: f64, second: f64, turn: f64 },
    /// A circle of a radius: two freedoms left.
    Circle { radius: f64 },
    /// An arc of a radius over an angle at its centre, its ends held on its circle: three freedoms left.
    Arc { radius: f64, sweep: f64 },
    /// A line of a length touching a circle of a radius: four freedoms left.
    Touching { radius: f64, length: f64 },
}

impl Shape {
    /// The freedom the piece leaves once its constraints hold.
    pub(crate) fn freedom(self) -> u32 {
        match self {
            Shape::Rectangle { .. } | Shape::Circle { .. } => 2,
            Shape::Triangle { .. } | Shape::Arc { .. } => 3,
            Shape::Touching { .. } => 4,
        }
    }
}

/// How a piece starts before the solve.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Start {
    /// Every point set off from its answer by up to this share of the scale.
    Near(f64),
    /// Every point within a nanometre-share of the middle: a degenerate start.
    Collapsed,
}

/// A piece of a sketch: its shape, its scale (mm), where its middle stands, how it starts and the offsets of its
/// points from their answers, in shares of the scale.
#[derive(Clone, Debug)]
pub(crate) struct Piece {
    pub(crate) shape: Shape,
    pub(crate) scale: f64,
    pub(crate) middle: Point2,
    pub(crate) start: Start,
    pub(crate) jitter: Vec<Point2>,
}

/// A sketch of independent pieces.
#[derive(Clone, Debug)]
pub(crate) struct Draft {
    pub(crate) pieces: Vec<Piece>,
}

impl Draft {
    /// The freedom the whole sketch leaves.
    pub(crate) fn freedom(&self) -> u32 {
        self.pieces.iter().map(|piece| piece.shape.freedom()).sum()
    }
}

/// A sketch problem built from a draft: the problem, the points of each piece, and the half-size of the square of
/// two fixed corners that set the scale every solve of it, whole or by a piece, is judged at.
#[derive(Clone, Debug)]
pub(crate) struct Built {
    pub(crate) problem: SketchProblem,
    pub(crate) pieces: Vec<Vec<PointKey>>,
    pub(crate) span: f64,
}

/// A builder of a sketch problem.
struct Builder {
    problem: SketchProblem,
    next: u64,
}

impl Builder {
    fn key(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    fn point(&mut self, at: Point2) -> PointKey {
        let key = PointKey { raw: self.key() };
        self.problem.points.push(PointVar { key, at, fixed: Fixedness::Free });
        key
    }

    fn hold(&mut self, constraint: SolverConstraint, role: Role) {
        let key = ConstraintKey { raw: self.key() };
        self.problem.constraints.push(KeyedConstraint { key, constraint, role });
    }

    fn distance(&mut self, between: LineKeys, mm: f64) {
        self.hold(
            SolverConstraint::Distance { between, along: DistanceAxis::Direct, value: Length::mm(mm) },
            Role::Driving,
        );
    }
}

/// The answer of a piece's points, before its start is set off: corners of its shape about the origin, in mm.
fn answer(shape: Shape, scale: f64) -> Vec<Point2> {
    let p = |x: f64, y: f64| Point2 { x: x * scale, y: y * scale };
    match shape {
        Shape::Rectangle { width, height } => vec![p(0.0, 0.0), p(width, 0.0), p(width, height), p(0.0, height)],
        Shape::Triangle { first, second, turn } => {
            vec![p(0.0, 0.0), p(first, 0.0), p(second * turn.cos(), second * turn.sin())]
        }
        Shape::Circle { .. } => vec![p(0.0, 0.0)],
        Shape::Arc { radius, sweep } => {
            vec![p(0.0, 0.0), p(radius, 0.0), p(radius * sweep.cos(), radius * sweep.sin())]
        }
        Shape::Touching { radius, length } => vec![p(-length / 2.0, radius), p(length / 2.0, radius), p(0.0, 0.0)],
    }
}

/// Where a piece's points start.
fn starts(piece: &Piece) -> Vec<Point2> {
    answer(piece.shape, piece.scale)
        .iter()
        .zip(&piece.jitter)
        .map(|(at, off)| match piece.start {
            Start::Near(share) => Point2 {
                x: piece.middle.x + at.x + off.x * share * piece.scale,
                y: piece.middle.y + at.y + off.y * share * piece.scale,
            },
            Start::Collapsed => Point2 {
                x: piece.middle.x + off.x * 1e-9 * piece.scale,
                y: piece.middle.y + off.y * 1e-9 * piece.scale,
            },
        })
        .collect()
}

/// Lays the points and constraints of a piece; its points.
fn lay(builder: &mut Builder, piece: &Piece) -> Vec<PointKey> {
    let at = starts(piece);
    let keys: Vec<PointKey> = at.iter().map(|point| builder.point(*point)).collect();
    let line = |from: usize, to: usize| LineKeys { from: keys[from], to: keys[to] };
    let s = piece.scale;
    let start_radius = |radius: f64| match piece.start {
        Start::Near(share) => radius * s * (1.0 + share * piece.jitter[0].x.abs()),
        Start::Collapsed => radius * s * 1e-6,
    };
    match piece.shape {
        Shape::Rectangle { width, height } => {
            builder.hold(SolverConstraint::Horizontal(line(0, 1)), Role::Driving);
            builder.hold(SolverConstraint::Horizontal(line(3, 2)), Role::Driving);
            builder.hold(SolverConstraint::Vertical(line(1, 2)), Role::Driving);
            builder.hold(SolverConstraint::Vertical(line(0, 3)), Role::Driving);
            builder.distance(line(0, 1), width * s);
            builder.distance(line(1, 2), height * s);
        }
        Shape::Triangle { first, second, turn } => {
            let third = (first * first + second * second - 2.0 * first * second * turn.cos()).sqrt();
            builder.distance(line(0, 1), first * s);
            builder.distance(line(0, 2), second * s);
            builder.distance(line(1, 2), third * s);
        }
        Shape::Circle { radius } => {
            builder.problem.radii.push(RadiusVar { centre: keys[0], value: Length::mm(start_radius(radius)) });
            builder.hold(SolverConstraint::Radius { centre: keys[0], value: Length::mm(radius * s) }, Role::Driving);
        }
        Shape::Arc { radius, sweep } => {
            builder.problem.radii.push(RadiusVar { centre: keys[0], value: Length::mm(start_radius(radius)) });
            builder.hold(SolverConstraint::PointOnCircle { point: keys[1], centre: keys[0] }, Role::Intrinsic);
            builder.hold(SolverConstraint::PointOnCircle { point: keys[2], centre: keys[0] }, Role::Intrinsic);
            builder.hold(SolverConstraint::Radius { centre: keys[0], value: Length::mm(radius * s) }, Role::Driving);
            builder.hold(
                SolverConstraint::Angle {
                    vertex: keys[0],
                    first_arm: keys[1],
                    second_arm: keys[2],
                    value: Angle::radians(sweep),
                },
                Role::Driving,
            );
        }
        Shape::Touching { radius, length } => {
            builder.problem.radii.push(RadiusVar { centre: keys[2], value: Length::mm(start_radius(radius)) });
            builder.hold(SolverConstraint::Radius { centre: keys[2], value: Length::mm(radius * s) }, Role::Driving);
            builder.hold(SolverConstraint::TangentLine { line: line(0, 1), centre: keys[2] }, Role::Driving);
            builder.distance(line(0, 1), length * s);
        }
    }
    keys
}

/// The largest coordinate of `problem`'s points that is a number.
fn reach(problem: &SketchProblem) -> f64 {
    problem.points.iter().map(|p| p.at.x.abs().max(p.at.y.abs())).filter(|v| v.is_finite()).fold(1.0, f64::max)
}

/// The two fixed corners at `span`, each a point of its own part.
fn corners(builder: &mut Builder, span: f64) {
    for sign in [-1.0, 1.0] {
        let key = PointKey { raw: builder.key() };
        builder.problem.points.push(PointVar {
            key,
            at: Point2 { x: sign * span, y: sign * span },
            fixed: Fixedness::Fixed,
        });
    }
}

/// The problem of the whole draft.
pub(crate) fn build(draft: &Draft) -> Built {
    let mut builder = Builder { problem: SketchProblem::default(), next: 0 };
    let pieces: Vec<Vec<PointKey>> = draft.pieces.iter().map(|piece| lay(&mut builder, piece)).collect();
    let span = 2.0 * reach(&builder.problem);
    corners(&mut builder, span);
    Built { problem: builder.problem, pieces, span }
}

/// The problem of the piece at `index` alone, with the keys it has in the whole and the corners of the whole.
pub(crate) fn alone(draft: &Draft, index: usize, span: f64) -> SketchProblem {
    let mut builder = Builder { problem: SketchProblem::default(), next: 0 };
    let mut kept = SketchProblem::default();
    for (k, piece) in draft.pieces.iter().enumerate() {
        let before = builder.problem.clone();
        lay(&mut builder, piece);
        if k == index {
            kept.points.extend(builder.problem.points[before.points.len()..].iter().copied());
            kept.radii.extend(builder.problem.radii[before.radii.len()..].iter().copied());
            kept.constraints.extend(builder.problem.constraints[before.constraints.len()..].iter().cloned());
        }
    }
    let mut out = Builder { problem: kept, next: builder.next };
    corners(&mut out, span);
    out.problem
}

/// A scale from a hundredth of a millimetre to a metre, spread evenly over the decades. Below it a circle would be
/// smaller than the least radius a solve leaves (0.001 mm); above it a piece of several metres set off by a tenth of
/// its size is left by the polish a hundredth of a millimetre short of its angle, as the sketch has always been solved.
fn scale() -> BoxedStrategy<f64> {
    (-2.0..3.0_f64).prop_map(|decade| 10f64.powf(decade)).boxed()
}

/// A share of the scale for a size of a shape.
fn share() -> BoxedStrategy<f64> {
    (0.2..5.0_f64).boxed()
}

fn shape() -> BoxedStrategy<Shape> {
    prop_oneof![
        (share(), share()).prop_map(|sizes| Shape::Rectangle { width: sizes.0, height: sizes.1 }),
        (share(), share(), 0.4..2.7_f64).prop_map(|parts| Shape::Triangle {
            first: parts.0,
            second: parts.1,
            turn: parts.2
        }),
        share().prop_map(|radius| Shape::Circle { radius }),
        (share(), 0.35..2.8_f64).prop_map(|parts| Shape::Arc { radius: parts.0, sweep: parts.1 }),
        (share(), share()).prop_map(|parts| Shape::Touching { radius: parts.0, length: parts.1 }),
    ]
    .boxed()
}

/// An offset of a point from its answer, each coordinate between -1 and 1.
fn offset() -> BoxedStrategy<Point2> {
    (-1.0..1.0_f64, -1.0..1.0_f64).prop_map(|parts| Point2 { x: parts.0, y: parts.1 }).boxed()
}

/// A piece started as `start` says.
fn piece(start: BoxedStrategy<Start>) -> BoxedStrategy<Piece> {
    (shape(), scale(), -10.0..10.0_f64, -10.0..10.0_f64, start, proptest::collection::vec(offset(), 4))
        .prop_map(|parts| Piece {
            shape: parts.0,
            scale: parts.1,
            middle: Point2 { x: parts.2 * parts.1, y: parts.3 * parts.1 },
            start: parts.4,
            jitter: parts.5,
        })
        .boxed()
}

/// A sketch of one to four pieces started near their answers.
pub(crate) fn near_draft() -> BoxedStrategy<Draft> {
    proptest::collection::vec(piece((0.0..0.15_f64).prop_map(Start::Near).boxed()), 1..=4)
        .prop_map(|pieces| Draft { pieces })
        .boxed()
}

/// A sketch of one to four pieces, any of them started collapsed onto a point.
pub(crate) fn any_draft() -> BoxedStrategy<Draft> {
    let start = prop_oneof![(0.0..0.15_f64).prop_map(Start::Near), Just(Start::Collapsed)].boxed();
    proptest::collection::vec(piece(start), 1..=4).prop_map(|pieces| Draft { pieces }).boxed()
}

/// A joint kind the generator draws, every kind that joins two frames.
pub(crate) const KINDS: [JointKind; 8] = [
    JointKind::Rigid,
    JointKind::Revolute,
    JointKind::Slider(qymcad_solver::assembly::AxisIndex::Z),
    JointKind::Cylindrical,
    JointKind::Planar,
    JointKind::Ball,
    JointKind::PinSlot,
    JointKind::Parallel,
];

/// A rigid placement: a turn about any axis by any angle and a shift up to `reach` along each axis.
pub(crate) fn placement(reach: f64) -> BoxedStrategy<Placement> {
    (-1.0..1.0_f64, -1.0..1.0_f64, -1.0..1.0_f64, -4.0..4.0_f64, -reach..reach, -reach..reach, -reach..reach)
        .prop_map(|parts| {
            let axis = Vec3 { x: parts.0, y: parts.1, z: parts.2 + 1e-3 };
            let rotation =
                axis.unit().map_or(Rotation3::IDENTITY, |unit| Rotation3::about(unit, Angle::radians(parts.3)));
            Placement { rotation, shift: Vec3 { x: parts.4, y: parts.5, z: parts.6 } }
        })
        .boxed()
}

/// One link of a chain: the kind of its joint, the frames on the body before and on its own body, and where its
/// own body starts.
#[derive(Clone, Debug)]
pub(crate) struct Link {
    pub(crate) kind: JointKind,
    pub(crate) on_before: Placement,
    pub(crate) on_own: Placement,
    pub(crate) start: Placement,
}

/// A chain of free bodies from one grounded body, each joined to the one before, and joints laid over it again
/// between bodies already joined (which may ask the impossible).
#[derive(Clone, Debug)]
pub(crate) struct Chain {
    pub(crate) links: Vec<Link>,
    pub(crate) extra: Vec<Extra>,
}

/// A joint laid between two bodies of the chain, by their places (0 is the grounded body).
#[derive(Clone, Debug)]
pub(crate) struct Extra {
    pub(crate) kind: JointKind,
    pub(crate) first: usize,
    pub(crate) second: usize,
    pub(crate) on_first: Placement,
    pub(crate) on_second: Placement,
}

fn link() -> BoxedStrategy<Link> {
    (proptest::sample::select(&KINDS[..]), placement(50.0), placement(50.0), placement(500.0))
        .prop_map(|parts| Link { kind: parts.0, on_before: parts.1, on_own: parts.2, start: parts.3 })
        .boxed()
}

fn extra() -> BoxedStrategy<Extra> {
    (proptest::sample::select(&KINDS[..]), 0..8_usize, 0..8_usize, placement(50.0), placement(50.0))
        .prop_map(|parts| Extra {
            kind: parts.0,
            first: parts.1,
            second: parts.2,
            on_first: parts.3,
            on_second: parts.4,
        })
        .boxed()
}

/// A chain of one to four links and none or one extra joint.
pub(crate) fn chain() -> BoxedStrategy<Chain> {
    (proptest::collection::vec(link(), 1..=4), proptest::collection::vec(extra(), 0..=1))
        .prop_map(|parts| Chain { links: parts.0, extra: parts.1 })
        .boxed()
}

fn anchor(body: BodyKey, local: Placement) -> Anchor {
    Anchor { body, local, roll: RollKnowledge::Known }
}

/// The two ends of a joint.
#[derive(Clone, Copy)]
struct Ends {
    first: Anchor,
    second: Anchor,
}

fn mate(key: u64, kind: JointKind, ends: Ends) -> Mate {
    Mate {
        key: MateKey { raw: key },
        kind,
        first: ends.first,
        second: ends.second,
        side: Side::AsIs,
        drive: Drive::default(),
        limits: Limits::default(),
    }
}

/// The problem of a chain.
pub(crate) fn assemble(chain: &Chain) -> AsmProblem {
    let mut problem = AsmProblem::default();
    problem.bodies.push(AsmBody { key: BodyKey { raw: 1 }, pose: Placement::IDENTITY, anchoring: Anchoring::Grounded });
    let mut next = 100;
    for (k, link) in chain.links.iter().enumerate() {
        let own = BodyKey { raw: u64::try_from(k).unwrap() + 2 };
        problem.bodies.push(AsmBody { key: own, pose: link.start, anchoring: Anchoring::Free });
        next += 1;
        let before = problem.bodies[k].key;
        problem.mates.push(mate(
            next,
            link.kind,
            Ends { first: anchor(before, link.on_before), second: anchor(own, link.on_own) },
        ));
    }
    let count = problem.bodies.len();
    for extra in &chain.extra {
        let first = problem.bodies[extra.first % count].key;
        let second = problem.bodies[extra.second % count].key;
        if first != second {
            next += 1;
            problem.mates.push(mate(
                next,
                extra.kind,
                Ends { first: anchor(first, extra.on_first), second: anchor(second, extra.on_second) },
            ));
        }
    }
    problem
}
