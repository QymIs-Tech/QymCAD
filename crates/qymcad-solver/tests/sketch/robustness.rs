//! A SOLVE NEVER CORRUPTS AND ALWAYS ENDS: a point that is no number is refused and the rest is solved, every other
//! point finite; a constraint on a circle a point is not the centre of is refused by name, not taken silently; a clock
//! out before the first part leaves every part as it stood, counted, and the next solve takes them up; a sketch of 300
//! shapes of every kind (lines, rectangles, circles, tangents, arcs, hexagons, arrays, all of them at once) made
//! degenerate or contradicted in every way is solved within the time of a solve, its other shapes kept; a 3-4-5
//! triangle started from three points a micron apart is solved; random constraints over random geometry at any size
//! leave every point finite and within the scene.

use qymcad_math::lm::{Clock, TimeLeft};
use qymcad_math::{Length, Point2};
use qymcad_solver::sketch::{
    Budget, DiagnosisMemo, DistanceAxis, Fixedness, LineKeys, PartOutcome, PointKey, SketchRefusal, SketchResult,
    SolveRequest, SolveVerdict, SolverConstraint, Touch, diagnose_standing, solve,
};

use crate::fixtures::{Both, PLACES, Place, Sketch, moved_to, whole};
use crate::focus::points_of;

fn direct(between: LineKeys, mm: f64) -> SolverConstraint {
    SolverConstraint::Distance { between, along: DistanceAxis::Direct, value: Length::mm(mm) }
}

/// Whether two points are one, by the bits of their coordinates.
fn same(both: Both<Point2>) -> bool {
    let Both { one, other } = both;
    one.x.to_bits() == other.x.to_bits() && one.y.to_bits() == other.y.to_bits()
}

/// How many times the work of a solve of 300 shapes may be the work of the same sketch of 30: three times ten, work
/// in proportion to the shapes.
const AT_MOST: u64 = 30;

#[test]
fn a_point_at_no_number_is_refused_and_every_other_point_stays_finite() {
    let mut failures = Vec::new();
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut s = Sketch::new(PLACES[0]);
        let start = s.fixed(Point2 { x: 0.0, y: 0.0 });
        let broken = s.free(Point2 { x: bad, y: bad });
        let last = s.free(Point2 { x: 10.0, y: 0.0 });
        s.hold(direct(LineKeys { from: start, to: broken }, 10.0));
        s.hold(direct(LineKeys { from: broken, to: last }, 10.0));
        s.hold(SolverConstraint::Vertical(LineKeys { from: start, to: broken }));
        let solution = solve(&s.problem, &whole(1));
        if !solution.refusals().contains(&SketchRefusal::PointNotFinite { point: broken }) {
            failures.push(format!("{bad}: not refused, {:?}", solution.refusals()));
        }
        let points = points_of(&solution);
        if !points[0].is_finite() || !same(Both { one: points[2], other: Point2 { x: 10.0, y: 0.0 } }) {
            failures.push(format!("{bad}: the other points came to {:?} and {:?}", points[0], points[2]));
        }
    }
    assert!(failures.is_empty(), "a point at no number:\n  {}", failures.join("\n  "));
}

/// A point on the circle of the end of a line, which has no radius: the solve refuses it by name, and the freedom of
/// the sketch is not taken by a constraint that holds nothing. Reported behaviour: such a constraint was accepted,
/// held nothing, and the point looked constrained.
#[test]
fn a_point_on_the_circle_of_a_point_that_is_no_centre_is_refused_by_name() {
    let mut s = Sketch::new(PLACES[0]);
    let end = s.free(Point2 { x: 0.0, y: 0.0 });
    s.free(Point2 { x: 20.0, y: 0.0 });
    let point = s.free(Point2 { x: 5.0, y: 5.0 });
    let before = diagnose_standing(&s.problem, &mut DiagnosisMemo::default()).freedom.free;
    let refused = s.hold(SolverConstraint::PointOnCircle { point, centre: end });
    let solution = solve(&s.problem, &whole(1));
    assert!(
        solution.refusals().contains(&SketchRefusal::NoRadius { constraint: refused, centre: end }),
        "a constraint that cannot be read is not shown: {:?}",
        solution.refusals()
    );
    let after = diagnose_standing(&s.problem, &mut DiagnosisMemo::default()).freedom.free;
    assert_eq!(after, before, "a constraint on no circle took freedom");
}

/// A clock that is out from the first question.
struct Out;

impl Clock for Out {
    fn left(&self) -> TimeLeft {
        TimeLeft::Out
    }
}

