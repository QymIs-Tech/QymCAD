//! THE LIGHTS OF THE 3D VIEW PART THE FACES of a part: by their angle to the key light, and, at one angle to it, by
//! the fill. One light taken by its absolute value gave a face and the face opposite it one tone, and every face at one
//! angle to the light one tone.
//!
//! Every case is a row; the faults are gathered and reported together.

use qymcad_math::{Point3, Unit3, Vec3};
use qymcad_raster::Lights;
use qymcad_view::{Camera, Projection, Scale, SceneExtent, ScreenPoint, ScreenRect, StandardView, orbit_of};

/// Two tones a person tells apart: the released checks asked for 0.05 of the whole light between them.
const APART: f64 = 0.05;

/// A turn of a normal: towards which direction, by how many degrees.
#[derive(Clone, Copy)]
struct Tilt {
    towards: Vec3,
    deg: f64,
}

/// The unit normal `from` turned by `tilt` in the plane of `from` and `tilt.towards`.
fn tilted(from: Vec3, tilt: Tilt) -> Unit3 {
    let side = from.cross(tilt.towards).cross(from).unit().expect("setup: the turn has a plane");
    let turn = tilt.deg.to_radians();
    (from * turn.cos() + side.get() * turn.sin()).unit().expect("setup: a turned normal")
}

/// The direction from the centre of the home view to the eye.
fn towards_eye() -> Vec3 {
    -home_camera().basis().forward.get()
}

/// Faces turned 0, 30, 60 and 90 deg away from the key light take four tones, each darker than the one before.
#[test]
fn faces_at_0_30_60_and_90_deg_to_the_key_light_take_four_tones() {
    let lights = Lights::of(&home_camera());
    let eye = towards_eye();
    let tones: Vec<f64> = [0.0, 30.0, 60.0, 90.0]
        .iter()
        .map(|deg| lights.on(tilted(lights.key(), Tilt { towards: eye, deg: -deg })))
        .collect();
    let mut wrong = Vec::new();
    for pair in tones.windows(2) {
        if let [nearer, farther] = pair
            && nearer - farther <= APART
        {
            wrong.push(format!("a face further from the key light takes {farther:.3} against {nearer:.3}"));
        }
    }
    assert!(wrong.is_empty(), "tones {tones:?}:\n{}", wrong.join("\n"));
}

/// A face and the face opposite it take different tones: each light lights only the side turned to it.
#[test]
fn a_face_and_the_face_opposite_it_take_different_tones() {
    let lights = Lights::of(&home_camera());
    let normals = [
        Vec3 { x: 1.0, y: 0.0, z: 0.0 },
        Vec3 { x: 0.0, y: 1.0, z: 0.0 },
        Vec3 { x: 0.0, y: 0.0, z: 1.0 },
        Vec3 { x: 1.0, y: -1.0, z: 1.0 },
    ];
    let mut wrong = Vec::new();
    for normal in normals {
        let face = normal.unit().expect("setup: a normal");
        let lit = lights.on(face);
        let opposite = lights.on(face.reversed());
        if (lit - opposite).abs() <= APART {
            wrong.push(format!("{normal:?} takes {lit:.3} and its opposite {opposite:.3}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Two faces at one angle to the key light, on either side of it toward the fill: the fill parts them.
#[test]
fn faces_at_one_angle_to_the_key_light_are_parted_by_the_fill() {
    let lights = Lights::of(&home_camera());
    let toward = tilted(lights.key(), Tilt { towards: lights.fill(), deg: 40.0 });
    let away = tilted(lights.key(), Tilt { towards: lights.fill(), deg: -40.0 });
    let angle_gap = (toward.get().dot(lights.key()) - away.get().dot(lights.key())).abs();
    assert!(angle_gap < 1e-9, "setup: the two faces stand {angle_gap} apart in their angle to the key");
    let (lit_toward, lit_away) = (lights.on(toward), lights.on(away));
    assert!(
        (lit_toward - lit_away).abs() > APART,
        "faces at one angle to the key light take {lit_toward:.3} and {lit_away:.3}"
    );
}

/// A face looking straight at the eye takes the whole of the light: the shading only darkens what turns away.
#[test]
fn a_face_looking_at_the_eye_takes_the_whole_light() {
    let lights = Lights::of(&home_camera());
    let at_eye = towards_eye().unit().expect("setup: the direction to the eye");
    let taken = lights.on(at_eye);
    assert!((taken - 1.0).abs() < 1e-9, "a face looking at the eye takes {taken}");
}

/// The camera of the home view (the front-right-top corner, the one isometric of the program) over a viewport of 800 x
/// 600 points, orthographic, at the origin: the view a person sees first, and the one the lights are judged in.
fn home_camera() -> Camera {
    let scale = Scale::px_per_mm(1.0);
    Camera {
        frame: qymcad_math::Placement::IDENTITY,
        orbit: orbit_of(StandardView::Home),
        target: Point3::ORIGIN,
        scale,
        framed_at: scale,
        projection: Projection::Ortho,
        viewport: ScreenRect { min: ScreenPoint { x: 0.0, y: 0.0 }, max: ScreenPoint { x: 800.0, y: 600.0 } },
        scene: SceneExtent::Unmeasured,
    }
}
