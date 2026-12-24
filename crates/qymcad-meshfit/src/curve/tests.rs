//! An edge is taken for a circle only where its points show the arc: any circle passes through two points. How far a
//! point stands from a circle is right everywhere, its axis included.

use qymcad_math::measure::Circle3;
use qymcad_math::{Length, Point3, Unit3};

use super::{Traced, curve_miss, shown};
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

/// A point and how far it stands from a circle.
struct Placed {
    place: Point3,
    distance: f64,
}

/// THE WAY TO A CIRCLE IS AS LONG AS THE DISTANCE wherever the point stands: outside, inside, above the rim, and on the
/// axis, where no direction to the rim is nearer than another.
#[test]
fn the_way_from_a_circle_is_its_distance_on_the_axis_too() {
    let circle = Traced::Circle(Circle3::new(Point3::ORIGIN, Unit3::Z, Length::mm(3.0)).expect("a circle"));
    let places = [
        Placed { place: Point3 { x: 5.0, y: 0.0, z: 0.0 }, distance: 2.0 },
        Placed { place: Point3 { x: 0.0, y: 1.0, z: 0.0 }, distance: 2.0 },
        Placed { place: Point3 { x: 0.0, y: 3.0, z: 4.0 }, distance: 4.0 },
        Placed { place: Point3 { x: 0.0, y: 0.0, z: 4.0 }, distance: 5.0 },
        Placed { place: Point3::ORIGIN, distance: 3.0 },
    ];
    for Placed { place, distance } in places {
        let miss = curve_miss(&circle, place).length();
        assert!((miss - distance).abs() < 1e-12, "{place:?} stands {miss} off the circle, not {distance}");
    }
}