/// The kinds of shapes a sketch of many is made of, each with a constraint not met yet, as right after an edit.
#[derive(Clone, Copy, Debug)]
enum Kind {
    /// A line 2 deg off level, held level and 10 long.
    Lines,
    /// A rectangle a little off square, held by level and upright sides, its width 1 mm off.
    Rectangles,
    /// A circle sized 0.5 mm off.
    Circles,
    /// A circle and a line 2 deg off level held level and touching it.
    Tangents,
    /// An arc: a centre sized 0.5 mm off its radius, its two ends on its circle and the chord between them held level.
    Arcs,
    /// A hexagon: six corners on a circle sized 0.5 mm off, its sides held equal and the first one level.
    Hexagons,
    /// An array: a row of three circles, the first sized 0.5 mm off, the others held equal to it, the centres 10
    /// apart on a level line drawn 2 deg off.
    Arrays,
    /// Each kind above in turn, cell after cell: a sketch of every kind at once.
    Mixed,
}

/// Every kind, the mixed one last: a mixed sketch lays the kinds before it in turn.
const KINDS: [Kind; 8] = [
    Kind::Lines,
    Kind::Rectangles,
    Kind::Circles,
    Kind::Tangents,
    Kind::Arcs,
    Kind::Hexagons,
    Kind::Arrays,
    Kind::Mixed,
];

/// A shape of `kind` laid in the cell `k` of a grid 30 mm apart.
fn lay(s: &mut Sketch, kind: Kind, k: u32) {
    let x = f64::from(k % 20) * 30.0;
    let y = f64::from(k / 20) * 30.0;
    let tilt = 2.0_f64.to_radians().tan();
    match kind {
        Kind::Lines => {
            let level =
                LineKeys { from: s.free(Point2 { x, y }), to: s.free(Point2 { x: x + 10.0, y: y + 10.0 * tilt }) };
            s.hold(SolverConstraint::Horizontal(level));
            s.hold(direct(level, 10.0));
        }
        Kind::Rectangles => {
            let corners = [
                Point2 { x, y },
                Point2 { x: x + 10.0, y: y + 0.2 },
                Point2 { x: x + 10.1, y: y + 8.0 },
                Point2 { x, y: y + 8.1 },
            ]
            .map(|c| s.free(c));
            for side in 0..4 {
                let edge = LineKeys { from: corners[side], to: corners[(side + 1) % 4] };
                let held =
                    if side % 2 == 0 { SolverConstraint::Horizontal(edge) } else { SolverConstraint::Vertical(edge) };
                s.hold(held);
            }
            s.hold(direct(LineKeys { from: corners[0], to: corners[1] }, 11.0));
        }
        Kind::Circles => {
            let centre = s.free(Point2 { x, y });
            s.radius(centre, 5.0);
            s.hold(SolverConstraint::Radius { centre, value: Length::mm(5.5) });
        }
        Kind::Tangents => {
            let centre = s.free(Point2 { x, y });
            s.radius(centre, 5.0);
            let touching = LineKeys {
                from: s.free(Point2 { x: x - 8.0, y: y + 6.0 }),
                to: s.free(Point2 { x: x + 8.0, y: y + 6.0 + 16.0 * tilt }),
            };
            s.hold(SolverConstraint::Horizontal(touching));
            s.hold(SolverConstraint::TangentLine { line: touching, centre });
        }
        Kind::Arcs => {
            let centre = s.free(Point2 { x, y });
            s.radius(centre, 5.0);
            let start = s.free(Point2 { x: x + 5.0, y: y + 0.3 });
            let end = s.free(Point2 { x: x - 5.0, y });
            s.hold(SolverConstraint::PointOnCircle { point: start, centre });
            s.hold(SolverConstraint::PointOnCircle { point: end, centre });
            s.hold(SolverConstraint::Horizontal(LineKeys { from: start, to: end }));
            s.hold(SolverConstraint::Radius { centre, value: Length::mm(5.5) });
        }
        Kind::Hexagons => {
            let centre = s.free(Point2 { x, y });
            s.radius(centre, 5.0);
            let corners: Vec<PointKey> = (0..6_u32)
                .map(|i| {
                    let turn = (60.0 * f64::from(i) + 1.0).to_radians();
                    s.free(Point2 { x: x + 5.0 * turn.cos(), y: y + 5.0 * turn.sin() })
                })
                .collect();
            let side = |i: usize| LineKeys { from: corners[i], to: corners[(i + 1) % 6] };
            for corner in &corners {
                s.hold(SolverConstraint::PointOnCircle { point: *corner, centre });
            }
            for i in 1..6 {
                s.hold(SolverConstraint::EqualLength { first: side(0), second: side(i) });
            }
            s.hold(SolverConstraint::Horizontal(side(0)));
            s.hold(SolverConstraint::Radius { centre, value: Length::mm(5.5) });
        }
        Kind::Arrays => {
            let centres: Vec<PointKey> = (0..3_u32)
                .map(|i| {
                    let along = 10.0 * f64::from(i);
                    s.free(Point2 { x: x + along, y: y + along * tilt })
                })
                .collect();
            for centre in &centres {
                s.radius(*centre, 3.0);
            }
            for i in 1..3 {
                let step = LineKeys { from: centres[i - 1], to: centres[i] };
                s.hold(SolverConstraint::Horizontal(step));
                s.hold(direct(step, 10.0));
                s.hold(SolverConstraint::EqualRadius { first: centres[0], second: centres[i] });
            }
            s.hold(SolverConstraint::Radius { centre: centres[0], value: Length::mm(3.5) });
        }
        Kind::Mixed => lay(s, KINDS[usize::try_from(k).unwrap_or(0) % (KINDS.len() - 1)], k),
    }
}

