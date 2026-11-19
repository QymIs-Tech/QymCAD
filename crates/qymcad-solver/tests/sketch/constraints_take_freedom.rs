//! EACH CONSTRAINT A PERSON PUTS ON A TYPICAL PAIR solves, its rows hold, and it takes the freedom it owes: two
//! for a coincidence (the two ends stand in one place after), one for a horizontal, a vertical, a parallel, a
//! perpendicular, an equal and a tangent, two for a collinear pair on a held line, a concentric pair, a symmetry about
//! the Y axis and a midpoint of a held line; a point held where it is does not follow the pointer.
//!
//! The picking, the words of the status line and the refusals of a pair are the session's.

use qymcad_curve2::Segment2;
use qymcad_math::{Angle, Point2};
use qymcad_solver::sketch::{
    ConstraintKey, Drag, LineKeys, SketchResult, SolveRequest, SolverConstraint, freedom_taken, residuals, solve,
};

use crate::fixtures::{PLACES, Sketch, moved_to, whole};

/// A constraint a person puts on a typical pair, and the freedom it must take.
struct Taking {
    name: &'static str,
    build: fn(&mut Sketch) -> ConstraintKey,
    takes: u32,
}

/// The free line drawn between the ends of `at`.
fn free_line(s: &mut Sketch, at: Segment2) -> LineKeys {
    LineKeys { from: s.free(at.from), to: s.free(at.to) }
}

fn takings() -> Vec<Taking> {
    let mut all = takings_of_lines();
    all.extend(takings_of_circles_and_points());
    all
}

fn takings_of_lines() -> Vec<Taking> {
    vec![
        Taking {
            name: "coincident",
            takes: 2,
            build: |s| {
                let first = free_line(s, Segment2 { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 10.0, y: 0.0 } });
                let second =
                    free_line(s, Segment2 { from: Point2 { x: 12.0, y: 3.0 }, to: Point2 { x: 20.0, y: 8.0 } });
                s.hold(SolverConstraint::Coincident { first: first.to, second: second.from })
            },
        },
        Taking {
            name: "horizontal",
            takes: 1,
            build: |s| {
                let slanted =
                    free_line(s, Segment2 { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 10.0, y: 3.0 } });
                s.hold(SolverConstraint::Horizontal(slanted))
            },
        },
        Taking {
            name: "vertical",
            takes: 1,
            build: |s| {
                let slanted =
                    free_line(s, Segment2 { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 3.0, y: 10.0 } });
                s.hold(SolverConstraint::Vertical(slanted))
            },
        },
        Taking {
            name: "parallel",
            takes: 1,
            build: |s| {
                let first = free_line(s, Segment2 { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 10.0, y: 1.0 } });
                let second = free_line(s, Segment2 { from: Point2 { x: 0.0, y: 5.0 }, to: Point2 { x: 9.0, y: 8.0 } });
                s.hold(SolverConstraint::Parallel { first, second })
            },
        },
        Taking {
            name: "perpendicular",
            takes: 1,
            build: |s| {
                let first = free_line(s, Segment2 { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 10.0, y: 1.0 } });
                let second =
                    free_line(s, Segment2 { from: Point2 { x: 12.0, y: 0.0 }, to: Point2 { x: 14.0, y: 8.0 } });
                s.hold(SolverConstraint::Perpendicular { first, second })
            },
        },
        Taking {
            name: "equal",
            takes: 1,
            build: |s| {
                let first = free_line(s, Segment2 { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 20.0, y: 0.0 } });
                let second = free_line(s, Segment2 { from: Point2 { x: 0.0, y: 5.0 }, to: Point2 { x: 5.0, y: 6.0 } });
                s.hold(SolverConstraint::EqualLength { first, second })
            },
        },
        Taking {
            name: "collinear, the first line held by both ends",
            takes: 2,
            build: |s| {
                let first =
                    LineKeys { from: s.fixed(Point2 { x: 0.0, y: 0.0 }), to: s.fixed(Point2 { x: 10.0, y: 0.0 }) };
                let second =
                    free_line(s, Segment2 { from: Point2 { x: 12.0, y: 2.0 }, to: Point2 { x: 20.0, y: 3.0 } });
                s.hold(SolverConstraint::Collinear { first, second })
            },
        },
    ]
}

