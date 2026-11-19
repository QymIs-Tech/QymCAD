//! The fits against points laid on known surfaces: the surface comes back, and degenerate points come back as `None`.

use qymcad_math::fit;
use qymcad_math::{Angle, AxisLine, Frame3, Plane, Point2, Point3, Unit3, Vec3, tol};

/// A known circle across a known axis: the centre, the axis direction and the radius.
struct Known {
    centre: Point3,
    axis: Unit3,
    radius: f64,
}

/// A named input of a fit: points or lines.
struct Case<T> {
    name: &'static str,
    input: Vec<T>,
}

fn tilted_axis() -> Option<Unit3> {
    Vec3 { x: 0.0, y: 1.0, z: 1.0 }.unit()
}

fn known() -> Option<Known> {
    Some(Known { centre: Point3 { x: 1.0, y: 2.0, z: 3.0 }, axis: tilted_axis()?, radius: 5.0 })
}

/// The frame across the known axis, at the known centre.
fn across(circle: &Known) -> Frame3 {
    Frame3::from_normal(Plane { origin: circle.centre, normal: circle.axis }, Angle::ZERO)
}

/// Points on the wall of the known cylinder, `count` of them a turn of `step` radians apart, at heights alternating
/// between +2 and -2 along the axis (so their mean height is the centre's).
fn wall_points(circle: &Known, step: f64) -> Vec<Point3> {
    let frame = across(circle);
    let mut points = Vec::new();
    let mut turn: f64 = 0.0;
    let mut height = 2.0;
    for _ in 0..6 {
        let rim = Point2 { x: circle.radius * turn.cos(), y: circle.radius * turn.sin() };
        points.push(frame.lift(rim) + circle.axis.get() * height);
        turn += step;
        height = -height;
    }
    points
}

/// The normal lines of the known cylinder at its wall points.
fn cylinder_normals(circle: &Known) -> Vec<AxisLine> {
    let axis = AxisLine { origin: circle.centre, direction: circle.axis };
    wall_points(circle, 0.9)
        .into_iter()
        .filter_map(|foot| (foot - axis.nearest(foot)).unit().map(|direction| AxisLine { origin: foot, direction }))
        .collect()
}

/// The normal lines of a cone about the known axis with its apex at the known centre and a half-angle of 0.4 rad.
fn cone_normals(circle: &Known) -> Vec<AxisLine> {
    let frame = across(circle);
    let half = 0.4_f64;
    let mut lines = Vec::new();
    let mut turn: f64 = 0.0;
    let mut height = 3.0;
    for _ in 0..7 {
        let out = frame.lift(Point2 { x: turn.cos(), y: turn.sin() }) - circle.centre;
        let foot = circle.centre + circle.axis.get() * height + out * (height * half.tan());
        if let Some(direction) = (out * half.cos() - circle.axis.get() * half.sin()).unit() {
            lines.push(AxisLine { origin: foot, direction });
        }
        turn += 0.9;
        height += 0.7;
    }
    lines
}

/// Points on a sphere of radius 7 about the known centre, spread over it.
fn sphere_points(centre: Point3) -> Vec<Point3> {
    let mut points = Vec::new();
    let mut k: f64 = 0.0;
    for _ in 0..9 {
        let d = Vec3 { x: k.cos(), y: k.sin() * (2.0 * k).cos(), z: k.sin() * (2.0 * k).sin() };
        points.push(centre + d * 7.0);
        k += 1.0;
    }
    points
}

