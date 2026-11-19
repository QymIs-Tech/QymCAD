//! Every constraint kind under every placement: solved, its geometry satisfied, the freedom it leaves counted the
//! same at any scale and far from the origin, and no conflict reported; again from a start a millionth off the
//! solution, where the rows nearly vanish; and a contradiction named as one.

use core::f64::consts::PI;

use qymcad_curve2::{Closure, Winding};
use qymcad_math::{Angle, Point2};
use qymcad_solver::sketch::{
    ArcKeys, CurveVar, DiagnosisMemo, DistanceAxis, EllipseKeys, LineKeys, Rim, RimSide, SketchResult, SolveVerdict,
    SolverConstraint, SplineVar, Touch, diagnose, residuals, solve,
};

use crate::fixtures::{PLACES, Place, Sketch, moved_to, whole};

/// A case of the matrix: how it is built, the freedom it leaves, and the power of a length its residual reads in
/// (0 for an angle, 1 for a length, 2 for a cross product of two lengths).
pub(crate) struct Case {
    pub(crate) name: &'static str,
    pub(crate) build: fn(&mut Sketch),
    pub(crate) freedom: u32,
    pub(crate) power: i32,
}

/// Every case of the matrix: one per constraint kind, two for the distance axes, and the variants of a kind whose row
/// reads another way - a circle touched from inside, an arc run clockwise, a distance and a touching read off a spline
/// or an ellipse, a point held on the curve of an ellipse.
#[expect(clippy::too_many_lines, reason = "a table: one entry per constraint kind")]
pub(crate) fn all_cases() -> Vec<Case> {
    vec![
        Case {
            name: "coincident",
            freedom: 0,
            power: 1,
            build: |s| {
                let (a, b) = (s.fixed(Point2 { x: 0.0, y: 0.0 }), s.free(Point2 { x: 1.0, y: 0.5 }));
                s.hold(SolverConstraint::Coincident { first: a, second: b });
            },
        },
        Case {
            name: "horizontal",
            freedom: 1,
            power: 1,
            build: |s| {
                let (a, b) = (s.fixed(Point2 { x: 0.0, y: 0.0 }), s.free(Point2 { x: 10.0, y: 1.0 }));
                s.hold(SolverConstraint::Horizontal(LineKeys { from: a, to: b }));
            },
        },
        Case {
            name: "vertical",
            freedom: 1,
            power: 1,
            build: |s| {
                let (a, b) = (s.fixed(Point2 { x: 0.0, y: 0.0 }), s.free(Point2 { x: 1.0, y: 10.0 }));
                s.hold(SolverConstraint::Vertical(LineKeys { from: a, to: b }));
            },
        },
        Case {
            name: "orientation",
            freedom: 1,
            power: 1,
            build: |s| {
                let (a, b) = (s.fixed(Point2 { x: 0.0, y: 0.0 }), s.free(Point2 { x: 10.0, y: 3.0 }));
                s.hold(SolverConstraint::Orientation {
                    side: LineKeys { from: a, to: b },
                    angle: Angle::degrees(30.0),
                });
            },
        },
        Case {
            name: "distance direct",
            freedom: 1,
            power: 1,
            build: |s| {
                let (a, b) = (s.fixed(Point2 { x: 0.0, y: 0.0 }), s.free(Point2 { x: 7.0, y: 7.0 }));
                let value = s.length(10.0);
                s.hold(SolverConstraint::Distance {
                    between: LineKeys { from: a, to: b },
                    along: DistanceAxis::Direct,
                    value,
                });
            },
        },
        Case {
            name: "distance along x",
            freedom: 1,
            power: 1,
            build: |s| {
                let (a, b) = (s.fixed(Point2 { x: 0.0, y: 0.0 }), s.free(Point2 { x: 10.0, y: 3.0 }));
                let value = s.length(12.0);
                s.hold(SolverConstraint::Distance {
                    between: LineKeys { from: a, to: b },
                    along: DistanceAxis::AlongX,
                    value,
                });
            },
        },
        Case {
            name: "distance along y",
            freedom: 1,
            power: 1,
            build: |s| {
                let (a, b) = (s.fixed(Point2 { x: 0.0, y: 0.0 }), s.free(Point2 { x: 3.0, y: 10.0 }));
                let value = s.length(8.0);
                s.hold(SolverConstraint::Distance {
                    between: LineKeys { from: a, to: b },
                    along: DistanceAxis::AlongY,
                    value,
                });
            },
        },
        Case {
            name: "edge distance",
            freedom: 3,
            power: 1,
            build: |s| {
                let (c1, c2) = (s.fixed(Point2 { x: 0.0, y: 0.0 }), s.free(Point2 { x: 10.0, y: 1.0 }));
                s.radius(c1, 2.0);
                s.radius(c2, 3.0);
                let value = s.length(15.0);
                s.hold(SolverConstraint::EdgeDistance {
                    first: Rim { centre: c1, side: RimSide::Far },
                    second: Rim { centre: c2, side: RimSide::Near },
                    value,
                });
            },
        },
        Case {
            name: "parallel",
            freedom: 1,
            power: 2,
            build: |s| {
                let (a, b, c, d) = (
                    s.fixed(Point2 { x: 0.0, y: 0.0 }),
                    s.fixed(Point2 { x: 10.0, y: 0.0 }),
                    s.fixed(Point2 { x: 0.0, y: 5.0 }),
                    s.free(Point2 { x: 10.0, y: 6.0 }),
                );
                s.hold(SolverConstraint::Parallel {
                    first: LineKeys { from: a, to: b },
                    second: LineKeys { from: c, to: d },
                });
            },
        },
        Case {
            name: "perpendicular",
            freedom: 1,
            power: 2,
            build: |s| {
                let (a, b, c, d) = (
                    s.fixed(Point2 { x: 0.0, y: 0.0 }),
                    s.fixed(Point2 { x: 10.0, y: 0.0 }),
                    s.fixed(Point2 { x: 0.0, y: 5.0 }),
                    s.free(Point2 { x: 2.0, y: 15.0 }),
                );
                s.hold(SolverConstraint::Perpendicular {
                    first: LineKeys { from: a, to: b },
                    second: LineKeys { from: c, to: d },
                });
            },
        },
        Case {
            name: "equal length",
            freedom: 1,
            power: 1,
            build: |s| {
                let (a, b, c, d) = (
                    s.fixed(Point2 { x: 0.0, y: 0.0 }),
                    s.fixed(Point2 { x: 10.0, y: 0.0 }),
                    s.fixed(Point2 { x: 0.0, y: 5.0 }),
                    s.free(Point2 { x: 3.0, y: 13.0 }),
                );
                s.hold(SolverConstraint::EqualLength {
                    first: LineKeys { from: a, to: b },
                    second: LineKeys { from: c, to: d },
                });
            },
        },
        Case {
            name: "collinear",
            freedom: 2,
            power: 1,
            build: |s| {
                let (a, b, c, d) = (
                    s.fixed(Point2 { x: 0.0, y: 0.0 }),
                    s.fixed(Point2 { x: 10.0, y: 0.0 }),
                    s.free(Point2 { x: 12.0, y: 1.0 }),
                    s.free(Point2 { x: 20.0, y: -1.0 }),
                );
                s.hold(SolverConstraint::Collinear {
                    first: LineKeys { from: a, to: b },
                    second: LineKeys { from: c, to: d },
                });
            },
        },
        Case {
            name: "angle",
            freedom: 1,
            power: 0,
            build: |s| {
                let (v, a, b) = (
                    s.fixed(Point2 { x: 0.0, y: 0.0 }),
                    s.fixed(Point2 { x: 10.0, y: 0.0 }),
                    s.free(Point2 { x: 5.0, y: 5.0 }),
                );
                s.hold(SolverConstraint::Angle { vertex: v, first_arm: a, second_arm: b, value: Angle::degrees(60.0) });
            },
        },
        Case {
            name: "angle lines",
            freedom: 1,
            power: 0,
            build: |s| {
                let (a, b, c, d) = (
                    s.fixed(Point2 { x: 0.0, y: 0.0 }),
                    s.fixed(Point2 { x: 10.0, y: 0.0 }),
                    s.fixed(Point2 { x: 0.0, y: 5.0 }),
                    s.free(Point2 { x: 5.0, y: 9.0 }),
                );
                s.hold(SolverConstraint::AngleLines {
                    first: LineKeys { from: a, to: b },
                    second: LineKeys { from: c, to: d },
                    value: Angle::degrees(45.0),
                });
            },
        },
        Case {
            name: "midpoint",
            freedom: 0,
            power: 1,
            build: |s| {
                let (a, b, p) = (
                    s.fixed(Point2 { x: 0.0, y: 0.0 }),
                    s.fixed(Point2 { x: 10.0, y: 4.0 }),
                    s.free(Point2 { x: 3.0, y: 3.0 }),
                );
                s.hold(SolverConstraint::Midpoint { point: p, of: LineKeys { from: a, to: b } });
            },
        },
        Case {
            name: "midpoint on arc",
            freedom: 0,
            power: 1,
            build: |s| {
                let (c, a, b, p) = (
                    s.fixed(Point2 { x: 0.0, y: 0.0 }),
                    s.fixed(Point2 { x: 10.0, y: 0.0 }),
                    s.fixed(Point2 { x: 0.0, y: 10.0 }),
                    s.free(Point2 { x: 6.0, y: 5.0 }),
                );
                let of = ArcKeys { centre: c, start: a, end: b, winding: Winding::CounterClockwise };
                s.hold(SolverConstraint::MidpointOnArc { point: p, of });
            },
        },
        Case {
            name: "tangent line",
            freedom: 0,
            power: 1,
            build: |s| {
                let (a, b, c) = (
                    s.fixed(Point2 { x: 0.0, y: 0.0 }),
                    s.fixed(Point2 { x: 10.0, y: 0.0 }),
                    s.fixed(Point2 { x: 5.0, y: 4.0 }),
                );
                s.radius(c, 3.0);
                s.hold(SolverConstraint::TangentLine { line: LineKeys { from: a, to: b }, centre: c });
            },
        },
        Case {
            name: "tangent circles",
            freedom: 1,
            power: 1,
            build: |s| {
                let (c1, c2) = (s.fixed(Point2 { x: 0.0, y: 0.0 }), s.fixed(Point2 { x: 10.0, y: 0.0 }));
                s.radius(c1, 3.0);
                s.radius(c2, 4.0);
                s.hold(SolverConstraint::TangentCircles { first: c1, second: c2, touch: Touch::Outside });
            },
        },
        Case {
            name: "symmetric",
            freedom: 0,
            power: 1,
            build: |s| {
                let (l1, l2, a, b) = (
                    s.fixed(Point2 { x: 0.0, y: 0.0 }),
                    s.fixed(Point2 { x: 0.0, y: 10.0 }),
                    s.fixed(Point2 { x: -3.0, y: 2.0 }),
                    s.free(Point2 { x: 4.0, y: 1.0 }),
                );
                s.hold(SolverConstraint::Symmetric {
                    pair: LineKeys { from: a, to: b },
                    axis: LineKeys { from: l1, to: l2 },
                });
            },
        },
        Case {
            name: "point on line",
            freedom: 1,
            power: 1,
            build: |s| {
                let (a, b, p) = (
                    s.fixed(Point2 { x: 0.0, y: 0.0 }),
                    s.fixed(Point2 { x: 10.0, y: 0.0 }),
                    s.free(Point2 { x: 3.0, y: 2.0 }),
                );
                s.hold(SolverConstraint::PointOnLine { point: p, line: LineKeys { from: a, to: b } });
            },
        },
        Case {
            name: "distance to line",
            freedom: 1,
            power: 1,
            build: |s| {
                let (a, b, p) = (
                    s.fixed(Point2 { x: 0.0, y: 0.0 }),
                    s.fixed(Point2 { x: 10.0, y: 0.0 }),
                    s.free(Point2 { x: 3.0, y: 2.0 }),
                );
                let value = s.length(5.0);
                s.hold(SolverConstraint::DistanceToLine { point: p, line: LineKeys { from: a, to: b }, value });
            },
        },
        Case {
            name: "radius",
            freedom: 0,
            power: 1,
            build: |s| {
                let c = s.fixed(Point2 { x: 0.0, y: 0.0 });
                s.radius(c, 3.0);
                let value = s.length(7.0);
                s.hold(SolverConstraint::Radius { centre: c, value });
            },
        },
        Case {
            name: "equal radius",
            freedom: 1,
            power: 1,
            build: |s| {
                let (c1, c2) = (s.fixed(Point2 { x: 0.0, y: 0.0 }), s.fixed(Point2 { x: 20.0, y: 0.0 }));
                s.radius(c1, 3.0);
                s.radius(c2, 5.0);
                s.hold(SolverConstraint::EqualRadius { first: c1, second: c2 });
            },
        },
        Case {
            name: "point on circle",
            freedom: 2,
            power: 1,
            build: |s| {
                let (c, p) = (s.fixed(Point2 { x: 0.0, y: 0.0 }), s.free(Point2 { x: 3.0, y: 1.0 }));
                s.radius(c, 5.0);
                s.hold(SolverConstraint::PointOnCircle { point: p, centre: c });
            },
        },
        Case {
            name: "concentric",
            freedom: 0,
            power: 1,
            build: |s| {
                let (a, b) = (s.fixed(Point2 { x: 0.0, y: 0.0 }), s.free(Point2 { x: 1.0, y: 1.0 }));
                s.hold(SolverConstraint::Concentric { first: a, second: b });
            },
        },
        Case {
            name: "point on ellipse",
            freedom: 1,
            power: 1,
            build: |s| {
                let (c, ma, mi, p) = (
                    s.fixed(Point2 { x: 0.0, y: 0.0 }),
                    s.fixed(Point2 { x: 10.0, y: 0.0 }),
                    s.fixed(Point2 { x: 0.0, y: 5.0 }),
                    s.free(Point2 { x: 6.0, y: 3.0 }),
                );
                s.hold(SolverConstraint::PointOnEllipse {
                    point: p,
                    ellipse: EllipseKeys { centre: c, major: ma, minor: mi },
                });
            },
        },
        Case {
            name: "point on spline",
            freedom: 1,
            power: 1,
            build: |s| {
                let nodes = vec![
                    s.fixed(Point2 { x: 0.0, y: 0.0 }),
                    s.fixed(Point2 { x: 10.0, y: 5.0 }),
                    s.fixed(Point2 { x: 20.0, y: 0.0 }),
                ];
                let p = s.free(Point2 { x: 10.0, y: 7.0 });
                let curve = CurveVar::Spline(SplineVar { nodes, handles: vec![None; 3], closure: Closure::Open });
                s.hold(SolverConstraint::PointOnCurve { point: p, curve });
            },
        },
        Case {
            name: "tangent curves",
            freedom: 0,
            power: 1,
            build: |s| {
                let (c, a, b) = (
                    s.fixed(Point2 { x: 0.0, y: 0.0 }),
                    s.fixed(Point2 { x: -10.0, y: 5.0 }),
                    s.fixed(Point2 { x: 10.0, y: 5.0 }),
                );
                s.radius(c, 3.0);
                s.hold(SolverConstraint::TangentCurves {
                    first: CurveVar::Circle { centre: c },
                    second: CurveVar::Line(LineKeys { from: a, to: b }),
                    near: None,
                    at_end: None,
                });
            },
        },
        Case {
            name: "curve distance",
            freedom: 1,
            power: 1,
            build: |s| {
                let (a, b, p) = (
                    s.fixed(Point2 { x: 0.0, y: 0.0 }),
                    s.fixed(Point2 { x: 10.0, y: 0.0 }),
                    s.free(Point2 { x: 3.0, y: 3.0 }),
                );
                let value = s.length(4.0);
                s.hold(SolverConstraint::CurveDistance {
                    from: CurveVar::Point { point: p },
                    to: CurveVar::Line(LineKeys { from: a, to: b }),
                    value,
                });
            },
        },
        Case {
            name: "arc length",
            freedom: 1,
            power: 1,
            build: |s| {
                let (c, a, b) = (
                    s.fixed(Point2 { x: 0.0, y: 0.0 }),
                    s.fixed(Point2 { x: 10.0, y: 0.0 }),
                    s.free(Point2 { x: 7.0, y: 7.0 }),
                );
                let value = s.length(10.0 * PI / 2.0);
                s.hold(SolverConstraint::ArcLength {
                    arc: ArcKeys { centre: c, start: a, end: b, winding: Winding::CounterClockwise },
                    value,
                });
            },
        },
        Case {
            name: "tangent circles inside",
            freedom: 1,
            power: 1,
            build: |s| {
                let outer = s.fixed(Point2 { x: 0.0, y: 0.0 });
                let inner = s.fixed(Point2 { x: 4.0, y: 0.0 });
                s.radius(outer, 8.0);
                s.radius(inner, 3.0);
                s.hold(SolverConstraint::TangentCircles { first: outer, second: inner, touch: Touch::Inside });
            },
        },
        Case {
            name: "arc length clockwise",
            freedom: 1,
            power: 1,
            build: |s| {
                let centre = s.fixed(Point2 { x: 0.0, y: 0.0 });
                let start = s.fixed(Point2 { x: 10.0, y: 0.0 });
                let end = s.free(Point2 { x: 7.0, y: -7.0 });
                let value = s.length(10.0 * PI / 2.0);
                s.hold(SolverConstraint::ArcLength {
                    arc: ArcKeys { centre, start, end, winding: Winding::Clockwise },
                    value,
                });
            },
        },
        Case {
            name: "point on curve of an ellipse",
            freedom: 1,
            power: 1,
            build: |s| {
                let ellipse = EllipseKeys {
                    centre: s.fixed(Point2 { x: 0.0, y: 0.0 }),
                    major: s.fixed(Point2 { x: 10.0, y: 0.0 }),
                    minor: s.fixed(Point2 { x: 0.0, y: 5.0 }),
                };
                let point = s.free(Point2 { x: 6.0, y: 3.0 });
                s.hold(SolverConstraint::PointOnCurve { point, curve: CurveVar::Ellipse { ellipse, span: None } });
            },
        },
        Case {
            name: "curve distance to a spline",
            freedom: 1,
            power: 1,
            build: |s| {
                let nodes = vec![
                    s.fixed(Point2 { x: 0.0, y: 0.0 }),
                    s.fixed(Point2 { x: 10.0, y: 5.0 }),
                    s.fixed(Point2 { x: 20.0, y: 0.0 }),
                ];
                let point = s.free(Point2 { x: 10.0, y: 9.0 });
                let value = s.length(3.0);
                s.hold(SolverConstraint::CurveDistance {
                    from: CurveVar::Point { point },
                    to: CurveVar::Spline(SplineVar { nodes, handles: vec![None; 3], closure: Closure::Open }),
                    value,
                });
            },
        },
        Case {
            name: "curve distance to an ellipse",
            freedom: 1,
            power: 1,
            build: |s| {
                let ellipse = EllipseKeys {
                    centre: s.fixed(Point2 { x: 0.0, y: 0.0 }),
                    major: s.fixed(Point2 { x: 10.0, y: 0.0 }),
                    minor: s.fixed(Point2 { x: 0.0, y: 5.0 }),
                };
                let point = s.free(Point2 { x: 0.0, y: 9.0 });
                let value = s.length(3.0);
                s.hold(SolverConstraint::CurveDistance {
                    from: CurveVar::Point { point },
                    to: CurveVar::Ellipse { ellipse, span: None },
                    value,
                });
            },
        },
        Case {
            name: "tangent curves of a circle and a spline",
            freedom: 0,
            power: 1,
            build: |s| {
                let nodes = vec![
                    s.fixed(Point2 { x: 0.0, y: 0.0 }),
                    s.fixed(Point2 { x: 10.0, y: 5.0 }),
                    s.fixed(Point2 { x: 20.0, y: 0.0 }),
                ];
                let centre = s.fixed(Point2 { x: 10.0, y: 12.0 });
                s.radius(centre, 5.0);
                s.hold(SolverConstraint::TangentCurves {
                    first: CurveVar::Circle { centre },
                    second: CurveVar::Spline(SplineVar { nodes, handles: vec![None; 3], closure: Closure::Open }),
                    near: None,
                    at_end: None,
                });
            },
        },
        Case {
            name: "tangent curves of a circle and an ellipse",
            freedom: 0,
            power: 1,
            build: |s| {
                let ellipse = EllipseKeys {
                    centre: s.fixed(Point2 { x: 0.0, y: 0.0 }),
                    major: s.fixed(Point2 { x: 10.0, y: 0.0 }),
                    minor: s.fixed(Point2 { x: 0.0, y: 5.0 }),
                };
                let centre = s.fixed(Point2 { x: 0.0, y: 9.0 });
                s.radius(centre, 3.0);
                s.hold(SolverConstraint::TangentCurves {
                    first: CurveVar::Circle { centre },
                    second: CurveVar::Ellipse { ellipse, span: None },
                    near: None,
                    at_end: None,
                });
            },
        },
    ]
}

