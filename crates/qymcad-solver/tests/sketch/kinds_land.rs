//! EVERY CONSTRAINT KIND LANDS THE GEOMETRY WHERE IT SAYS, not only to a small residual: a midpoint between (0, 0)
//! and (10, 0) stands at (5, 0), a point mirrored about x = 5 from (3, 2) at (7, 2), a 20 mm dimension leaves its
//! line 20 mm long to 1e-9. Each case is the input a released probe drew and the place it read after the solve;
//! failures are gathered and reported together.

use core::f64::consts::PI;

use qymcad_curve2::Segment2;
use qymcad_curve2::Winding;
use qymcad_math::{Angle, Length, Point2};
use qymcad_solver::sketch::{
    ArcKeys, DiagnosisMemo, DistanceAxis, LineKeys, PointKey, ReadValue, Rim, RimSide, Role, SketchProblem,
    SketchResult, SolvedGeometry, SolverConstraint, Touch, diagnose, residuals, solve,
};

use crate::fixtures::{PLACES, Sketch, answered, whole};

/// The points and the centres of radii a case reads after the solve, in the order its check names them.
struct Watched {
    points: Vec<PointKey>,
    centres: Vec<PointKey>,
}

/// Where the watched points and radii came to.
struct Landed {
    points: Vec<Point2>,
    radii: Vec<f64>,
}

/// A case: how it is drawn and what must hold of where it landed.
struct Case {
    name: &'static str,
    build: fn(&mut Sketch) -> Watched,
    check: fn(&Landed) -> Vec<String>,
}

/// A number read after the solve and the number the released probe asked for.
struct Expect {
    what: &'static str,
    got: f64,
    want: f64,
    within: f64,
}

fn off(expect: &Expect) -> Option<String> {
    let miss = (expect.got - expect.want).abs();
    (miss.is_nan() || miss > expect.within)
        .then(|| format!("{} is {:.12}, wants {} within {:.0e}", expect.what, expect.got, expect.want, expect.within))
}

fn misses(expects: &[Expect]) -> Vec<String> {
    expects.iter().filter_map(off).collect()
}

/// How far a point stands from the origin.
fn reach(point: Point2) -> f64 {
    point.to_vec().length()
}

fn landed(problem: &SketchProblem, geometry: &SolvedGeometry, watched: &Watched) -> Landed {
    let point = |key: &PointKey| {
        let at = problem.points.iter().position(|p| p.key == *key).expect("a watched point is in the problem");
        geometry.points[at]
    };
    let radius = |centre: &PointKey| {
        let at = problem.radii.iter().position(|r| r.centre == *centre).expect("a watched radius is in the problem");
        geometry.radii[at].mm
    };
    Landed { points: watched.points.iter().map(point).collect(), radii: watched.centres.iter().map(radius).collect() }
}

/// A circle of the sketch: its centre, its radius as an unknown, and its radius held by a dimension.
fn sized_circle(s: &mut Sketch, centre: PointKey, radius: f64) {
    s.radius(centre, radius);
    let value = s.length(radius);
    s.hold(SolverConstraint::Radius { centre, value });
}

/// An arc as the translator lays it: its radius an unknown keyed by its centre, both ends held on its circle.
fn arc(s: &mut Sketch, arc: ArcKeys, radius: f64) {
    s.radius(arc.centre, radius);
    for end in [arc.start, arc.end] {
        s.with_role(SolverConstraint::PointOnCircle { point: end, centre: arc.centre }, Role::Intrinsic);
    }
}