#[test]
fn a_plane_comes_back_through_points_laid_on_it_with_the_normal_their_order_turns_about() {
    let normal = Vec3 { x: 1.0, y: 1.0, z: 1.0 }.unit().expect("a direction");
    let frame = Frame3::from_normal(Plane { origin: Point3 { x: 1.0, y: 2.0, z: 3.0 }, normal }, Angle::ZERO);
    let square = [
        Point2 { x: 0.0, y: 0.0 },
        Point2 { x: 4.0, y: 0.0 },
        Point2 { x: 4.0, y: 3.0 },
        Point2 { x: 0.0, y: 3.0 },
        Point2 { x: 2.0, y: 1.5 },
    ];
    let counter_clockwise: Vec<Point3> = square.iter().map(|p| frame.lift(*p)).collect();
    let clockwise: Vec<Point3> = counter_clockwise.iter().rev().copied().collect();
    let fitted = fit::plane(&counter_clockwise).expect("points on a plane");
    assert!(fitted.spread().mm <= tol::SAME_POINT.mm, "spread {:?}", fitted.spread());
    let found = fitted.plane();
    assert!(counter_clockwise.iter().all(|p| found.depth(*p).abs() <= tol::SAME_POINT.mm), "{found:?}");
    assert!(found.normal.get().cross(normal.get()).length() <= tol::PARALLEL.to_radians(), "{found:?}");
    assert!(found.normal.get().dot(normal.get()) > 0.0, "the normal follows the order of the points: {found:?}");
    let turned = fit::plane(&clockwise).expect("points on a plane").plane();
    assert!(turned.normal.get().cross(normal.get()).length() <= tol::PARALLEL.to_radians(), "{turned:?}");
    assert!(turned.normal.get().dot(normal.get()) < 0.0, "the reversed order turns the normal: {turned:?}");
}

#[test]
fn a_plane_is_refused_for_too_few_collinear_or_non_finite_points() {
    let line: Vec<Point3> = [0.0, 1.0, 2.5, 4.0].iter().map(|t| Point3 { x: 1.0 + *t, y: 2.0 * *t, z: -*t }).collect();
    let cases = [
        Case { name: "no points", input: Vec::new() },
        Case { name: "two points", input: vec![Point3::ORIGIN, Point3 { x: 1.0, y: 0.0, z: 0.0 }] },
        Case { name: "points on one line", input: line },
        Case {
            name: "a non-finite point",
            input: vec![Point3::ORIGIN, Point3 { x: 1.0, y: 0.0, z: 0.0 }, Point3 { x: 0.0, y: f64::NAN, z: 0.0 }],
        },
    ];
    for case in cases {
        assert_eq!(fit::plane(&case.input), None, "{}", case.name);
    }
}

#[test]
fn a_circle_about_an_axis_direction_comes_back_with_its_centre_found() {
    let circle = known().expect("a known circle");
    let cases = [wall_points(&circle, 0.9), wall_points(&circle, 0.25)];
    for points in cases {
        let found = fit::circle_about(&points, circle.axis).expect("points on a cylinder");
        assert!(found.centre().distance(circle.centre) <= tol::SAME_POINT.mm, "centre {:?}", found.centre());
        assert!((found.radius().mm - circle.radius).abs() <= tol::SAME_POINT.mm, "radius {:?}", found.radius());
        assert!(found.spread().mm <= tol::SAME_POINT.mm, "spread {:?}", found.spread());
        assert_eq!(found.axis(), circle.axis);
        assert!(found.axis_line().distance(circle.centre) <= tol::SAME_POINT.mm);
    }
}

#[test]
fn a_circle_about_an_axis_is_refused_for_points_that_drop_onto_one_line() {
    let circle = known().expect("a known circle");
    let frame = across(&circle);
    let on_one_line: Vec<Point3> = [-2.0, 0.0, 1.0, 3.0].iter().map(|t| frame.lift(Point2 { x: *t, y: 0.5 })).collect();
    let on_the_axis: Vec<Point3> =
        [-2.0, 0.0, 1.0, 3.0].iter().map(|t| circle.centre + circle.axis.get() * *t).collect();
    let cases = [
        Case { name: "two points", input: wall_points(&circle, 0.9).into_iter().take(2).collect() },
        Case { name: "points on one line across the axis", input: on_one_line },
        Case { name: "points on the axis itself", input: on_the_axis },
        Case { name: "a non-finite point", input: vec![Point3 { x: f64::INFINITY, y: 0.0, z: 0.0 }; 4] },
    ];
    for case in cases {
        assert_eq!(fit::circle_about(&case.input, circle.axis), None, "{}", case.name);
    }
}

#[test]
fn a_sphere_comes_back_through_points_laid_on_it() {
    let centre = Point3 { x: 1.0, y: -2.0, z: 3.0 };
    let found = fit::sphere(&sphere_points(centre)).expect("points on a sphere");
    assert!(found.centre().distance(centre) <= tol::SAME_POINT.mm, "centre {:?}", found.centre());
    assert!((found.radius().mm - 7.0).abs() <= tol::SAME_POINT.mm, "radius {:?}", found.radius());
    assert!(found.spread().mm <= tol::SAME_POINT.mm, "spread {:?}", found.spread());
}