fn sketch_of(kind: Kind, shapes: u32) -> Sketch {
    let mut s = Sketch::new(PLACES[0]);
    for k in 0..shapes {
        lay(&mut s, kind, k);
    }
    s
}

#[test]
fn the_parts_a_clock_out_left_stand_as_they_stood_are_counted_and_solved_next() {
    let s = sketch_of(Kind::Tangents, 1_000);
    let request = SolveRequest { budget: Budget { steps: Budget::WHOLE_STEPS, clock: &Out }, ..whole(1) };
    let cut = solve(&s.problem, &request);
    assert_eq!(cut.verdict(), SolveVerdict::OutOfTime { parts_left: 1_000 }, "a solve with no time left every part");
    assert_eq!(cut.unsolved_parts(), 1_000);
    assert!(cut.parts().iter().all(|p| p.outcome == PartOutcome::NotBegun), "a part was begun");
    let moved = points_of(&cut)
        .iter()
        .zip(&s.problem.points)
        .filter(|(got, was)| !same(Both { one: **got, other: was.at }))
        .count();
    assert_eq!(moved, 0, "a part the clock ran out before was moved");
    let next = solve(&s.problem, &whole(1));
    assert_eq!(next.verdict(), SolveVerdict::Solved, "the next solve, with its time, did not solve them");
    assert_eq!(next.unsolved_parts(), 0);
}

/// The sketch of `kind` made degenerate: every other line drawn onto a point, circles in pairs laid one on the other
/// and held touching outside (each pair a part of its own), and the first point at no number.
fn degenerate(kind: Kind, shapes: u32) -> Sketch {
    let mut s = sketch_of(kind, shapes);
    let mut lines_seen = 0_u32;
    let constraints = s.problem.constraints.clone();
    for row in &constraints {
        if let SolverConstraint::Horizontal(level) = row.constraint {
            lines_seen += 1;
            if lines_seen.is_multiple_of(2) {
                let from = s.problem.points.iter().find(|p| p.key == level.from).map(|p| p.at);
                if let Some(at) = from
                    && let Some(to) = s.problem.points.iter_mut().find(|p| p.key == level.to)
                {
                    to.at = at;
                }
            }
        }
    }
    let centres: Vec<PointKey> = s.problem.radii.iter().map(|r| r.centre).collect();
    for pair in centres.as_chunks::<2>().0 {
        let first_at = s.problem.points.iter().find(|p| p.key == pair[0]).map(|p| p.at);
        if let Some(at) = first_at
            && let Some(second) = s.problem.points.iter_mut().find(|p| p.key == pair[1])
        {
            second.at = at;
        }
        s.hold(SolverConstraint::TangentCircles { first: pair[0], second: pair[1], touch: Touch::Outside });
    }
    if let Some(first) = s.problem.points.first_mut() {
        first.at.x = f64::NAN;
    }
    s
}

/// How many of the level lines away from `spoilt` hold, and how many there are.
struct Levels {
    held: usize,
    all: usize,
}

fn levels(s: &Sketch, points: &[Point2], spoilt: PointKey) -> Levels {
    let at = |key: PointKey| s.problem.points.iter().position(|p| p.key == key).map(|k| points[k]);
    let mut out = Levels { held: 0, all: 0 };
    for row in &s.problem.constraints {
        if let SolverConstraint::Horizontal(level) = row.constraint
            && level.from != spoilt
            && level.to != spoilt
            && let Some(from) = at(level.from)
            && let Some(to) = at(level.to)
        {
            out.all += 1;
            if (from.y - to.y).abs() < 1e-6 {
                out.held += 1;
            }
        }
    }
    out
}

