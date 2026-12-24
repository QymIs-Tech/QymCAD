//! THE RECTANGLE OF A BOX HOLDS THE PICTURE OF EVERY POINT OF IT: over boxes of any size and place, orbits, zooms and
//! both projections, so a body told out of the view by its box has no point in it.

use proptest::prelude::*;
use qymcad_math::{Angle, Placement, Point3, Span3, Vec3};
use qymcad_view::{Camera, Orbit, Projection, Scale, SceneExtent, ScreenPoint, ScreenRect};

/// How far past the rectangle a point may land by rounding, points.
const ROUNDING: f64 = 1e-6;

/// A camera of a view of 800 x 600 points about the origin.
fn camera(orbit: Orbit, px_per_mm: f64, projection: Projection) -> Camera {
    Camera {
        orbit,
        target: Point3::ORIGIN,
        scale: Scale::px_per_mm(px_per_mm),
        framed_at: Scale::px_per_mm(px_per_mm),
        projection,
        viewport: ScreenRect { min: ScreenPoint { x: 0.0, y: 0.0 }, max: ScreenPoint { x: 800.0, y: 600.0 } },
        scene: SceneExtent::Unmeasured,
        frame: Placement::IDENTITY,
    }
}

fn coordinate() -> impl Strategy<Value = f64> {
    -500.0..500.0_f64
}

prop_compose! {
    fn point()(x in coordinate(), y in coordinate(), z in coordinate()) -> Point3 {
        Point3 { x, y, z }
    }
}

prop_compose! {
    fn size()(x in 0.0..300.0_f64, y in 0.0..300.0_f64, z in 0.0..300.0_f64) -> Vec3 {
        Vec3 { x, y, z }
    }
}

prop_compose! {
    fn orbit()(yaw in -180.0..180.0_f64, pitch in -90.0..90.0_f64, roll in -180.0..180.0_f64) -> Orbit {
        Orbit { yaw: Angle::degrees(yaw), pitch: Angle::degrees(pitch), roll: Angle::degrees(roll) }
    }
}

fn projection() -> impl Strategy<Value = Projection> {
    prop_oneof![
        Just(Projection::Ortho),
        (20.0..90.0_f64).prop_map(|fov| Projection::Perspective { fov: Angle::degrees(fov) }),
    ]
}

proptest! {
    #[test]
    fn every_point_of_a_box_lands_in_its_rectangle(
        min in point(), size in size(), at in size(), orbit in orbit(), zoom in 0.05..50.0_f64, projection in projection(),
    ) {
        let lens = camera(orbit, zoom, projection).lens();
        let span = Span3 { min, max: min + size };
        let share = Vec3 { x: size.x * at.x / 300.0, y: size.y * at.y / 300.0, z: size.z * at.z / 300.0 };
        if let Some(rect) = lens.box_on_screen(span) {
            let landed = lens.project(min + share).screen;
            let slack = ROUNDING * (1.0 + landed.x.abs() + landed.y.abs());
            let grown = ScreenRect {
                min: ScreenPoint { x: rect.min.x - slack, y: rect.min.y - slack },
                max: ScreenPoint { x: rect.max.x + slack, y: rect.max.y + slack },
            };
            prop_assert!(grown.contains(landed), "{landed:?} lands past {rect:?}");
        }
    }
}

#[test]
fn a_box_behind_the_eye_is_told_nothing_of_and_one_in_front_is() {
    let orbit = Orbit::default();
    let camera = camera(orbit, 1.0, Projection::Perspective { fov: Angle::degrees(45.0) });
    let eye = camera.eye().expect("a perspective view has an eye");
    let about = |p: Point3| {
        let half = Vec3 { x: 5.0, y: 5.0, z: 5.0 };
        Span3 { min: p - half, max: p + half }
    };
    assert_eq!(camera.lens().box_on_screen(about(eye)), None, "the eye stands in the box");
    assert_eq!(camera.lens().box_on_screen(about(eye + orbit.towards_eye() * 50.0)), None, "the box is behind the eye");
    assert!(camera.lens().box_on_screen(about(Point3::ORIGIN)).is_some(), "the box stands in the middle of the view");
}