/// Solves the case at `place` from `problem`, and lists what is wrong with the answer.
fn judge(
    case: &Case,
    place: Place,
    problem: &qymcad_solver::sketch::SketchProblem,
    failures: &mut Vec<String>,
) -> Option<qymcad_solver::sketch::SketchProblem> {
    let solution = solve(problem, &whole(1));
    let label = format!("{} / {}", case.name, place.name);
    let SketchResult::Solved { geometry } = solution.result() else {
        failures.push(format!("{label}: not solved, {:?}", solution.verdict()));
        return None;
    };
    let tolerance = 1e-6 * place.scale.powi(case.power);
    for r in residuals(problem, &solution) {
        if r.residual > tolerance {
            failures.push(format!("{label}: residual {:.3e} above {tolerance:.1e}", r.residual));
        }
    }
    let diagnosis = diagnose(problem, &solution, &mut DiagnosisMemo::default());
    if diagnosis.freedom.free != case.freedom {
        failures.push(format!("{label}: {} degrees of freedom, {} expected", diagnosis.freedom.free, case.freedom));
    }
    if !diagnosis.conflicts.is_empty() || !diagnosis.redundant.is_empty() {
        failures.push(format!("{label}: conflicts {:?}, redundant {:?}", diagnosis.conflicts, diagnosis.redundant));
    }
    Some(moved_to(problem, &geometry.points, &geometry.radii))
}