#[test]
fn a_degenerate_sketch_of_every_kind_is_solved_in_proportion_and_keeps_its_other_shapes() {
    let mut failures = Vec::new();
    for kind in KINDS {
        let s = degenerate(kind, 300);
        let spoilt = s.problem.points[0].key;
        let mut solution = None;
        let many = qymcad_math::work::counted(|| solution = Some(solve(&s.problem, &whole(1)))).work;
        let solution = solution.expect("a solve answers");
        let small = degenerate(kind, 30);
        let few = qymcad_math::work::counted(|| {
            let _solution = solve(&small.problem, &whole(1));
        })
        .work;
        let grown = many.grown_past(few, AT_MOST);
        if !grown.is_empty() {
            failures.push(format!("{kind:?}: a degenerate sketch of 300 shapes against 30: {grown:?}"));
        }
        if !solution.refusals().contains(&SketchRefusal::PointNotFinite { point: spoilt }) {
            failures.push(format!("{kind:?}: the point at no number was not refused"));
        }
        let points = points_of(&solution);
        if points.iter().skip(1).any(|p| !p.is_finite()) {
            failures.push(format!("{kind:?}: a point other than the one at no number came out at no number"));
        }
        // a circle laid on another and held touching outside is a contradiction of its own and keeps a compromise
        let counted = levels(&s, &points, spoilt);
        if counted.held * 2 < counted.all {
            let Levels { held, all } = counted;
            failures.push(format!("{kind:?}: {held} of {all} level lines away from the spoilt point hold"));
        }
    }
    assert!(failures.is_empty(), "degenerate sketches:\n  {}", failures.join("\n  "));
}

/// The constraint that contradicts `row`: a level line asked to rise 5 mm, a dimension laid again 5 mm longer.
fn against(row: &SolverConstraint) -> Option<SolverConstraint> {
    if let SolverConstraint::Horizontal(level) = *row {
        return Some(SolverConstraint::Distance {
            between: level,
            along: DistanceAxis::AlongY,
            value: Length::mm(5.0),
        });
    }
    if let SolverConstraint::Distance { between, along, value } = *row {
        return Some(SolverConstraint::Distance { between, along, value: Length::mm(value.mm + 5.0) });
    }
    if let SolverConstraint::Radius { centre, value } = *row {
        return Some(SolverConstraint::Radius { centre, value: Length::mm(value.mm + 5.0) });
    }
    None
}

/// `n` shapes of `kind`, each of their rows that can be contradicted laid again against itself ([`against`]).
fn contradicted(kind: Kind, n: u32) -> Sketch {
    let mut s = sketch_of(kind, n);
    let contradictions: Vec<SolverConstraint> =
        s.problem.constraints.iter().filter_map(|row| against(&row.constraint)).collect();
    for row in contradictions {
        s.hold(row);
    }
    s
}

#[test]
fn a_contradicted_sketch_of_every_kind_is_solved_in_proportion() {
    let mut failures = Vec::new();
    for kind in KINDS {
        let s = contradicted(kind, 300);
        let mut solution = None;
        let many = qymcad_math::work::counted(|| solution = Some(solve(&s.problem, &whole(1)))).work;
        let solution = solution.expect("a solve answers");
        let small = contradicted(kind, 30);
        let few = qymcad_math::work::counted(|| {
            let _solution = solve(&small.problem, &whole(1));
        })
        .work;
        let grown = many.grown_past(few, AT_MOST);
        if !grown.is_empty() {
            failures.push(format!("{kind:?}: a contradicted sketch of 300 shapes against 30: {grown:?}"));
        }
        if let SolveVerdict::NotSolved { residual } = solution.verdict()
            && !residual.is_finite()
        {
            failures.push(format!("{kind:?}: the residual {residual}"));
        }
        if points_of(&solution).iter().any(|p| !p.is_finite()) {
            failures.push(format!("{kind:?}: a point came out at no number"));
        }
    }
    assert!(failures.is_empty(), "contradicted sketches:\n  {}", failures.join("\n  "));
}