#[expect(clippy::too_many_lines, reason = "a table: one entry per released case")]
fn cases() -> Vec<Case> {
    vec![
        Case {
            name: "horizontal and distance 20",
            build: |s| {
                let start = s.fixed(Point2 { x: 0.0, y: 0.0 });
                let end = s.free(Point2 { x: 10.0, y: 2.0 });
                s.hold(SolverConstraint::Horizontal(LineKeys { from: start, to: end }));
                let value = s.length(20.0);
                s.hold(SolverConstraint::Distance {
                    between: LineKeys { from: start, to: end },
                    along: DistanceAxis::Direct,
                    value,
                });
                Watched { points: vec![start, end], centres: vec![] }
            },
            check: |l| {
                misses(&[
                    Expect { what: "end y", got: l.points[1].y, want: 0.0, within: 1e-9 },
                    Expect { what: "length", got: l.points[0].distance(l.points[1]), want: 20.0, within: 1e-9 },
                ])
            },
        },
        Case {
            name: "angle 90 keeps the length of its arm",
            build: |s| {
                let vertex = s.fixed(Point2 { x: 0.0, y: 0.0 });
                let first_arm = s.fixed(Point2 { x: 10.0, y: 0.0 });
                let second_arm = s.free(Point2 { x: 8.0, y: 3.0 });
                let value = Angle::degrees(90.0);
                s.hold(SolverConstraint::Angle { vertex, first_arm, second_arm, value });
                Watched { points: vec![second_arm], centres: vec![] }
            },
            check: |l| {
                misses(&[
                    Expect { what: "arm x (BA . BC = 0)", got: l.points[0].x, want: 0.0, within: 1e-6 },
                    Expect { what: "arm length", got: reach(l.points[0]), want: 73.0_f64.sqrt(), within: 5e-2 },
                ])
            },
        },
        Case {
            name: "collinear lays the free pair on the line and keeps its length",
            build: |s| {
                let held =
                    LineKeys { from: s.fixed(Point2 { x: 0.0, y: 0.0 }), to: s.fixed(Point2 { x: 10.0, y: 0.0 }) };
                let laid = LineKeys { from: s.free(Point2 { x: 5.0, y: 4.0 }), to: s.free(Point2 { x: 8.0, y: 4.0 }) };
                s.hold(SolverConstraint::Collinear { first: held, second: laid });
                Watched { points: vec![laid.from, laid.to], centres: vec![] }
            },
            check: |l| {
                misses(&[
                    Expect { what: "first y", got: l.points[0].y, want: 0.0, within: 1e-6 },
                    Expect { what: "second y", got: l.points[1].y, want: 0.0, within: 1e-6 },
                    Expect { what: "length", got: l.points[0].distance(l.points[1]), want: 3.0, within: 1e-6 },
                ])
            },
        },
        Case {
            name: "midpoint",
            build: |s| {
                let of = LineKeys { from: s.fixed(Point2 { x: 0.0, y: 0.0 }), to: s.fixed(Point2 { x: 10.0, y: 0.0 }) };
                let point = s.free(Point2 { x: 3.0, y: 5.0 });
                s.hold(SolverConstraint::Midpoint { point, of });
                Watched { points: vec![point], centres: vec![] }
            },
            check: |l| {
                misses(&[
                    Expect { what: "x", got: l.points[0].x, want: 5.0, within: 1e-9 },
                    Expect { what: "y", got: l.points[0].y, want: 0.0, within: 1e-9 },
                ])
            },
        },
        Case {
            name: "tangent line to a circle of radius 5",
            build: |s| {
                let centre = s.fixed(Point2 { x: 0.0, y: 0.0 });
                sized_circle(s, centre, 5.0);
                let touching =
                    LineKeys { from: s.free(Point2 { x: 8.0, y: 5.0 }), to: s.free(Point2 { x: 8.0, y: -5.0 }) };
                s.hold(SolverConstraint::TangentLine { line: touching, centre });
                Watched { points: vec![centre, touching.from, touching.to], centres: vec![] }
            },
            check: |l| {
                let gap = Segment2 { from: l.points[1], to: l.points[2] }.line_distance(l.points[0]);
                misses(&[Expect { what: "centre from the line", got: gap, want: 5.0, within: 1e-6 }])
            },
        },
        Case {
            name: "symmetric about x = 5",
            build: |s| {
                let mirrored = s.fixed(Point2 { x: 3.0, y: 2.0 });
                let point = s.free(Point2 { x: 8.0, y: 4.0 });
                let axis =
                    LineKeys { from: s.fixed(Point2 { x: 5.0, y: -10.0 }), to: s.fixed(Point2 { x: 5.0, y: 10.0 }) };
                s.hold(SolverConstraint::Symmetric { pair: LineKeys { from: mirrored, to: point }, axis });
                Watched { points: vec![point], centres: vec![] }
            },
            check: |l| {
                misses(&[
                    Expect { what: "x", got: l.points[0].x, want: 7.0, within: 1e-9 },
                    Expect { what: "y", got: l.points[0].y, want: 2.0, within: 1e-9 },
                ])
            },
        },
        Case {
            name: "image of a point turned a quarter about (10, 0)",
            build: |s| {
                let source = s.fixed(Point2 { x: 14.0, y: 0.0 });
                let image = s.free(Point2 { x: 3.0, y: -2.0 });
                let map = qymcad_curve2::Map2::turn(Point2 { x: 10.0, y: 0.0 }, Angle::degrees(90.0));
                s.hold(SolverConstraint::Image { source, image, map });
                Watched { points: vec![image], centres: vec![] }
            },
            check: |l| {
                misses(&[
                    Expect { what: "x", got: l.points[0].x, want: 10.0, within: 1e-9 },
                    Expect { what: "y", got: l.points[0].y, want: 4.0, within: 1e-9 },
                ])
            },
        },
        Case {
            name: "source moved by its image shifted 25 along X",
            build: |s| {
                let source = s.free(Point2 { x: 1.0, y: 1.0 });
                let image = s.fixed(Point2 { x: 30.0, y: 5.0 });
                let map = qymcad_curve2::Map2::shift(qymcad_math::Vec2 { x: 25.0, y: 0.0 });
                s.hold(SolverConstraint::Image { source, image, map });
                Watched { points: vec![source], centres: vec![] }
            },
            check: |l| {
                misses(&[
                    Expect { what: "x", got: l.points[0].x, want: 5.0, within: 1e-9 },
                    Expect { what: "y", got: l.points[0].y, want: 5.0, within: 1e-9 },
                ])
            },
        },
        Case {
            name: "point on a slanted line",
            build: |s| {
                let on =
                    LineKeys { from: s.fixed(Point2 { x: 0.0, y: 0.0 }), to: s.fixed(Point2 { x: 10.0, y: 10.0 }) };
                let point = s.free(Point2 { x: 8.0, y: 2.0 });
                s.hold(SolverConstraint::PointOnLine { point, line: on });
                Watched { points: vec![point], centres: vec![] }
            },
            check: |l| misses(&[Expect { what: "x - y", got: l.points[0].x - l.points[0].y, want: 0.0, within: 1e-9 }]),
        },
        Case {
            name: "distance 8 from a line, on the side the point stands",
            build: |s| {
                let from =
                    LineKeys { from: s.fixed(Point2 { x: 0.0, y: 0.0 }), to: s.fixed(Point2 { x: 10.0, y: 0.0 }) };
                let point = s.free(Point2 { x: 5.0, y: 3.0 });
                let value = s.length(8.0);
                s.hold(SolverConstraint::DistanceToLine { point, line: from, value });
                Watched { points: vec![point], centres: vec![] }
            },
            check: |l| misses(&[Expect { what: "y", got: l.points[0].y, want: 8.0, within: 1e-9 }]),
        },
        Case {
            name: "distance 5 from a line keeps a point started at 1 above it",
            build: |s| {
                let from =
                    LineKeys { from: s.fixed(Point2 { x: -10.0, y: 0.0 }), to: s.fixed(Point2 { x: 10.0, y: 0.0 }) };
                let point = s.free(Point2 { x: 3.0, y: 1.0 });
                let value = s.length(5.0);
                s.hold(SolverConstraint::DistanceToLine { point, line: from, value });
                Watched { points: vec![point], centres: vec![] }
            },
            check: |l| misses(&[Expect { what: "y", got: l.points[0].y, want: 5.0, within: 1e-9 }]),
        },
        Case {
            name: "distance along x 20 leaves y free",
            build: |s| {
                let start = s.fixed(Point2 { x: 0.0, y: 0.0 });
                let end = s.free(Point2 { x: 6.0, y: 8.0 });
                let value = s.length(20.0);
                s.hold(SolverConstraint::Distance {
                    between: LineKeys { from: start, to: end },
                    along: DistanceAxis::AlongX,
                    value,
                });
                Watched { points: vec![end], centres: vec![] }
            },
            check: |l| misses(&[Expect { what: "|dx|", got: l.points[0].x.abs(), want: 20.0, within: 1e-9 }]),
        },
        Case {
            name: "distance along y 15",
            build: |s| {
                let start = s.fixed(Point2 { x: 0.0, y: 0.0 });
                let end = s.free(Point2 { x: 6.0, y: 8.0 });
                let value = s.length(15.0);
                s.hold(SolverConstraint::Distance {
                    between: LineKeys { from: start, to: end },
                    along: DistanceAxis::AlongY,
                    value,
                });
                Watched { points: vec![end], centres: vec![] }
            },
            check: |l| misses(&[Expect { what: "|dy|", got: l.points[0].y.abs(), want: 15.0, within: 1e-9 }]),
        },
        Case {
            name: "a diameter of 30 sets the radius 15",
            build: |s| {
                let centre = s.fixed(Point2 { x: 0.0, y: 0.0 });
                s.radius(centre, 5.0);
                let value = s.length(15.0);
                s.hold(SolverConstraint::Radius { centre, value });
                Watched { points: vec![], centres: vec![centre] }
            },
            check: |l| misses(&[Expect { what: "radius", got: l.radii[0], want: 15.0, within: 1e-9 }]),
        },
        Case {
            name: "angle 45 between two lines from one corner",
            build: |s| {
                let corner = s.fixed(Point2 { x: 0.0, y: 0.0 });
                let level = s.fixed(Point2 { x: 10.0, y: 0.0 });
                let raised = s.free(Point2 { x: 10.0, y: 2.0 });
                let value = Angle::degrees(45.0);
                let first = LineKeys { from: corner, to: level };
                s.hold(SolverConstraint::AngleLines { first, second: LineKeys { from: corner, to: raised }, value });
                Watched { points: vec![raised], centres: vec![] }
            },
            check: |l| {
                let turn = l.points[0].to_vec().heading().to_degrees().abs();
                misses(&[Expect { what: "turn of the second line, deg", got: turn, want: 45.0, within: 1e-6 }])
            },
        },
        Case {
            name: "a tangent line 8 off sizes the circle to 8",
            build: |s| {
                let centre = s.fixed(Point2 { x: 0.0, y: 0.0 });
                s.radius(centre, 5.0);
                let touching =
                    LineKeys { from: s.fixed(Point2 { x: -10.0, y: 8.0 }), to: s.fixed(Point2 { x: 10.0, y: 8.0 }) };
                s.hold(SolverConstraint::TangentLine { line: touching, centre });
                Watched { points: vec![], centres: vec![centre] }
            },
            check: |l| misses(&[Expect { what: "radius", got: l.radii[0], want: 8.0, within: 1e-9 }]),
        },
        Case {
            name: "equal radius takes the dimensioned 5",
            build: |s| {
                let first = s.fixed(Point2 { x: 0.0, y: 0.0 });
                sized_circle(s, first, 5.0);
                let second = s.fixed(Point2 { x: 30.0, y: 0.0 });
                s.radius(second, 12.0);
                s.hold(SolverConstraint::EqualRadius { first, second });
                Watched { points: vec![], centres: vec![first, second] }
            },
            check: |l| {
                misses(&[
                    Expect { what: "first radius", got: l.radii[0], want: 5.0, within: 1e-9 },
                    Expect { what: "second radius", got: l.radii[1], want: 5.0, within: 1e-9 },
                ])
            },
        },
        Case {
            name: "an arc keeps both ends on one circle",
            build: |s| {
                let of = ArcKeys {
                    centre: s.fixed(Point2 { x: 0.0, y: 0.0 }),
                    start: s.fixed(Point2 { x: 10.0, y: 0.0 }),
                    end: s.free(Point2 { x: 0.0, y: 5.0 }),
                    winding: Winding::CounterClockwise,
                };
                arc(s, of, 10.0);
                Watched { points: vec![of.end], centres: vec![of.centre] }
            },
            check: |l| {
                misses(&[
                    Expect { what: "end from the centre", got: reach(l.points[0]), want: 10.0, within: 1e-9 },
                    Expect { what: "radius", got: l.radii[0], want: 10.0, within: 1e-9 },
                ])
            },
        },
        Case {
            name: "a tangent line 8 off sizes an arc to 8",
            build: |s| {
                let of = ArcKeys {
                    centre: s.fixed(Point2 { x: 0.0, y: 0.0 }),
                    start: s.free(Point2 { x: 5.0, y: 0.0 }),
                    end: s.free(Point2 { x: 0.0, y: 5.0 }),
                    winding: Winding::CounterClockwise,
                };
                arc(s, of, 5.0);
                let touching =
                    LineKeys { from: s.fixed(Point2 { x: -10.0, y: 8.0 }), to: s.fixed(Point2 { x: 10.0, y: 8.0 }) };
                s.hold(SolverConstraint::TangentLine { line: touching, centre: of.centre });
                Watched { points: vec![of.start], centres: vec![of.centre] }
            },
            check: |l| {
                misses(&[
                    Expect { what: "start from the centre", got: reach(l.points[0]), want: 8.0, within: 1e-9 },
                    Expect { what: "radius", got: l.radii[0], want: 8.0, within: 1e-9 },
                ])
            },
        },
        Case {
            name: "a point outside comes onto a circle of radius 10",
            build: |s| {
                let centre = s.fixed(Point2 { x: 0.0, y: 0.0 });
                sized_circle(s, centre, 10.0);
                let point = s.free(Point2 { x: 20.0, y: 0.0 });
                s.hold(SolverConstraint::PointOnCircle { point, centre });
                Watched { points: vec![point], centres: vec![] }
            },
            check: |l| misses(&[Expect { what: "distance", got: reach(l.points[0]), want: 10.0, within: 1e-9 }]),
        },
        Case {
            name: "concentric: r5 inside r8 is 16 across, each circle its own size",
            build: |s| {
                let outer = s.fixed(Point2 { x: 0.0, y: 0.0 });
                s.radius(outer, 8.0);
                let inner = s.free(Point2 { x: 30.0, y: 5.0 });
                s.radius(inner, 5.0);
                s.hold(SolverConstraint::Concentric { first: outer, second: inner });
                Watched { points: vec![inner], centres: vec![outer, inner] }
            },
            check: |l| {
                misses(&[
                    Expect { what: "inner centre x", got: l.points[0].x, want: 0.0, within: 1e-9 },
                    Expect { what: "inner centre y", got: l.points[0].y, want: 0.0, within: 1e-9 },
                    Expect { what: "width across", got: 2.0 * l.radii[0].max(l.radii[1]), want: 16.0, within: 1e-6 },
                    Expect { what: "inner radius", got: l.radii[1], want: 5.0, within: 1e-6 },
                ])
            },
        },
        Case {
            name: "external tangency stands the centres R1 + R2 = 5 apart",
            build: |s| {
                let first = s.fixed(Point2 { x: 0.0, y: 0.0 });
                sized_circle(s, first, 3.0);
                let second = s.free(Point2 { x: 10.0, y: 0.0 });
                sized_circle(s, second, 2.0);
                s.hold(SolverConstraint::TangentCircles { first, second, touch: Touch::Outside });
                Watched { points: vec![second], centres: vec![] }
            },
            check: |l| misses(&[Expect { what: "centre distance", got: reach(l.points[0]), want: 5.0, within: 1e-9 }]),
        },
        Case {
            name: "an arc tangent to a line holds when its radius goes from 2 to 3",
            build: |s| {
                let touching =
                    LineKeys { from: s.fixed(Point2 { x: 0.0, y: 0.0 }), to: s.fixed(Point2 { x: 10.0, y: 0.0 }) };
                let of = ArcKeys {
                    centre: s.free(Point2 { x: 10.0, y: 2.0 }),
                    start: s.free(Point2 { x: 10.0, y: 0.0 }),
                    end: s.free(Point2 { x: 10.0, y: 4.0 }),
                    winding: Winding::CounterClockwise,
                };
                arc(s, of, 2.0);
                s.hold(SolverConstraint::TangentLine { line: touching, centre: of.centre });
                let value = s.length(3.0);
                s.hold(SolverConstraint::Radius { centre: of.centre, value });
                Watched { points: vec![of.centre], centres: vec![] }
            },
            check: |l| {
                misses(&[
                    Expect { what: "centre x", got: l.points[0].x, want: 10.0, within: 2e-2 },
                    Expect { what: "centre from the line", got: l.points[0].y.abs(), want: 3.0, within: 1e-9 },
                ])
            },
        },
        Case {
            name: "a rim gap of 2 between radii 3 and 2 stands the centres 7 apart",
            build: |s| {
                let first = s.fixed(Point2 { x: 0.0, y: 0.0 });
                sized_circle(s, first, 3.0);
                let second = s.free(Point2 { x: 20.0, y: 0.0 });
                sized_circle(s, second, 2.0);
                let value = s.length(2.0);
                s.hold(SolverConstraint::EdgeDistance {
                    first: Rim { centre: first, side: RimSide::Near },
                    second: Rim { centre: second, side: RimSide::Near },
                    value,
                });
                Watched { points: vec![second], centres: vec![] }
            },
            check: |l| misses(&[Expect { what: "centre distance", got: reach(l.points[0]), want: 7.0, within: 1e-9 }]),
        },
        Case {
            name: "an arc length of 10 on radius 10 sweeps one radian",
            build: |s| {
                let of = ArcKeys {
                    centre: s.fixed(Point2 { x: 0.0, y: 0.0 }),
                    start: s.fixed(Point2 { x: 10.0, y: 0.0 }),
                    end: s.free(Point2 { x: 0.0, y: 10.0 }),
                    winding: Winding::CounterClockwise,
                };
                arc(s, of, 10.0);
                let value = s.length(10.0);
                s.hold(SolverConstraint::ArcLength { arc: of, value });
                Watched { points: vec![of.end], centres: vec![] }
            },
            check: |l| {
                let sweep = l.points[0].y.atan2(l.points[0].x).rem_euclid(2.0 * PI);
                misses(&[
                    Expect { what: "end radius", got: reach(l.points[0]), want: 10.0, within: 1e-9 },
                    Expect { what: "sweep, rad", got: sweep, want: 1.0, within: 1e-9 },
                ])
            },
        },
    ]
}

