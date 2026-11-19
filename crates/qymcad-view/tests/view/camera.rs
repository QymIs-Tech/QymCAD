//! The projection math: a ray projects back onto the point it was cast under, in both projections; the back-face rule
//! of a triangle follows the ray from the eye and not which corner is read; the near plane starts the ray from the eye;
//! the depth number is reversed; the graphics card's numbers project as the camera does.

use qymcad_math::{Angle, Point3, Unit3, Vec3};
use qymcad_mesh::Triangle3;
use qymcad_view::{
    Camera, CameraUniforms, Depth, Facing, GpuVec4, Orbit, Projection, Scale, SceneExtent, ScreenPoint, ScreenRect,
    ScreenVec,
};

/// The projections every check runs under.
pub(crate) fn projections() -> Vec<Projection> {
    vec![
        Projection::Ortho,
        Projection::Perspective { fov: Angle::degrees(35.5) },
        Projection::Perspective { fov: Angle::degrees(70.0) },
    ]
}

/// An angle in degrees.
fn deg(degrees: f64) -> Angle {
    Angle::degrees(degrees)
}

/// Turns of the eye, the poles and a tilt among them.
pub(crate) fn orbits() -> Vec<Orbit> {
    vec![
        Orbit { yaw: deg(-45.0), pitch: deg(35.26), roll: deg(0.0) },
        Orbit { yaw: deg(0.0), pitch: deg(90.0), roll: deg(0.0) },
        Orbit { yaw: deg(90.0), pitch: deg(-90.0), roll: deg(0.0) },
        Orbit { yaw: deg(170.0), pitch: deg(10.0), roll: deg(25.0) },
        Orbit { yaw: deg(-120.0), pitch: deg(-60.0), roll: deg(-40.0) },
    ]
}

/// A camera off the origin, in a viewport off the window's corner.
pub(crate) fn camera(projection: Projection, orbit: Orbit) -> Camera {
    Camera {
        frame: qymcad_math::Placement::IDENTITY,
        orbit,
        target: Point3 { x: 12.0, y: -40.0, z: 7.0 },
        scale: Scale::px_per_mm(4.0),
        framed_at: Scale::px_per_mm(4.0),
        projection,
        viewport: ScreenRect::at(ScreenPoint { x: 100.0, y: 50.0 }, ScreenVec { x: 800.0, y: 600.0 }),
        scene: SceneExtent::Unmeasured,
    }
}

/// Screen points over the viewport, its corners among them.
fn screen_points() -> Vec<ScreenPoint> {
    let mut out = Vec::new();
    for column in 0..=4 {
        for row in 0..=4 {
            out.push(ScreenPoint { x: 100.0 + f64::from(column) * 200.0, y: 50.0 + f64::from(row) * 150.0 });
        }
    }
    out
}

/// Distances along a ray that lie in front of the eye.
fn along(camera: &Camera) -> Vec<f64> {
    let inv = camera.inv_d_eye();
    if inv > 0.0 {
        let eye = 1.0 / inv;
        vec![eye * 0.2, eye, eye * 3.0]
    } else {
        vec![-500.0, 0.0, 300.0]
    }
}

#[test]
fn every_point_of_a_ray_projects_back_onto_its_screen_point_in_both_projections() {
    for projection in projections() {
        for orbit in orbits() {
            let camera = camera(projection, orbit);
            for s in screen_points() {
                let ray = camera.ray(s);
                for t in along(&camera) {
                    let back = camera.project(ray.at(t)).screen;
                    assert!(back.distance(s) < 1e-4, "{projection:?} {orbit:?}: {s:?} came back at {back:?}");
                }
            }
        }
    }
}

#[test]
fn the_point_on_a_ray_at_a_depth_projects_back_and_lies_at_that_depth() {
    for projection in projections() {
        for orbit in orbits() {
            let camera = camera(projection, orbit);
            for s in screen_points() {
                for depth in [-40.0, 0.0, 25.0, 180.0] {
                    let p = camera.on_ray_at_depth(s, Depth { mm: depth });
                    let projected = camera.project(p);
                    assert!(projected.screen.distance(s) < 1e-4, "{projection:?}: {s:?} -> {:?}", projected.screen);
                    assert!((projected.depth.mm - depth).abs() < 1e-9);
                }
            }
        }
    }
}

