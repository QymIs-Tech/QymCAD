//! A DISTANCE ALONG AN AXIS OF THE SKETCH reads `|delta| - d`, which has a kink at zero: it is met from a start
//! exactly on the kink, from two points one on the other, for a dimension far smaller than a step; it keeps the side
//! the point stands on; it does not drift or flip over repeated solves, as during a drag; and a chain whose answer
//! needs one dimension to change sides is solved, the side being no hard constraint.

use qymcad_math::{Length, Point2};
use qymcad_solver::sketch::{DistanceAxis, LineKeys, SketchProblem, SolverConstraint, solve};

use crate::fixtures::{PLACES, Sketch, moved_to, whole};
use crate::focus::points_of;

/// What a case asks of the free end after the solve.
#[derive(Clone, Copy, Debug)]
enum Reads {
    /// `|delta|` along the axis is this, either side.
    Apart(f64),
    /// `delta` along the axis is this, its sign kept.
    Signed(f64),
}

/// A held start, a free end drawn at `end`, one axis dimension between them.
struct AxisCase {
    name: &'static str,
    start: Point2,
    end: Point2,
    along: DistanceAxis,
    value: f64,
    reads: Reads,
    within: f64,
}

fn axis_cases() -> Vec<AxisCase> {
    vec![
        AxisCase {
            name: "an upright segment, x apart exactly 0, dimension along x 12",
            start: Point2 { x: 0.0, y: 0.0 },
            end: Point2 { x: 0.0, y: 30.0 },
            along: DistanceAxis::AlongX,
            value: 12.0,
            reads: Reads::Apart(12.0),
            within: 1e-3,
        },
        AxisCase {
            name: "a level segment, y apart exactly 0, dimension along y 7",
            start: Point2 { x: 0.0, y: 0.0 },
            end: Point2 { x: 30.0, y: 0.0 },
            along: DistanceAxis::AlongY,
            value: 7.0,
            reads: Reads::Apart(7.0),
            within: 1e-3,
        },
        AxisCase {
            name: "the end dragged onto the start, dimension along x 10",
            start: Point2 { x: 5.0, y: 5.0 },
            end: Point2 { x: 5.0, y: 5.0 },
            along: DistanceAxis::AlongX,
            value: 10.0,
            reads: Reads::Apart(10.0),
            within: 1e-3,
        },
        AxisCase {
            name: "the end 10 left of the start keeps its side at 20",
            start: Point2 { x: 0.0, y: 0.0 },
            end: Point2 { x: -10.0, y: 5.0 },
            along: DistanceAxis::AlongX,
            value: 20.0,
            reads: Reads::Signed(-20.0),
            within: 1e-3,
        },
        AxisCase {
            name: "a dimension of 0.05 out of the kink",
            start: Point2 { x: 0.0, y: 0.0 },
            end: Point2 { x: 0.0, y: 3.0 },
            along: DistanceAxis::AlongX,
            value: 0.05,
            reads: Reads::Apart(0.05),
            within: 1e-4,
        },
        AxisCase {
            name: "a segment of 40 made 3 000 long",
            start: Point2 { x: 0.0, y: 0.0 },
            end: Point2 { x: 40.0, y: 0.0 },
            along: DistanceAxis::AlongX,
            value: 3_000.0,
            reads: Reads::Signed(3_000.0),
            within: 1e-6,
        },
        AxisCase {
            name: "a segment of 40 made 10 000 long, the longest a sketch takes",
            start: Point2 { x: 0.0, y: 0.0 },
            end: Point2 { x: 40.0, y: 0.0 },
            along: DistanceAxis::AlongX,
            value: 10_000.0,
            reads: Reads::Signed(10_000.0),
            within: 1e-6,
        },
    ]
}

fn sketch_of(case: &AxisCase) -> Sketch {
    let mut s = Sketch::new(PLACES[0]);
    let between = LineKeys { from: s.fixed(case.start), to: s.free(case.end) };
    s.hold(SolverConstraint::Distance { between, along: case.along, value: Length::mm(case.value) });
    s
}