#[test]
fn every_constraint_kind_lands_the_geometry_where_the_released_probes_read_it() {
    let mut failures = Vec::new();
    for case in cases() {
        let mut sketch = Sketch::new(PLACES[0]);
        let watched = (case.build)(&mut sketch);
        let solution = solve(&sketch.problem, &whole(1));
        let SketchResult::Solved { geometry } = solution.result() else {
            failures.push(format!("{}: not solved, {:?}", case.name, solution.verdict()));
            continue;
        };
        let at = landed(&sketch.problem, geometry, &watched);
        failures.extend((case.check)(&at).into_iter().map(|miss| format!("{}: {miss}", case.name)));
    }
    assert!(failures.is_empty(), "the geometry did not land:\n  {}", failures.join("\n  "));
}

/// A regular hexagon as the polygon tool lays it (corners on the circle, every side equal to the first, the circle
/// sized 10), its centre then moved by (7, -3): it stays regular about the circle of radius 10.
#[test]
fn a_hexagon_moved_by_its_centre_stays_regular_on_its_circle() {
    let mut s = Sketch::new(PLACES[0]);
    let centre = s.free(Point2 { x: 7.0, y: -3.0 });
    s.radius(centre, 10.0);
    let corners: Vec<PointKey> = (0..6_u32)
        .map(|k| {
            let turn = f64::from(k) * PI / 3.0;
            s.free(Point2 { x: 10.0 * turn.cos(), y: 10.0 * turn.sin() })
        })
        .collect();
    for corner in &corners {
        s.with_role(SolverConstraint::PointOnCircle { point: *corner, centre }, Role::Intrinsic);
    }
    let side = |k: usize| LineKeys { from: corners[k], to: corners[(k + 1) % 6] };
    for k in 1..6 {
        s.with_role(SolverConstraint::EqualLength { first: side(0), second: side(k) }, Role::Intrinsic);
    }
    let value = s.length(10.0);
    s.hold(SolverConstraint::Radius { centre, value });
    let solution = solve(&s.problem, &whole(1));
    let SketchResult::Solved { geometry } = solution.result() else { panic!("{:?}", solution.verdict()) };
    let mut watched = corners.clone();
    watched.push(centre);
    let at = landed(&s.problem, geometry, &Watched { points: watched, centres: vec![centre] });
    let middle = at.points[6];
    let mut failures = Vec::new();
    for k in 0..6 {
        let length = at.points[k].distance(at.points[(k + 1) % 6]);
        failures.extend(off(&Expect { what: "side", got: length, want: 10.0, within: 1e-6 }));
        let spoke = at.points[k].distance(middle);
        failures.extend(off(&Expect { what: "corner radius", got: spoke, want: 10.0, within: 1e-6 }));
    }
    failures.extend(off(&Expect { what: "circle radius", got: at.radii[0], want: 10.0, within: 1e-9 }));
    assert!(failures.is_empty(), "the hexagon is not regular:\n  {}", failures.join("\n  "));
}