/// Three points a micron apart dimensioned into a 3-4-5 triangle by their sides, the first fixed: the start is all
/// but singular, a point dragged onto its neighbour, and the triangle is solved.
#[test]
fn a_triangle_started_from_three_points_a_micron_apart_is_solved() {
    let mut s = Sketch::new(PLACES[0]);
    let first = s.fixed(Point2 { x: 0.0, y: 0.0 });
    let second = s.free(Point2 { x: 1e-3, y: 0.0 });
    let third = s.free(Point2 { x: 0.0, y: 1e-3 });
    s.hold(direct(LineKeys { from: first, to: second }, 3.0));
    s.hold(direct(LineKeys { from: second, to: third }, 4.0));
    s.hold(direct(LineKeys { from: third, to: first }, 5.0));
    let solution = solve(&s.problem, &whole(1));
    let points = points_of(&solution);
    assert!(points.iter().all(|p| p.is_finite()), "a point came out at no number: {points:?}");
    assert_eq!(solution.verdict(), SolveVerdict::Solved, "the 3-4-5 triangle is not solved");
}

/// The state of a fixed pseudo-random sequence: a failure always comes back with its seed.
struct Sequence {
    state: u64,
}

impl Sequence {
    fn next(&mut self) -> u64 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        self.state
    }

    /// A number from the span `low` to `low + width`.
    fn within(&mut self, span: &Span) -> f64 {
        let share = f64::from(u32::try_from(self.next() >> 40).unwrap_or(0)) / f64::from(1_u32 << 24);
        span.low + share * span.width
    }

    fn below(&mut self, count: u64) -> u64 {
        self.next() % count
    }
}

/// A run of numbers.
struct Span {
    low: f64,
    width: f64,
}

/// Points of lines, circles and rectangles laid anywhere in a scene `span` wide, tied by random level, upright,
/// coincident and distance constraints, some points fixed.
fn random_sketch(sequence: &mut Sequence, span: f64) -> Sketch {
    let mut s = Sketch::new(Place { name: "random", scale: 1.0, shift: 0.0 });
    let anywhere = Span { low: -span, width: 2.0 * span };
    let count = 3 + sequence.below(6);
    let keys: Vec<PointKey> = (0..count)
        .map(|_| Point2 { x: sequence.within(&anywhere), y: sequence.within(&anywhere) })
        .map(|at| s.free(at))
        .collect();
    let pick = |sequence: &mut Sequence| keys[usize::try_from(sequence.below(count)).unwrap_or(0)];
    for _ in 0..=sequence.below(5) {
        let between = LineKeys { from: pick(sequence), to: pick(sequence) };
        if between.from == between.to {
            continue;
        }
        let row = match sequence.below(5) {
            0 => SolverConstraint::Horizontal(between),
            1 => SolverConstraint::Vertical(between),
            2 => SolverConstraint::Coincident { first: between.from, second: between.to },
            3 => {
                let along = [DistanceAxis::Direct, DistanceAxis::AlongX, DistanceAxis::AlongY]
                    [usize::try_from(sequence.below(3)).unwrap_or(0)];
                let value = Length::mm(sequence.within(&Span { low: span * 0.05, width: span * 0.95 }));
                SolverConstraint::Distance { between, along, value }
            }
            _ => {
                if let Some(held) = s.problem.points.iter_mut().find(|p| p.key == between.from) {
                    held.fixed = Fixedness::Fixed;
                }
                continue;
            }
        };
        s.hold(row);
    }
    s
}

#[test]
fn random_constraints_at_any_size_leave_every_point_finite_within_the_scene_and_a_second_solve_still() {
    let mut failures = Vec::new();
    for seed in 1..=600_u64 {
        let mut sequence = Sequence { state: seed.wrapping_mul(0xD1B5_4A32_D192_ED03) | 1 };
        let span = [0.05, 1.0, 50.0, 5000.0][usize::try_from(seed % 4).unwrap_or(0)];
        let s = random_sketch(&mut sequence, span);
        let solution = solve(&s.problem, &whole(1));
        let points = points_of(&solution);
        let limit = span * 1e4;
        if let Some(wild) = points.iter().find(|p| !p.is_finite() || p.x.abs() > limit || p.y.abs() > limit) {
            failures.push(format!("seed {seed}: a point at {wild:?} in a scene of {span}"));
            continue;
        }
        if solution.verdict() == SolveVerdict::Solved {
            let SketchResult::Solved { geometry } = solution.result() else { continue };
            let again = solve(&moved_to(&s.problem, &geometry.points, &geometry.radii), &whole(1));
            let drift = points_of(&again).iter().zip(&points).map(|(a, b)| a.distance(*b)).fold(0.0, f64::max);
            if drift > 1e-6 * span.max(1.0) {
                failures.push(format!("seed {seed}: a second solve moved a point {drift:.3e} in a scene of {span}"));
            }
        }
    }
    assert!(failures.is_empty(), "the solver corrupts the geometry ({}):\n  {}", failures.len(), failures.join("\n  "));
}