/// A small triangle at `at` wound so that its normal is `normal`.
fn triangle_facing(at: Point3, normal: Unit3) -> Triangle3 {
    let across = normal.any_perpendicular().get();
    let other = normal.get().cross(across);
    Triangle3 { corners: [at, at + across * 3.0, at + other * 3.0] }
}

/// The same triangle read from its second corner on: the rule must not depend on which corner is first.
fn turned(triangle: Triangle3) -> Triangle3 {
    let [a, b, c] = triangle.corners;
    Triangle3 { corners: [b, c, a] }
}

/// A triangle and the side of it the eye must see.
struct FacingRow {
    why: &'static str,
    triangle: Triangle3,
    want: Facing,
}

#[test]
fn a_triangle_wound_to_the_eye_is_front_wound_away_back_and_one_seen_edge_on_or_flat_is_back() {
    let mut faults = Vec::new();
    for projection in projections() {
        for orbit in orbits() {
            let camera = camera(projection, orbit);
            let towards = camera.basis().forward.reversed();
            let at = camera.target;
            let front = triangle_facing(at, towards);
            let back = triangle_facing(at, towards.reversed());
            let edge_on = triangle_facing(at, camera.basis().right);
            let flat = Triangle3 { corners: [at, at, at + Vec3 { x: 1.0, y: 0.0, z: 0.0 }] };
            let rows = [
                FacingRow { why: "wound to the eye", triangle: front, want: Facing::Front },
                FacingRow {
                    why: "wound to the eye, from another corner",
                    triangle: turned(front),
                    want: Facing::Front,
                },
                FacingRow { why: "wound away", triangle: back, want: Facing::Back },
                FacingRow { why: "wound away, from another corner", triangle: turned(back), want: Facing::Back },
                FacingRow { why: "no area", triangle: flat, want: Facing::Back },
            ];
            for row in rows {
                if camera.facing_triangle(row.triangle) != row.want {
                    faults.push(format!("{projection:?} {orbit:?}: {}", row.why));
                }
            }
            if projection == Projection::Ortho && camera.facing_triangle(edge_on) != Facing::Back {
                faults.push(format!("{orbit:?}: a triangle seen edge on in a parallel view is back"));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn in_perspective_the_back_face_rule_follows_the_ray_from_the_eye_not_the_shared_forward() {
    let orbit = orbits()[0];
    let ortho = camera(Projection::Ortho, orbit);
    let perspective = camera(Projection::Perspective { fov: Angle::degrees(70.0) }, orbit);
    let basis = ortho.basis();
    // A wall square to the screen at the left edge of the view, its normal pointing right, towards the axis.
    let at = ortho.target - basis.right.get() * 80.0;
    let wall = triangle_facing(at, basis.right);
    assert_eq!(ortho.facing_triangle(wall), Facing::Back, "seen edge on in orthographic");
    assert_eq!(perspective.facing_triangle(wall), Facing::Front, "the eye sees its inner side in perspective");
    assert_eq!(perspective.facing_triangle(triangle_facing(at, basis.right.reversed())), Facing::Back);
}

#[test]
fn the_near_plane_lies_on_the_ray_from_the_eye_in_perspective_and_is_zero_in_a_parallel_view() {
    for orbit in orbits() {
        assert!(camera(Projection::Ortho, orbit).near().abs() < 1e-12, "no near plane in a parallel view");
        for projection in projections().into_iter().filter(|p| *p != Projection::Ortho) {
            let camera = camera(projection, orbit);
            let near = camera.near();
            let eye = camera.eye().expect("an eye in perspective");
            let distance = eye.distance(camera.target);
            assert!(near > 0.0 && near < distance, "{projection:?}: the near plane {near} lies before the centre");
            let ray = camera.ray(camera.viewport.centre());
            let start = ray.at(near);
            let depth = camera.project(start).depth.mm;
            assert!((depth + distance - near).abs() < 1e-9, "{projection:?}: the start of the ray is the near plane");
            assert!((camera.depth_ndc(Depth { mm: depth }) - 1.0).abs() < 1e-6, "the nearest depth held");
        }
    }
}

#[test]
fn the_depth_number_is_reversed_nearer_is_larger() {
    for projection in projections() {
        let camera = camera(projection, orbits()[0]);
        let depths = [-200.0, -50.0, 0.0, 50.0, 400.0];
        let numbers: Vec<f32> = depths.iter().map(|mm| camera.depth_ndc(Depth { mm: *mm })).collect();
        for pair in numbers.windows(2) {
            assert!(pair[0] > pair[1], "{projection:?}: {numbers:?}");
        }
        for number in &numbers {
            assert!((0.0..=1.0).contains(number), "{projection:?}: {number}");
        }
    }
    let ortho = camera(Projection::Ortho, orbits()[0]);
    assert!((ortho.depth_ndc(Depth::CENTRE) - 0.5).abs() < 1e-6, "the centre of the orthographic range");
}

#[test]
fn a_scene_far_in_front_stays_inside_the_orthographic_depth_range() {
    let mut camera = camera(Projection::Ortho, orbits()[0]);
    let forward = camera.basis().forward.get();
    let far = camera.target - forward * 20_000.0;
    camera.scene = SceneExtent::Sphere { centre: far, radius: 100.0 };
    let nearest = Depth { mm: -20_100.0 };
    let number = camera.depth_ndc(nearest);
    assert!(number <= 1.0, "the near side of the scene was cut: {number}");
}

/// The shader's vertex step, as the graphics crate writes it, in `f32` from the uniforms alone.
struct Mirror {
    screen: ScreenPoint,
    depth: f32,
}

fn mirror(uniforms: &CameraUniforms, viewport: ScreenRect, p: Point3) -> Mirror {
    let target = uniforms.target;
    let rel = GpuVec4 {
        x: qymcad_math::single(p.x) - target.x,
        y: qymcad_math::single(p.y) - target.y,
        z: qymcad_math::single(p.z) - target.z,
        w: 0.0,
    };
    let dot = |axis: GpuVec4| rel.x * axis.x + rel.y * axis.y + rel.z * axis.z;
    let side = dot(uniforms.right);
    let height = dot(uniforms.up);
    let depth = dot(uniforms.forward);
    let lens = uniforms.lens;
    let shrink = 1.0 / (1.0 + depth * lens.inv_d_eye).max(uniforms.depth.floor);
    let ndc_x = side * shrink * lens.scale / lens.half_width;
    let ndc_y = height * shrink * lens.scale / lens.half_height;
    let centre = viewport.centre();
    let screen = ScreenPoint {
        x: centre.x + f64::from(ndc_x * lens.half_width),
        y: centre.y - f64::from(ndc_y * lens.half_height),
    };
    let number = if lens.inv_d_eye > 0.0 {
        uniforms.depth.near / (depth + 1.0 / lens.inv_d_eye).max(uniforms.depth.near)
    } else {
        0.5 - depth / (2.0 * uniforms.depth.depth_half)
    };
    Mirror { screen, depth: number }
}

#[test]
fn the_graphics_cards_numbers_project_a_thousand_points_as_the_camera_does() {
    let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = move || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        f64::from(u32::try_from(seed >> 40).unwrap()) / f64::from(1_u32 << 24) - 0.5
    };
    for projection in projections() {
        for orbit in orbits() {
            let camera = camera(projection, orbit);
            let uniforms = camera.uniforms();
            for _ in 0..1000 {
                let offset = Vec3 { x: next() * 120.0, y: next() * 120.0, z: next() * 120.0 };
                let p = camera.target + offset;
                let expected = camera.project(p);
                let got = mirror(&uniforms, camera.viewport, p);
                let off = got.screen.distance(expected.screen);
                assert!(off < 1e-2, "{projection:?}: the card's point is {off} px off the camera's");
                assert!((got.depth - camera.depth_ndc(expected.depth)).abs() < 1e-4);
            }
        }
    }
}