#[test]
fn every_constraint_kind_solves_and_counts_its_freedom_at_every_scale() {
    let mut failures = Vec::new();
    for case in all_cases() {
        for place in PLACES {
            let mut sketch = Sketch::new(place);
            (case.build)(&mut sketch);
            let Some(mut solved) = judge(&case, place, &sketch.problem, &mut failures) else { continue };
            // a start a millionth off the solution: the rows nearly vanish, the freedom must not change
            for point in &mut solved.points {
                point.at.x += 1e-6 * place.scale;
                point.at.y -= 1e-6 * place.scale;
            }
            let near = Place { name: "almost solved", ..place };
            judge(&case, near, &solved, &mut failures);
        }
    }
    assert!(failures.is_empty(), "the matrix fails:\n  {}", failures.join("\n  "));
}

#[test]
fn contradictory_constraints_are_named_as_one_conflict() {
    for place in PLACES {
        let mut s = Sketch::new(place);
        let (a, b) = (s.fixed(Point2 { x: 0.0, y: 0.0 }), s.free(Point2 { x: 10.0, y: 1.0 }));
        let level = s.hold(SolverConstraint::Horizontal(LineKeys { from: a, to: b }));
        let value = s.length(5.0);
        let rise = s.hold(SolverConstraint::Distance {
            between: LineKeys { from: a, to: b },
            along: DistanceAxis::AlongY,
            value,
        });
        let solution = solve(&s.problem, &whole(1));
        assert!(
            matches!(solution.verdict(), SolveVerdict::NotSolved { .. }),
            "{}: a level line asked to rise 5 is not solved, got {:?}",
            place.name,
            solution.verdict()
        );
        let diagnosis = diagnose(&s.problem, &solution, &mut DiagnosisMemo::default());
        assert_eq!(diagnosis.conflicts.len(), 1, "{}: one conflict, got {:?}", place.name, diagnosis.conflicts);
        let mut both = vec![level, rise];
        both.sort_unstable();
        assert_eq!(diagnosis.conflicts[0].constraints, both, "{}: the conflict names both", place.name);
    }
}

#[test]
fn a_repeated_constraint_is_redundant_and_no_conflict() {
    let mut s = Sketch::new(PLACES[0]);
    let (a, b) = (s.fixed(Point2 { x: 0.0, y: 0.0 }), s.free(Point2 { x: 10.0, y: 1.0 }));
    s.hold(SolverConstraint::Horizontal(LineKeys { from: a, to: b }));
    let again = s.hold(SolverConstraint::Horizontal(LineKeys { from: a, to: b }));
    let solution = solve(&s.problem, &whole(1));
    let diagnosis = diagnose(&s.problem, &solution, &mut DiagnosisMemo::default());
    assert!(diagnosis.conflicts.is_empty(), "consistent rows conflict: {:?}", diagnosis.conflicts);
    assert!(diagnosis.redundant.contains(&again), "the repeated row is redundant: {:?}", diagnosis.redundant);
    assert_eq!(diagnosis.freedom.free, 1);
    assert_eq!(diagnosis.freedom.redundant, 1);
}
