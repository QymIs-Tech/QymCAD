//! The frame of a plane by the default rule, for any normal: its axes are unit, square to each other and to the
//! normal, right-handed, and a point of its plane lifts and projects back.

use proptest::prelude::{prop_assert, proptest};
use qymcad_math::{Angle, Frame3, Plane, Point2, Point3, Unit3};

use crate::strategies::{config, coordinate, direction, placement, point};

/// How far a product of unit axes may stray from its exact value.
const ROUNDING: f64 = 1e-12;

proptest! {
    #![proptest_config(config())]

    #[test]
    fn the_frame_of_any_normal_is_orthonormal_right_handed_and_along_the_normal(
        origin in point(), normal in direction(), turn in -360.0..360.0_f64,
    ) {
        let frame = Frame3::from_normal(Plane { origin, normal }, Angle::degrees(turn));
        let (x, y, n) = (frame.x.get(), frame.y.get(), normal.get());
        prop_assert!((x.length() - 1.0).abs() <= ROUNDING && (y.length() - 1.0).abs() <= ROUNDING);
        prop_assert!(x.dot(y).abs() <= ROUNDING, "x square to y");
        prop_assert!(x.dot(n).abs() <= ROUNDING && y.dot(n).abs() <= ROUNDING, "both in the plane");
        prop_assert!((x.cross(y) - n).length() <= 1e-11, "x cross y is the normal: right-handed");
        prop_assert!(frame.origin == origin);
    }

    #[test]
    fn a_point_of_the_plane_lifts_and_projects_back_and_a_moved_frame_carries_it(
        origin in point(), normal in direction(), u in coordinate(), v in coordinate(), by in placement(),
    ) {
        let frame = Frame3::from_normal(Plane { origin, normal }, Angle::ZERO);
        let flat = Point2 { x: u, y: v };
        let at = 1.0_f64.max(u.abs()).max(v.abs()).max(origin.to_vec().length()).max(by.shift.length());
        let lifted = frame.lift(flat);
        prop_assert!(frame.depth(lifted).abs() <= 1e-11 * at, "a lifted point lies in the plane");
        prop_assert!(frame.project(lifted).distance(flat) <= 1e-11 * at, "and projects back");
        let moved = frame.moved(by);
        prop_assert!(moved.lift(flat).distance(by.point(lifted)) <= 1e-10 * at, "a moved frame lifts as moved");
    }
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn the_seat_of_any_normal_is_orthonormal_right_handed_and_stands_at_the_foot_of_the_origin(
        origin in point(), normal in direction(), turn in -360.0..360.0_f64,
    ) {
        let frame = Frame3::world_aligned(Plane { origin, normal }, Angle::degrees(turn));
        let (x, y, n) = (frame.x.get(), frame.y.get(), normal.get());
        prop_assert!((x.length() - 1.0).abs() <= ROUNDING && (y.length() - 1.0).abs() <= ROUNDING);
        prop_assert!(x.dot(y).abs() <= ROUNDING && x.dot(n).abs() <= ROUNDING && y.dot(n).abs() <= ROUNDING);
        prop_assert!((x.cross(y) - n).length() <= 1e-11, "x cross y is the normal: right-handed");
        let at = 1.0_f64.max(origin.to_vec().length());
        prop_assert!(frame.origin.to_vec().cross(n).length() <= 1e-10 * at, "the origin is the foot of the world's");
        prop_assert!((frame.depth(origin)).abs() <= 1e-10 * at, "on the plane");
    }

    #[test]
    fn the_turn_a_default_frame_was_laid_with_reads_back(normal in direction(), turn in -179.0..179.0_f64) {
        let frame = Frame3::from_normal(Plane { origin: Point3::ORIGIN, normal }, Angle::degrees(turn));
        prop_assert!((frame.turn_from_default().to_degrees() - turn).abs() <= 1e-9);
    }
}

/// One row of the seats of the planes along the world axes: the normal, and the X and Y the released program seated
/// a sketch on such a plane by.
struct Seat {
    normal: Unit3,
    x: Unit3,
    y: Unit3,
}

#[test]
fn a_plane_along_a_world_axis_is_seated_on_the_positive_world_axes_either_way_it_looks() {
    let minus = |u: Unit3| u.reversed();
    let rows = [
        Seat { normal: Unit3::X, x: Unit3::Y, y: Unit3::Z },
        Seat { normal: minus(Unit3::X), x: Unit3::Z, y: Unit3::Y },
        Seat { normal: Unit3::Y, x: Unit3::Z, y: Unit3::X },
        Seat { normal: minus(Unit3::Y), x: Unit3::X, y: Unit3::Z },
        Seat { normal: Unit3::Z, x: Unit3::X, y: Unit3::Y },
        Seat { normal: minus(Unit3::Z), x: Unit3::Y, y: Unit3::X },
    ];
    for row in rows {
        let origin = Point3 { x: 3.0, y: -4.0, z: 5.0 };
        let frame = Frame3::world_aligned(Plane { origin, normal: row.normal }, Angle::ZERO);
        assert!((frame.x.get() - row.x.get()).length() < 1e-12, "{:?}: x {:?}", row.normal, frame.x);
        assert!((frame.y.get() - row.y.get()).length() < 1e-12, "{:?}: y {:?}", row.normal, frame.y);
    }
}
