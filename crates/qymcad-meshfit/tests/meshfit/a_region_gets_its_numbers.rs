//! A region's surface to the number, beyond the primitives of `fit_parameters`: a cone cut short (its tip off the mesh,
//! at z = 100 / 3), every rounding and corner sphere of a rounded bar, and a strip of a cylinder's wall whose corners
//! stand at two heights a little apart, as the strips of a wall under a slanted cut stand. Radii and positions to 0.01
//! mm, axes to 0.1 deg, as the release held them.

use qymcad_math::{Point3, Unit3, Vec3};
use qymcad_meshfit::{RecogniseSettings, RecognisedFace, RecognisedSurface, Recognition};

use crate::shapes::{BAR_ROUND, frustum, middle, off, push_facing, recognised, rounded_bar};
use crate::specimens::Soup;

/// How far a radius or a position may stand from the true one, mm.
const WITHIN: f64 = 0.01;

/// How far an axis may lean from the true one, deg.
const LEAN_DEG: f64 = 0.1;

/// A direction found and the one it should be.
#[derive(Clone, Copy)]
struct Leaning {
    got: Unit3,
    expected: Unit3,
}

/// The angle between the direction got and the one expected, either way round, deg.
fn lean(leaning: Leaning) -> f64 {
    leaning.got.get().dot(leaning.expected.get()).abs().clamp(0.0, 1.0).acos().to_degrees()
}

/// The surfaces of a recognition, and every face left as mesh said.
fn surfaces(found: &Recognition, failures: &mut Vec<String>, name: &str) -> Vec<RecognisedSurface> {
    let mut out = Vec::new();
    for face in &found.faces {
        match face {
            RecognisedFace::Surface(face) => out.push(face.surface.clone()),
            RecognisedFace::Mesh(patch) => {
                failures.push(format!("{name}: {} triangles left as mesh", patch.triangles.len()));
            }
        }
    }
    out
}

#[test]
fn a_cone_cut_short_gets_its_tip_and_its_angle() {
    let mut failures = Vec::new();
    let found = recognised(&frustum(0.05), &RecogniseSettings::default()).expect("a recognition");
    let all = surfaces(&found, &mut failures, "frustum");
    let half = (6.0_f64 / 20.0).atan();
    let tip = Point3 { x: 0.0, y: 0.0, z: 100.0 / 3.0 };
    let cones: Vec<&RecognisedSurface> = all.iter().filter(|s| matches!(s, RecognisedSurface::Cone(_))).collect();
    let planes = all.iter().filter(|s| matches!(s, RecognisedSurface::Plane(_))).count();
    if cones.len() != 1 || planes != 2 {
        failures.push(format!("frustum: {} cones and {planes} planes of {all:?}", cones.len()));
    }
    for surface in cones {
        if let RecognisedSurface::Cone(cone) = surface {
            let angle = (cone.half_angle.to_radians() - half).abs().to_degrees();
            if angle > LEAN_DEG
                || lean(Leaning { got: cone.axis, expected: Unit3::Z }) > LEAN_DEG
                || cone.apex.distance(tip) > WITHIN
            {
                failures.push(format!("frustum: {cone:?}, expected the tip {tip:?} and half angle {half}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_rounded_bar_gets_every_radius() {
    let mut failures = Vec::new();
    for deflection in [0.1, 0.02] {
        let name = format!("rounded bar at {deflection}");
        let found = recognised(&rounded_bar(deflection), &RecogniseSettings::default()).expect("a recognition");
        for surface in surfaces(&found, &mut failures, &name) {
            let fine = match &surface {
                RecognisedSurface::Cylinder(rounding) => (rounding.radius().mm - BAR_ROUND).abs() < WITHIN,
                RecognisedSurface::Sphere(ball) => (ball.radius.mm - BAR_ROUND).abs() < WITHIN,
                RecognisedSurface::Plane(plane) => [Unit3::X, Unit3::Y, Unit3::Z]
                    .iter()
                    .any(|a| lean(Leaning { got: plane.normal, expected: *a }) < LEAN_DEG),
                RecognisedSurface::Cone(_)
                | RecognisedSurface::Torus(_)
                | RecognisedSurface::Helix(_)
                | RecognisedSurface::RoundHelix(_)
                | RecognisedSurface::Coil(_)
                | RecognisedSurface::Spline(_)
                | RecognisedSurface::Free(_) => false,
            };
            if !fine {
                failures.push(format!("{name}: {surface:?}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The corners of the strip: an arc of 60 deg of a cylinder of 10 about Z, from 60 deg on, at heights 0 and
/// `20 + 0.02 k` in turn.
fn strip() -> Soup {
    let mut soup = Soup::default();
    let count = 26_u32;
    for k in 0..count {
        let a = (60.0 + 60.0 * f64::from(k) / 25.0_f64).to_radians();
        let z = if k % 2 == 0 { 0.0 } else { 20.0 + 0.02 * f64::from(k) };
        soup.point(Point3 { x: 10.0 * a.cos(), y: 10.0 * a.sin(), z });
    }
    for k in 0..count - 2 {
        let t = [k, k + 1, k + 2];
        let m = middle(&soup, t);
        push_facing(&mut soup, t, Vec3 { x: m.x, y: m.y, z: 0.0 });
    }
    soup
}

/// A CYLINDER IS FITTED ONTO CORNERS THAT LIE ON IT, the strips of a wall standing a little apart in height: every
/// corner within 1e-5 of the cylinder found, its radius 10 and its axis Z.
#[test]
fn a_strip_of_a_wall_gets_the_cylinder_its_corners_lie_on() {
    let soup = strip();
    let found = recognised(&soup, &RecogniseSettings::default()).expect("a recognition");
    let mut failures = Vec::new();
    let all = surfaces(&found, &mut failures, "strip");
    match all.as_slice() {
        [surface @ RecognisedSurface::Cylinder(wall)] => {
            let worst = soup.points.iter().filter_map(|p| off(surface, *p)).fold(0.0, f64::max);
            let leaning = lean(Leaning { got: wall.axis().direction, expected: Unit3::Z });
            if worst > 1e-5 || (wall.radius().mm - 10.0).abs() > WITHIN || leaning > LEAN_DEG {
                failures.push(format!("strip: {wall:?} leaves a corner {worst} off, leans {leaning} deg"));
            }
        }
        other => failures.push(format!("strip: {other:?}, expected one cylinder")),
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
