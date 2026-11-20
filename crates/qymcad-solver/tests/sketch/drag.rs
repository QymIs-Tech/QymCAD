//! WHAT A DRAG MOVES AND WHAT IT KEEPS, frame after frame, each frame solved from where the last one left the sketch:
//! a corner of a rectangle about a fixed centre resizes it about the centre, the corner across mirroring the one led;
//! a line touching a circle keeps touching it while an end of the line is led about; a reference radius of an arc reads
//! the arc after every frame.

use qymcad_math::{Angle, Length, Point2};
use qymcad_solver::sketch::{
    Budget, Drag, LineKeys, PointKey, ReadValue, Role, SizeHold, SketchProblem, SketchResult, SketchSolution,
    SolveRequest, SolverConstraint, residuals, solve,
};

use crate::fixtures::{NEVER, PLACES, Sketch, moved_to};
use crate::pool::budget;

/// One frame of a drag: the point led towards the pointer, the steps of a frame, sizes left free.
fn frame(point: PointKey, to: Point2) -> SolveRequest<'static> {
    SolveRequest {
        drag: Some(Drag { point, to }),
        budget: Budget { steps: Budget::FRAME_STEPS, clock: &NEVER },
        sizes: SizeHold::Free,
        threads: budget(1),
    }
}

fn settled(problem: &SketchProblem, solution: &SketchSolution) -> SketchProblem {
    let (SketchResult::Solved { geometry } | SketchResult::Unsolved { best: geometry, .. }) = solution.result();
    moved_to(problem, &geometry.points, &geometry.radii)
}

fn point_of(problem: &SketchProblem, key: PointKey) -> Point2 {
    problem.points.iter().find(|p| p.key == key).map(|p| p.at).expect("the point is in the problem")
}

/// The pointer at each frame of a gesture: from `from` towards `to` in `frames` steps.
struct Gesture {
    from: Point2,
    to: Point2,
    frames: u32,
}

impl Gesture {
    fn at(&self, k: u32) -> Point2 {
        self.from.lerp(self.to, f64::from(k) / f64::from(self.frames))
    }
}

#[test]
fn a_corner_of_a_rectangle_about_a_fixed_centre_resizes_it_about_the_centre() {
    let mut s = Sketch::new(PLACES[0]);
    let corners = [
        Point2 { x: -20.0, y: -15.0 },
        Point2 { x: 20.0, y: -15.0 },
        Point2 { x: 20.0, y: 15.0 },
        Point2 { x: -20.0, y: 15.0 },
    ]
    .map(|at| s.free(at));
    let level = Angle::degrees(0.0);
    let upright = Angle::degrees(90.0);
    let held = |side: LineKeys, angle: Angle| SolverConstraint::Orientation { side, angle };
    s.with_role(held(LineKeys { from: corners[0], to: corners[1] }, level), Role::Intrinsic);
    s.with_role(held(LineKeys { from: corners[1], to: corners[2] }, upright), Role::Intrinsic);
    s.with_role(held(LineKeys { from: corners[3], to: corners[2] }, level), Role::Intrinsic);
    s.with_role(held(LineKeys { from: corners[0], to: corners[3] }, upright), Role::Intrinsic);
    let centre = s.fixed(Point2 { x: 0.0, y: 0.0 });
    s.with_role(
        SolverConstraint::Midpoint { point: centre, of: LineKeys { from: corners[0], to: corners[2] } },
        Role::Intrinsic,
    );
    let gesture = Gesture { from: Point2 { x: 20.0, y: 15.0 }, to: Point2 { x: 30.0, y: 25.0 }, frames: 5 };
    let mut problem = s.problem.clone();
    let mut failures = Vec::new();
    for k in 1..=gesture.frames {
        let solution = solve(&problem, &frame(corners[2], gesture.at(k)));
        let worst = residuals(&problem, &solution).iter().map(|r| r.residual).fold(0.0, f64::max);
        problem = settled(&problem, &solution);
        let led = point_of(&problem, corners[2]);
        let across = point_of(&problem, corners[0]);
        if (led.x + across.x).abs() > 1e-9 || (led.y + across.y).abs() > 1e-9 {
            failures.push(format!("frame {k}: the corner across {across:?} does not mirror the led one {led:?}"));
        }
        if worst > 1e-9 {
            failures.push(format!("frame {k}: the rectangle is no rectangle, residual {worst:.3e}"));
        }
    }
    let last = point_of(&problem, corners[2]);
    assert!(last.x > 25.0 && last.y > 20.0, "the corner did not follow the pointer: {last:?}");
    assert!(failures.is_empty(), "resized about the centre:\n  {}", failures.join("\n  "));
}