/// How far the second point stands from the first along the axis of the dimension, signed.
fn delta(points: &[Point2], along: DistanceAxis) -> f64 {
    let run = points[1] - points[0];
    match along {
        DistanceAxis::AlongX => run.x,
        DistanceAxis::AlongY => run.y,
        DistanceAxis::Direct => run.length(),
    }
}

fn miss(case: &AxisCase, points: &[Point2]) -> Option<String> {
    let got = delta(points, case.along);
    let off = match case.reads {
        Reads::Apart(want) => (got.abs() - want).abs(),
        Reads::Signed(want) => (got - want).abs(),
    };
    (off.is_nan() || off > case.within).then(|| format!("{}: delta {got:.6}, wants {:?}", case.name, case.reads))
}

#[test]
fn an_axis_distance_is_met_from_a_degenerate_start_and_keeps_its_side() {
    let failures: Vec<String> = axis_cases()
        .iter()
        .filter_map(|case| {
            let s = sketch_of(case);
            miss(case, &points_of(&solve(&s.problem, &whole(1))))
        })
        .collect();
    assert!(failures.is_empty(), "axis dimensions from a degenerate start:\n  {}", failures.join("\n  "));
}

/// Five solves in a row, each from where the last one left the sketch, as the frames of a drag: the dimension stays
/// at 12 and never changes sides.
#[test]
fn repeated_solves_of_an_axis_distance_neither_drift_nor_flip() {
    let case = &axis_cases()[0];
    let mut problem: SketchProblem = sketch_of(case).problem;
    let mut seen = Vec::new();
    for _ in 0..5 {
        let solution = solve(&problem, &whole(1));
        let points = points_of(&solution);
        seen.push(delta(&points, case.along));
        problem = moved_to(&problem, &points, &[]);
    }
    let flipped = seen.windows(2).any(|pair| pair[0] * pair[1] < 0.0);
    let drifted = seen.iter().any(|d| (d.abs() - 12.0).abs() > 1e-3);
    assert!(!flipped && !drifted, "repeated solves are unstable: {seen:?}");
}

/// A to B 10, B to C 10 and A to C 0 along X, drawn A = 0, B = 10, C = 20: C has to come back onto A, the B to C
/// dimension changing sides. Reported behaviour: the side of an axis dimension acted as a hard constraint and the chain
/// stayed unsolved.
#[test]
fn a_chain_that_needs_an_axis_distance_to_change_sides_is_solved() {
    let mut s = Sketch::new(PLACES[0]);
    let first = s.fixed(Point2 { x: 0.0, y: 0.0 });
    let middle = s.free(Point2 { x: 10.0, y: 0.0 });
    let last = s.free(Point2 { x: 20.0, y: 0.0 });
    let along_x = |from, to, mm| SolverConstraint::Distance {
        between: LineKeys { from, to },
        along: DistanceAxis::AlongX,
        value: Length::mm(mm),
    };
    s.hold(along_x(first, middle, 10.0));
    s.hold(along_x(middle, last, 10.0));
    s.hold(along_x(first, last, 0.0));
    let points = points_of(&solve(&s.problem, &whole(1)));
    let x = |k: usize| points[k].x;
    let mut failures = Vec::new();
    if ((x(0) - x(1)).abs() - 10.0).abs() > 1e-3 {
        failures.push(format!("A to B {:.4}, wants 10", (x(0) - x(1)).abs()));
    }
    if ((x(1) - x(2)).abs() - 10.0).abs() > 1e-3 {
        failures.push(format!("B to C {:.4}, wants 10", (x(1) - x(2)).abs()));
    }
    if (x(0) - x(2)).abs() > 1e-3 {
        failures.push(format!("A to C {:.4}, wants 0", (x(0) - x(2)).abs()));
    }
    assert!(failures.is_empty(), "the chain A {}, B {}, C {}:\n  {}", x(0), x(1), x(2), failures.join("\n  "));
}
