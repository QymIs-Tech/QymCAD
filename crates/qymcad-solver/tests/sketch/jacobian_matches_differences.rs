//! The analytic rows of every constraint kind against central differences of their own values, on a sketch that does
//! not hold yet: a wrong derivative is the quietest fault there is - a solve converges a little worse, and a 130 mm
//! dimension lands at 129.99900. Every point of a case is an unknown, so a row is differentiated by every point it
//! reads.

use qymcad_solver::sketch::{Fixedness, RunAt, SketchProblem, Unknown, constraint_rows, constraint_rows_at};

use crate::fixtures::{PLACES, Sketch};
use qymcad_curve2::{Closure, Winding};
use qymcad_math::Point2;
use qymcad_solver::sketch::{ArcKeys, CurveVar, EllipseKeys, LineKeys, SolverConstraint, SplineVar};

use crate::row_kind_matrix::{Case, all_cases};

/// The step of the differences, relative to the unknown.
const STEP: f64 = 1e-6;

fn nudged(problem: &SketchProblem, unknown: Unknown, by: f64) -> SketchProblem {
    let mut out = problem.clone();
    match unknown {
        Unknown::X(key) => out.points.iter_mut().filter(|p| p.key == key).for_each(|p| p.at.x += by),
        Unknown::Y(key) => out.points.iter_mut().filter(|p| p.key == key).for_each(|p| p.at.y += by),
        Unknown::Radius(centre) => {
            out.radii.iter_mut().filter(|r| r.centre == centre).for_each(|r| r.value.mm += by);
        }
    }
    out
}

fn value_of(problem: &SketchProblem, unknown: Unknown) -> f64 {
    match unknown {
        Unknown::X(key) => problem.points.iter().find(|p| p.key == key).map_or(0.0, |p| p.at.x),
        Unknown::Y(key) => problem.points.iter().find(|p| p.key == key).map_or(0.0, |p| p.at.y),
        Unknown::Radius(centre) => problem.radii.iter().find(|r| r.centre == centre).map_or(0.0, |r| r.value.mm),
    }
}

#[test]
fn every_row_kind_has_the_derivatives_of_its_values() {
    let mut failures = Vec::new();
    for case in all_cases().into_iter().chain(curve_pairs()) {
        let mut sketch = Sketch::new(PLACES[0]);
        (case.build)(&mut sketch);
        let mut problem = sketch.problem;
        // every point is an unknown here, those the case holds fixed too: the row of a curve is differentiated by its
        // own points - the nodes of a spline, the axes of an ellipse, the centre of a circle - not only by the point
        // held on it
        problem.points.iter_mut().for_each(|p| p.fixed = Fixedness::Free);
        let rows = constraint_rows(&problem);
        let dense = rows.jacobian.to_dense();
        assert!(!rows.unknowns.is_empty(), "{}: a case with no unknown checks nothing", case.name);
        for (column, unknown) in rows.unknowns.iter().enumerate() {
            let h = STEP * value_of(&problem, *unknown).abs().max(1.0);
            // the run is nudged, its start is not: what a row weighs by where its run began stays as it was
            let up = constraint_rows_at(RunAt { problem: &nudged(&problem, *unknown, h), start: &problem }).values;
            let down = constraint_rows_at(RunAt { problem: &nudged(&problem, *unknown, -h), start: &problem }).values;
            for (row, (u, d)) in up.iter().zip(&down).enumerate() {
                let numeric = (u - d) / (2.0 * h);
                let place = qymcad_math::linalg::Place { row, column };
                let analytic = dense.get(place).unwrap_or(0.0);
                let scale = numeric.abs().max(analytic.abs()).max(1.0);
                if (numeric - analytic).abs() / scale > 1e-5 {
                    failures
                        .push(format!("{} row {row} by {unknown:?}: {analytic:.9} against {numeric:.9}", case.name));
                }
            }
        }
    }
    assert!(failures.is_empty(), "derivatives differ:\n  {}", failures.join("\n  "));
}

/// A spline open through `at`, its nodes points of `s`.
fn spline(s: &mut Sketch, at: [Point2; 3]) -> CurveVar {
    let nodes = at.map(|p| s.free(p)).to_vec();
    CurveVar::Spline(SplineVar { nodes, handles: vec![None; 3], closure: Closure::Open })
}

/// An ellipse about the origin of half axes 10 along X and 5 along Y, its points points of `s`.
fn ellipse(s: &mut Sketch) -> CurveVar {
    let ellipse = EllipseKeys {
        centre: s.free(Point2 { x: 0.0, y: 0.0 }),
        major: s.free(Point2 { x: 10.0, y: 0.0 }),
        minor: s.free(Point2 { x: 0.0, y: 5.0 }),
    };
    CurveVar::Ellipse { ellipse, span: None }
}

/// The pairs of curves whose rows the matrix of kinds does not hold, checked here by their derivatives alone: the
/// distance of a circle to a spline and of an arc to an ellipse, the touching of a line and an ellipse, and a touching
/// held at the end of a line that starts a spline.
fn curve_pairs() -> Vec<Case> {
    vec![
        Case {
            name: "curve distance of a circle to a spline",
            freedom: 0,
            power: 1,
            build: |s| {
                let centre = s.free(Point2 { x: 10.3, y: 14.7 });
                s.radius(centre, 2.35);
                let to = spline(s, [Point2 { x: 0.1, y: 0.2 }, Point2 { x: 10.4, y: 5.3 }, Point2 { x: 20.7, y: 0.6 }]);
                let value = s.length(3.0);
                s.hold(SolverConstraint::CurveDistance { from: CurveVar::Circle { centre }, to, value });
            },
        },
        Case {
            name: "curve distance of an arc to an ellipse",
            freedom: 0,
            power: 1,
            build: |s| {
                let arc = ArcKeys {
                    centre: s.free(Point2 { x: 0.2, y: 14.1 }),
                    start: s.free(Point2 { x: 2.1, y: 15.3 }),
                    end: s.free(Point2 { x: -1.7, y: 15.6 }),
                    winding: Winding::CounterClockwise,
                };
                let to = ellipse(s);
                let value = s.length(4.0);
                s.hold(SolverConstraint::CurveDistance { from: CurveVar::Arc(arc), to, value });
            },
        },
        Case {
            name: "tangent curves of a line and an ellipse",
            freedom: 0,
            power: 1,
            build: |s| {
                let line =
                    LineKeys { from: s.free(Point2 { x: -12.3, y: 5.4 }), to: s.free(Point2 { x: 11.9, y: 5.7 }) };
                let second = ellipse(s);
                s.hold(SolverConstraint::TangentCurves {
                    first: CurveVar::Line(line),
                    second,
                    near: None,
                    at_end: None,
                });
            },
        },
        Case {
            name: "tangent curves at an end",
            freedom: 0,
            power: 1,
            build: |s| {
                let from = s.free(Point2 { x: -9.8, y: 0.3 });
                let end = s.free(Point2 { x: 0.1, y: 0.2 });
                let nodes = vec![end, s.free(Point2 { x: 10.4, y: 5.3 }), s.free(Point2 { x: 20.7, y: 0.6 })];
                let second = CurveVar::Spline(SplineVar { nodes, handles: vec![None; 3], closure: Closure::Open });
                s.hold(SolverConstraint::TangentCurves {
                    first: CurveVar::Line(LineKeys { from, to: end }),
                    second,
                    near: None,
                    at_end: Some(end),
                });
            },
        },
    ]
}