#[test]
fn a_sphere_is_refused_for_too_few_coplanar_or_non_finite_points() {
    let circle = known().expect("a known circle");
    let frame = across(&circle);
    let flat_rim: Vec<Point3> = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0]
        .iter()
        .map(|t: &f64| frame.lift(Point2 { x: 100.0 * t.cos(), y: 100.0 * t.sin() }))
        .collect();
    let mut broken = sphere_points(Point3::ORIGIN);
    broken.push(Point3 { x: f64::NAN, y: 0.0, z: 0.0 });
    let cases = [
        Case { name: "three points", input: sphere_points(Point3::ORIGIN).into_iter().take(3).collect() },
        Case { name: "a flat round rim", input: flat_rim },
        Case { name: "a non-finite point", input: broken },
    ];
    for case in cases {
        assert_eq!(fit::sphere(&case.input), None, "{}", case.name);
    }
}

#[test]
fn the_line_met_by_the_normals_of_a_cylinder_or_a_cone_is_its_axis() {
    let circle = known().expect("a known circle");
    let axis = AxisLine { origin: circle.centre, direction: circle.axis };
    let cases = [
        Case { name: "cylinder", input: cylinder_normals(&circle) },
        Case { name: "cone", input: cone_normals(&circle) },
    ];
    for case in cases {
        let name = case.name;
        let fitted = fit::line_met_by(&case.input).expect(name);
        assert!(fitted.spread().mm <= tol::SAME_POINT.mm, "{name}: spread {:?}", fitted.spread());
        let found = fitted.line();
        assert!(
            found.direction.get().cross(circle.axis.get()).length() <= tol::PARALLEL.to_radians(),
            "{name}: {:?}",
            found.direction
        );
        assert!(axis.distance(found.origin) <= tol::SAME_POINT.mm, "{name}: origin {:?}", found.origin);
    }
}

#[test]
fn the_line_met_by_lines_is_refused_when_they_pin_no_single_line() {
    let circle = known().expect("a known circle");
    let centre = Point3 { x: 1.0, y: -2.0, z: 3.0 };
    let through_one_point: Vec<AxisLine> = sphere_points(centre)
        .into_iter()
        .filter_map(|p| (p - centre).unit().map(|direction| AxisLine { origin: p, direction }))
        .collect();
    let parallel: Vec<AxisLine> =
        wall_points(&circle, 0.9).into_iter().map(|origin| AxisLine { origin, direction: Unit3::Z }).collect();
    let mut broken = cylinder_normals(&circle);
    broken.push(AxisLine { origin: Point3 { x: f64::NAN, y: 0.0, z: 0.0 }, direction: Unit3::X });
    let cases = [
        Case { name: "four lines", input: cylinder_normals(&circle).into_iter().take(4).collect() },
        Case { name: "lines through one point (a sphere's normals)", input: through_one_point },
        Case { name: "parallel lines (a flat patch's normals)", input: parallel },
        Case { name: "a non-finite line", input: broken },
    ];
    for case in cases {
        assert_eq!(fit::line_met_by(&case.input), None, "{}", case.name);
    }
}

#[test]
fn the_spread_of_a_fit_is_the_root_mean_square_distance_of_its_input() {
    let saddle = [
        Point3 { x: 0.0, y: 0.0, z: 1.0 },
        Point3 { x: 4.0, y: 0.0, z: -1.0 },
        Point3 { x: 4.0, y: 4.0, z: 1.0 },
        Point3 { x: 0.0, y: 4.0, z: -1.0 },
    ];
    let fitted = fit::plane(&saddle).expect("a saddle still has a nearest plane");
    assert!((fitted.spread().mm - 1.0).abs() <= tol::SAME_POINT.mm, "spread {:?}", fitted.spread());
    assert!(fitted.plane().depth(Point3 { x: 2.0, y: 2.0, z: 0.0 }).abs() <= tol::SAME_POINT.mm);

    let circle = known().expect("a known circle");
    let mut lines = cylinder_normals(&circle);
    lines.push(AxisLine { origin: Point3 { x: 40.0, y: 0.0, z: 0.0 }, direction: circle.axis });
    let fitted = fit::line_met_by(&lines).expect("six normals and one stray line still pin an axis");
    assert!(fitted.spread().mm > tol::SAME_POINT.mm, "a stray line is off the axis: {:?}", fitted.spread());
}
