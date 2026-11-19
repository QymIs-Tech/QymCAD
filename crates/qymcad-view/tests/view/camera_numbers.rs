//! The numbers the graphics card projects with carry the camera as it is - its directions, its centre, its scale, the
//! half sizes of its viewport, the orthographic depth range that holds the whole scene, the perspective's `1 / d_eye`
//! and near plane - and stay finite for a degenerate scale; the field of view of the settings changes the perspective.
//!
//! The same formula on both paths is held by
//! `camera.rs::the_graphics_cards_numbers_project_a_thousand_points_as_the_camera_does`.

use qymcad_math::{Angle, Point2, Point3, Unit3, single};
use qymcad_settings::{FieldOfView, ViewportSettings};
use qymcad_view::{CameraUniforms, GpuVec4, Projection, Scale, SceneExtent, projection_of};

use crate::camera::{camera, orbits, projections};

/// Whether the card's direction is the camera's, to the precision of `f32`.
fn same_direction(card: GpuVec4, direction: Unit3) -> bool {
    let v = direction.get();
    let near = |a: f32, b: f64| (f64::from(a) - b).abs() < 1e-6;
    near(card.x, v.x) && near(card.y, v.y) && near(card.z, v.z) && card.w.abs() < f32::EPSILON
}

#[test]
fn the_card_is_given_the_camera_as_it_is() {
    for projection in projections() {
        for orbit in orbits() {
            let camera = camera(projection, orbit);
            let card = camera.uniforms();
            let basis = camera.basis();
            assert!(same_direction(card.right, basis.right), "{projection:?} {orbit:?}: the right");
            assert!(same_direction(card.up, basis.up), "{projection:?} {orbit:?}: the up");
            assert!(same_direction(card.forward, basis.forward), "{projection:?} {orbit:?}: the forward");
            let at = card.target;
            let target = Point3 { x: f64::from(at.x), y: f64::from(at.y), z: f64::from(at.z) };
            assert!(target.distance(camera.target) < 1e-5, "the centre is {target:?}");
            assert!((card.target.w - 1.0).abs() < f32::EPSILON, "the centre is a point");
            assert!((card.lens.scale - single(camera.scale.px_per_mm)).abs() < f32::EPSILON, "the scale");
            assert!((card.lens.half_width - 400.0).abs() < f32::EPSILON, "half the width of 800 points");
            assert!((card.lens.half_height - 300.0).abs() < f32::EPSILON, "half the height of 600 points");
            let inv = single(camera.inv_d_eye());
            assert!((card.lens.inv_d_eye - inv).abs() <= f32::EPSILON * inv.abs().max(1.0), "1 / d_eye");
            if projection == Projection::Ortho {
                assert!(card.lens.inv_d_eye.abs() < f32::EPSILON, "a parallel view has no eye at a distance");
            } else {
                let near = single(camera.near());
                assert!((card.depth.near - near).abs() <= 1e-6 * near.max(1.0), "the near plane is as the camera's");
            }
        }
    }
}

#[test]
fn the_orthographic_depth_range_that_holds_the_scene_reaches_the_card() {
    let mut camera = camera(Projection::Ortho, orbits()[0]);
    camera.scale = Scale::px_per_mm(10.0);
    // fifty half-screens and a metre: 400 / 10 x 50 + 1000 = 3000 mm, short of a scene of 50 m round the centre
    camera.scene = SceneExtent::Sphere { centre: camera.target, radius: 50_000.0 };
    let half = camera.uniforms().depth.depth_half;
    assert!((half - 52_500.0).abs() < 1e-2, "the depth range handed to the card is {half} mm, the scene needs 52500");
    camera.scene = SceneExtent::Unmeasured;
    let half = camera.uniforms().depth.depth_half;
    assert!((half - 3000.0).abs() < 1e-3, "the screen's own depth range is {half} mm");
}

/// Every number of the uniforms.
fn numbers(card: &CameraUniforms) -> Vec<f32> {
    let mut out = Vec::new();
    for v in [card.target, card.right, card.up, card.forward] {
        out.extend([v.x, v.y, v.z, v.w]);
    }
    out.extend([card.lens.scale, card.lens.inv_d_eye, card.lens.half_width, card.lens.half_height]);
    out.extend([card.depth.near, card.depth.depth_half, card.depth.floor, card.depth.pad]);
    out
}

#[test]
fn a_degenerate_scale_gives_the_card_finite_numbers() {
    let mut faults = Vec::new();
    for projection in projections() {
        for px_per_mm in [0.0, -1.0, f64::MIN_POSITIVE] {
            let mut camera = camera(projection, orbits()[0]);
            camera.scale = Scale::px_per_mm(px_per_mm);
            let card = camera.uniforms();
            if !numbers(&card).iter().all(|number| number.is_finite()) {
                faults.push(format!("{projection:?} at {px_per_mm}: {card:?}"));
            }
            if card.depth.depth_half <= 0.0 {
                faults.push(format!("{projection:?} at {px_per_mm}: the depth range is {}", card.depth.depth_half));
            }
            let seen = camera.project(Point3 { x: 3.0, y: -4.0, z: 5.0 });
            if !(seen.screen.x.is_finite() && seen.screen.y.is_finite() && seen.depth.mm.is_finite()) {
                faults.push(format!("{projection:?} at {px_per_mm}: a point lands at {seen:?}"));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_wider_field_of_view_gives_a_stronger_perspective_and_a_parallel_view_has_none() {
    let lens = |degrees: f64| {
        let settings = ViewportSettings {
            projection: qymcad_settings::Projection::Perspective,
            field_of_view: FieldOfView(degrees),
            ..ViewportSettings::default()
        };
        let mut camera = camera(Projection::Ortho, orbits()[0]);
        camera.projection = projection_of(&settings);
        camera.inv_d_eye()
    };
    let narrow = lens(20.0);
    let wide = lens(80.0);
    assert!(narrow > 0.0 && wide > narrow, "a wide angle gives {wide} against {narrow}");
    let parallel = ViewportSettings { field_of_view: FieldOfView(80.0), ..ViewportSettings::default() };
    assert_eq!(projection_of(&parallel), Projection::Ortho, "the factory view is parallel whatever the angle");
    let wanted = Projection::Perspective { fov: Angle::degrees(20.0) };
    let settings = ViewportSettings {
        projection: qymcad_settings::Projection::Perspective,
        field_of_view: FieldOfView(20.0),
        ..ViewportSettings::default()
    };
    assert_eq!(projection_of(&settings), wanted, "the angle of the setting is the angle of the camera");
}

/// How much longer the near top edge of a block of 40 x 30 x 10 is drawn than the far one, under `projection`.
fn near_over_far(projection: Projection) -> f64 {
    let camera = crate::moves::camera(projection);
    let at = |p: Point2| camera.project(Point3::at(p, 10.0)).screen;
    let near = at(Point2 { x: 40.0, y: 0.0 }).distance(at(Point2::ORIGIN));
    let far = at(Point2 { x: 40.0, y: 30.0 }).distance(at(Point2 { x: 0.0, y: 30.0 }));
    near / far
}

#[test]
fn the_perspective_draws_the_far_edge_shorter_and_the_parallel_view_draws_them_equal() {
    let parallel = near_over_far(Projection::Ortho);
    assert!((parallel - 1.0).abs() < 0.005, "the parallel view draws two edges of 40 as {parallel} of each other");
    let perspective = near_over_far(Projection::Perspective { fov: Angle::degrees(35.5) });
    assert!((perspective - 1.0).abs() > 0.02, "the perspective draws the near edge {perspective} of the far one");
}
