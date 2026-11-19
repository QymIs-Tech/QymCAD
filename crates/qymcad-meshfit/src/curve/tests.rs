//! An edge is taken for a circle only where its points show the arc: any circle passes through two points.

use qymcad_math::measure::Circle3;
use qymcad_math::{Length, Point3, Unit3};

use super::{Traced, shown};
use crate::records::EdgeEnds;

/// Points of the circle of radius `radius` about the origin in the plane XY at the angles `degrees`.
fn on_circle(radius: f64, degrees: &[f64]) -> Vec<Point3> {
    degrees
        .iter()
        .map(|d| Point3 { x: radius * d.to_radians().cos(), y: radius * d.to_radians().sin(), z: 0.0 })
        .collect()
}

#[test]
fn an_arc_whose_points_cannot_show_it_is_no_circle_and_one_they_show_is() {
    let circle = Traced::Circle(Circle3::new(Point3::ORIGIN, Unit3::Z, Length::mm(2.56)).expect("a circle"));
    let open = EdgeEnds::Between { start: 0, end: 1 };
    // the straight side of a triangle where a plane met a sphere: two points 160 deg round a circle of 2.56
    assert!(!shown(&circle, &on_circle(2.56, &[0.0, 160.0]), open), "two points far round are taken for the arc");
    // a mesh drawn from a real arc steps far shorter: 16 deg
    let steps: Vec<f64> = (0..=10).map(|k| 16.0 * f64::from(k)).collect();
    assert!(shown(&circle, &on_circle(2.56, &steps), open), "an arc stepped every 16 deg is not taken");
}