/// An ellipse of semi-axes 10 and 4 turned 30 deg, its semi-axes then laid at 20 and 8 by dimensions: its axes stay
/// square, take the sizes, and the major axis keeps its turn.
#[test]
fn an_ellipse_takes_its_semi_axes_and_keeps_its_turn() {
    let mut s = Sketch::new(PLACES[0]);
    let turn = 30.0_f64.to_radians();
    let centre = s.free(Point2 { x: 0.0, y: 0.0 });
    let major = s.free(Point2 { x: 10.0 * turn.cos(), y: 10.0 * turn.sin() });
    let minor = s.free(Point2 { x: -4.0 * turn.sin(), y: 4.0 * turn.cos() });
    let major_axis = LineKeys { from: centre, to: major };
    let minor_axis = LineKeys { from: centre, to: minor };
    s.with_role(SolverConstraint::Perpendicular { first: major_axis, second: minor_axis }, Role::Intrinsic);
    let free = diagnose(&s.problem, &solve(&s.problem, &whole(1)), &mut DiagnosisMemo::default()).freedom.free;
    assert_eq!(free, 5, "a free ellipse has five degrees of freedom");
    let width = s.length(20.0);
    s.hold(SolverConstraint::Distance { between: major_axis, along: DistanceAxis::Direct, value: width });
    let height = s.length(8.0);
    s.hold(SolverConstraint::Distance { between: minor_axis, along: DistanceAxis::Direct, value: height });
    let solution = solve(&s.problem, &whole(1));
    let SketchResult::Solved { geometry } = solution.result() else { panic!("{:?}", solution.verdict()) };
    let at = landed(&s.problem, geometry, &Watched { points: vec![centre, major, minor], centres: vec![] });
    let along = at.points[1] - at.points[0];
    let across = at.points[2] - at.points[0];
    let failures = misses(&[
        Expect { what: "major semi-axis", got: along.length(), want: 20.0, within: 1e-6 },
        Expect { what: "minor semi-axis", got: across.length(), want: 8.0, within: 1e-6 },
        Expect { what: "axes square (dot)", got: along.dot(across), want: 0.0, within: 1e-6 },
        Expect { what: "turn of the major axis, rad", got: along.heading().to_radians(), want: turn, within: 0.02 },
    ]);
    assert!(failures.is_empty(), "the ellipse:\n  {}", failures.join("\n  "));
}