#[test]
fn a_line_touching_a_circle_keeps_touching_it_while_an_end_is_led() {
    let mut s = Sketch::new(PLACES[0]);
    let centre = s.fixed(Point2 { x: 0.0, y: 0.0 });
    s.radius(centre, 10.0);
    s.hold(SolverConstraint::Radius { centre, value: Length::mm(10.0) });
    let touching = LineKeys { from: s.free(Point2 { x: -20.0, y: 10.0 }), to: s.free(Point2 { x: 20.0, y: 10.0 }) };
    s.hold(SolverConstraint::TangentLine { line: touching, centre });
    let gesture = Gesture { from: Point2 { x: 20.0, y: 10.0 }, to: Point2 { x: 15.0, y: 30.0 }, frames: 6 };
    let mut problem = s.problem.clone();
    let mut failures = Vec::new();
    for k in 1..=gesture.frames {
        problem = settled(&problem, &solve(&problem, &frame(touching.to, gesture.at(k))));
        let from = point_of(&problem, touching.from);
        let to = point_of(&problem, touching.to);
        let way = to - from;
        let gap = way.cross(Point2::ORIGIN - from).abs() / way.length();
        if (gap - 10.0).abs() > 1e-9 {
            failures.push(format!("frame {k}: the line stands {gap:.12} from the centre of a circle of 10"));
        }
    }
    assert!(failures.is_empty(), "the touching came undone:\n  {}", failures.join("\n  "));
}

#[test]
fn a_reference_radius_of_an_arc_reads_the_arc_after_every_frame() {
    let mut s = Sketch::new(PLACES[0]);
    let centre = s.fixed(Point2 { x: 0.0, y: 0.0 });
    let start = s.free(Point2 { x: 10.0, y: 0.0 });
    let end = s.free(Point2 { x: 0.0, y: 10.0 });
    s.radius(centre, 10.0);
    for point in [start, end] {
        s.with_role(SolverConstraint::PointOnCircle { point, centre }, Role::Intrinsic);
    }
    let reference = s.with_role(SolverConstraint::Radius { centre, value: Length::mm(10.0) }, Role::Reference);
    let gesture = Gesture { from: Point2 { x: 10.0, y: 0.0 }, to: Point2 { x: 25.0, y: 0.0 }, frames: 5 };
    let mut problem = s.problem.clone();
    let mut failures = Vec::new();
    for k in 1..=gesture.frames {
        let solution = solve(&problem, &frame(start, gesture.at(k)));
        let (SketchResult::Solved { geometry } | SketchResult::Unsolved { best: geometry, .. }) = solution.result();
        let read = geometry.readings.iter().find(|r| r.key == reference).map(|r| r.value);
        problem = settled(&problem, &solution);
        let arc = point_of(&problem, end).to_vec().length();
        let follows = if let Some(ReadValue::Length(radius)) = read { (radius.mm - arc).abs() < 1e-9 } else { false };
        if !follows {
            failures.push(format!("frame {k}: the reference reads {read:?}, the arc is {arc:.9}"));
        }
    }
    let grown = point_of(&problem, end).to_vec().length();
    assert!(grown > 15.0, "the arc did not grow with its led end: {grown}");
    assert!(failures.is_empty(), "the reference radius lags:\n  {}", failures.join("\n  "));
}