fn takings_of_circles_and_points() -> Vec<Taking> {
    vec![
        Taking {
            name: "concentric",
            takes: 2,
            build: |s| {
                let first = s.free(Point2 { x: 0.0, y: 0.0 });
                let second = s.free(Point2 { x: 20.0, y: 3.0 });
                s.radius(first, 5.0);
                s.radius(second, 8.0);
                s.hold(SolverConstraint::Concentric { first, second })
            },
        },
        Taking {
            name: "tangent line to a circle",
            takes: 1,
            build: |s| {
                let centre = s.free(Point2 { x: 0.0, y: 0.0 });
                s.radius(centre, 10.0);
                let touching =
                    free_line(s, Segment2 { from: Point2 { x: -10.0, y: 15.0 }, to: Point2 { x: 10.0, y: 16.0 } });
                s.hold(SolverConstraint::TangentLine { line: touching, centre })
            },
        },
        Taking {
            name: "symmetry about the Y axis",
            takes: 2,
            build: |s| {
                let axis =
                    LineKeys { from: s.fixed(Point2 { x: 0.0, y: 0.0 }), to: s.fixed(Point2 { x: 0.0, y: 1.0 }) };
                let pair = free_line(s, Segment2 { from: Point2 { x: -8.0, y: 3.0 }, to: Point2 { x: 10.0, y: 6.0 } });
                s.hold(SolverConstraint::Symmetric { pair, axis })
            },
        },
        Taking {
            name: "image of a free point by a turn",
            takes: 2,
            build: |s| {
                let source = s.free(Point2 { x: 4.0, y: 1.0 });
                let image = s.free(Point2 { x: -2.0, y: 3.0 });
                let map = qymcad_curve2::Map2::turn(Point2 { x: 0.0, y: 0.0 }, Angle::degrees(60.0));
                s.hold(SolverConstraint::Image { source, image, map })
            },
        },
        Taking {
            name: "midpoint of a line held by both ends",
            takes: 2,
            build: |s| {
                let of = LineKeys { from: s.fixed(Point2 { x: 0.0, y: 0.0 }), to: s.fixed(Point2 { x: 20.0, y: 0.0 }) };
                let point = s.free(Point2 { x: 7.0, y: 4.0 });
                s.hold(SolverConstraint::Midpoint { point, of })
            },
        },
    ]
}

/// Each of the constraints a person puts on a pair solves, its rows hold, and it takes the freedom it owes.
#[test]
fn each_constraint_on_a_typical_pair_takes_its_freedom_and_holds() {
    let mut failures = Vec::new();
    for taking in takings() {
        let mut s = Sketch::new(PLACES[0]);
        let key = (taking.build)(&mut s);
        let solution = solve(&s.problem, &whole(1));
        let SketchResult::Solved { geometry } = solution.result() else {
            failures.push(format!("{}: not solved, {:?}", taking.name, solution.verdict()));
            continue;
        };
        let worst = residuals(&s.problem, &solution).iter().map(|r| r.residual).fold(0.0, f64::max);
        if worst > 1e-6 {
            failures.push(format!("{}: residual {worst:.3e}", taking.name));
        }
        let solved = moved_to(&s.problem, &geometry.points, &geometry.radii);
        let took = freedom_taken(&solved, key);
        if took != taking.takes {
            failures.push(format!("{}: took {took} freedoms, owes {}", taking.name, taking.takes));
        }
    }
    assert!(failures.is_empty(), "the constraints of a pair:\n  {}", failures.join("\n  "));
}

/// A point held where it is does not follow the pointer: a drag of a fixed point leaves it at (20, 0).
#[test]
fn a_fixed_point_does_not_follow_the_pointer() {
    let mut s = Sketch::new(PLACES[0]);
    let held = s.fixed(Point2 { x: 20.0, y: 0.0 });
    let other = s.free(Point2 { x: 0.0, y: 0.0 });
    s.hold(SolverConstraint::Horizontal(LineKeys { from: other, to: held }));
    let request = SolveRequest { drag: Some(Drag { point: held, to: Point2 { x: 35.0, y: 12.0 } }), ..whole(1) };
    let solution = solve(&s.problem, &request);
    let (SketchResult::Solved { geometry } | SketchResult::Unsolved { best: geometry, .. }) = solution.result();
    let stands = geometry.points[0];
    assert!(stands.distance(Point2 { x: 20.0, y: 0.0 }) < 1e-6, "the held point followed the pointer: {stands:?}");
}