/// A reference radius reads the radius the circle came to: 15 after a diameter of 30, whatever value it was given.
#[test]
fn a_reference_radius_reads_what_the_circle_came_to() {
    let mut s = Sketch::new(PLACES[0]);
    let centre = s.fixed(Point2 { x: 0.0, y: 0.0 });
    sized_circle(&mut s, centre, 15.0);
    let any = Length::mm(0.0);
    let reference = s.with_role(SolverConstraint::Radius { centre, value: any }, Role::Reference);
    let solution = solve(&s.problem, &whole(1));
    let SketchResult::Solved { geometry } = solution.result() else { panic!("{:?}", solution.verdict()) };
    let read = geometry.readings.iter().find(|r| r.key == reference).map(|r| r.value);
    let Some(ReadValue::Length(read)) = read else { panic!("no reading: {read:?}") };
    assert!((read.mm - 15.0).abs() < 1e-9, "the reference reads {}, the circle is 15", read.mm);
}

/// A dimension lands on its value to 1e-9 at 5, 40, 130 and 500 mm: a one-sided difference of a step of 1e-6 left a
/// 130 mm dimension at 129.99900.
#[test]
fn a_dimension_is_met_to_a_billionth_at_any_size() {
    let mut failures = Vec::new();
    for target in [5.0, 40.0, 130.0, 500.0] {
        let mut s = Sketch::new(PLACES[0]);
        let start = s.fixed(Point2 { x: 0.0, y: 0.0 });
        let end = s.free(Point2 { x: target * 0.6, y: 0.0 });
        s.hold(SolverConstraint::Horizontal(LineKeys { from: start, to: end }));
        s.hold(SolverConstraint::Distance {
            between: LineKeys { from: start, to: end },
            along: DistanceAxis::Direct,
            value: Length::mm(target),
        });
        let geometry = answered(&solve(&s.problem, &whole(1))).clone();
        let length = geometry.points[0].distance(geometry.points[1]);
        failures.extend(off(&Expect { what: "length", got: length, want: target, within: 1e-9 }));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n  "));
}

/// The upright sides of a rectangle `width` wide standing from `left` at x, `bottom` to `top`: its corners in the
/// order bottom left, bottom right, top right, top left, held level and upright.
struct Rectangle {
    left: f64,
    width: f64,
    bottom: f64,
    top: f64,
}

fn rectangle(s: &mut Sketch, at: &Rectangle) -> [PointKey; 4] {
    let right = at.left + at.width;
    let corners = [
        s.free(Point2 { x: at.left, y: at.bottom }),
        s.free(Point2 { x: right, y: at.bottom }),
        s.free(Point2 { x: right, y: at.top }),
        s.free(Point2 { x: at.left, y: at.top }),
    ];
    s.hold(SolverConstraint::Horizontal(LineKeys { from: corners[0], to: corners[1] }));
    s.hold(SolverConstraint::Vertical(LineKeys { from: corners[1], to: corners[2] }));
    s.hold(SolverConstraint::Horizontal(LineKeys { from: corners[2], to: corners[3] }));
    s.hold(SolverConstraint::Vertical(LineKeys { from: corners[3], to: corners[0] }));
    corners
}

/// A construction upright placed 130 mm left of the Y axis by a dimension and a rectangle collinear with it, drawn a
/// few microns off: everything lands on -130.000000000, or a cut leaves a film of a micron across a wall. A rectangle
/// 11 microns off a fixed upright at -130 comes onto it by collinearity alone.
#[test]
fn a_reference_line_and_a_rectangle_collinear_with_it_land_on_their_dimension() {
    let mut s = Sketch::new(PLACES[0]);
    let axis = LineKeys { from: s.fixed(Point2 { x: 0.0, y: 0.0 }), to: s.fixed(Point2 { x: 0.0, y: 1.0 }) };
    let guide =
        LineKeys { from: s.free(Point2 { x: -129.999, y: 25.0 }), to: s.free(Point2 { x: -129.9993, y: -234.0 }) };
    let corners = rectangle(&mut s, &Rectangle { left: -129.9991, width: 5.0001, bottom: -176.0, top: -36.0 });
    s.hold(SolverConstraint::Vertical(guide));
    let value = Length::mm(130.0);
    s.hold(SolverConstraint::DistanceToLine { point: guide.to, line: axis, value });
    s.hold(SolverConstraint::Collinear { first: guide, second: LineKeys { from: corners[0], to: corners[3] } });
    let solution = solve(&s.problem, &whole(1));
    let at = landed(
        &s.problem,
        answered(&solution),
        &Watched { points: vec![guide.from, guide.to, corners[0], corners[3]], centres: vec![] },
    );
    let mut failures = misses(&[
        Expect { what: "guide start x", got: at.points[0].x, want: -130.0, within: 1e-7 },
        Expect { what: "guide end x", got: at.points[1].x, want: -130.0, within: 1e-7 },
        Expect { what: "rectangle bottom left x", got: at.points[2].x, want: -130.0, within: 1e-6 },
        Expect { what: "rectangle top left x", got: at.points[3].x, want: -130.0, within: 1e-6 },
    ]);
    let worst = residuals(&s.problem, &solution).iter().map(|r| r.residual).fold(0.0, f64::max);
    failures.extend(off(&Expect { what: "worst residual", got: worst, want: 0.0, within: 1e-7 }));

    let mut fixed_guide = Sketch::new(PLACES[0]);
    let held = LineKeys {
        from: fixed_guide.fixed(Point2 { x: -130.0, y: 25.0 }),
        to: fixed_guide.fixed(Point2 { x: -130.0, y: -234.0 }),
    };
    let slot = rectangle(&mut fixed_guide, &Rectangle { left: -130.011, width: 5.0, bottom: -176.0, top: -36.0 });
    fixed_guide.hold(SolverConstraint::Collinear { first: held, second: LineKeys { from: slot[0], to: slot[3] } });
    let slot_at = landed(
        &fixed_guide.problem,
        answered(&solve(&fixed_guide.problem, &whole(1))),
        &Watched { points: vec![slot[0], slot[3]], centres: vec![] },
    );
    failures.extend(misses(&[
        Expect { what: "slot bottom left x", got: slot_at.points[0].x, want: -130.0, within: 1e-4 },
        Expect { what: "slot top left x", got: slot_at.points[1].x, want: -130.0, within: 1e-4 },
    ]));
    assert!(failures.is_empty(), "the film stays:\n  {}", failures.join("\n  "));
}

/// An upright held on the Y axis by one end and a pair at (10, 5) and (30, 25) made symmetric about it: the pair is
/// mirrored about x = 0 and the axis keeps its 40 mm. Reported behaviour: the axis was shrunk to a point at (0, 0).
#[test]
fn a_symmetry_moves_the_pair_and_keeps_its_axis() {
    let mut s = Sketch::new(PLACES[0]);
    let pair = LineKeys { from: s.free(Point2 { x: 10.0, y: 5.0 }), to: s.free(Point2 { x: 30.0, y: 25.0 }) };
    let mirror = LineKeys { from: s.free(Point2 { x: 0.0, y: -20.0 }), to: s.free(Point2 { x: 0.0, y: 20.0 }) };
    let y_axis = LineKeys { from: s.fixed(Point2 { x: 0.0, y: 0.0 }), to: s.fixed(Point2 { x: 0.0, y: 1.0 }) };
    s.hold(SolverConstraint::Vertical(mirror));
    s.hold(SolverConstraint::PointOnLine { point: mirror.from, line: y_axis });
    s.hold(SolverConstraint::Symmetric { pair, axis: mirror });
    let solution = solve(&s.problem, &whole(1));
    let SketchResult::Solved { geometry } = solution.result() else { panic!("{:?}", solution.verdict()) };
    let at = landed(
        &s.problem,
        geometry,
        &Watched { points: vec![pair.from, pair.to, mirror.from, mirror.to], centres: vec![] },
    );
    let failures = misses(&[
        Expect { what: "axis length", got: at.points[2].distance(at.points[3]), want: 40.0, within: 1e-3 },
        Expect { what: "x of the pair summed", got: at.points[0].x + at.points[1].x, want: 0.0, within: 1e-4 },
        Expect { what: "y of the pair apart", got: at.points[0].y - at.points[1].y, want: 0.0, within: 1e-4 },
    ]);
    assert!(failures.is_empty(), "{}", failures.join("\n  "));
}

/// A corner held by distances to both axes of the sketch that agree with where it stands: no conflict, and it stays.
#[test]
fn distances_to_the_axes_that_agree_are_no_conflict() {
    let mut s = Sketch::new(PLACES[0]);
    let x_axis = LineKeys { from: s.fixed(Point2 { x: 0.0, y: 0.0 }), to: s.fixed(Point2 { x: 1.0, y: 0.0 }) };
    let y_axis = LineKeys { from: x_axis.from, to: s.fixed(Point2 { x: 0.0, y: 1.0 }) };
    let corner = s.free(Point2 { x: 5.0, y: 3.0 });
    s.free(Point2 { x: 15.0, y: 3.0 });
    s.hold(SolverConstraint::DistanceToLine { point: corner, line: x_axis, value: Length::mm(3.0) });
    s.hold(SolverConstraint::DistanceToLine { point: corner, line: y_axis, value: Length::mm(-5.0) });
    let solution = solve(&s.problem, &whole(1));
    let diagnosis = diagnose(&s.problem, &solution, &mut DiagnosisMemo::default());
    assert!(diagnosis.conflicts.is_empty(), "distances to the axes conflict: {:?}", diagnosis.conflicts);
    let at = landed(&s.problem, answered(&solution), &Watched { points: vec![corner], centres: vec![] });
    let failures = misses(&[
        Expect { what: "x", got: at.points[0].x, want: 5.0, within: 1e-3 },
        Expect { what: "y", got: at.points[0].y, want: 3.0, within: 1e-3 },
    ]);
    assert!(failures.is_empty(), "{}", failures.join("\n  "));
}
