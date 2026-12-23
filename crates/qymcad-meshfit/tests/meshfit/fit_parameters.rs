//! The numbers of every fitted surface: a generated mesh's corners lie on the surface it was cut from, so the fit must
//! come back with that surface's own radius, axis, half angle and plane. One table over every kind.

use qymcad_math::{Point3, Unit3};
use qymcad_meshfit::{RecogniseSettings, RecognisedFace, RecognisedSurface, recognise};

use crate::specimens::{
    BOX_X, BOX_Y, BOX_Z, CONE_HEIGHT, CONE_RADIUS, CYLINDER_HEIGHT, CYLINDER_RADIUS, Counting, Exact, SPHERE_RADIUS,
    Soup, TORUS_MAJOR, TORUS_MINOR, cone, cuboid, cylinder, sphere, torus,
};

/// How far a fitted number may stand from the true one: the distance tolerance of these meshes is 4e-4 mm to 5e-4
/// mm, and a refined fit lands far inside it.
const WITHIN: f64 = 1e-3;

/// A direction within this of the expected one (either way round) is it.
const PARALLEL: f64 = 1e-4;

/// A value a fit found and the value the specimen was built with.
#[derive(Clone, Copy)]
struct Found<T> {
    got: T,
    expected: T,
}

fn along(direction: Found<Unit3>) -> bool {
    direction.got.get().cross(direction.expected.get()).length() < PARALLEL
}

fn near(value: Found<f64>) -> bool {
    (value.got - value.expected).abs() < WITHIN
}

/// A specimen, and points its planes pass through (each plane through one of them).
struct Row {
    name: &'static str,
    soup: Soup,
    anchors: Vec<Point3>,
}

/// Whether a surface carries the numbers of the one its specimen was cut from.
fn true_to(surface: &RecognisedSurface, anchors: &[Point3]) -> Result<(), String> {
    let fine = match surface {
        RecognisedSurface::Plane(plane) => {
            let square = along(Found { got: plane.normal, expected: Unit3::Z })
                || along(Found { got: plane.normal, expected: Unit3::X })
                || along(Found { got: plane.normal, expected: Unit3::Y });
            square && anchors.iter().any(|p| plane.depth(*p).abs() < WITHIN)
        }
        RecognisedSurface::Cylinder(found) => {
            near(Found { got: found.radius().mm, expected: CYLINDER_RADIUS })
                && along(Found { got: found.axis().direction, expected: Unit3::Z })
                && found.axis().distance(Point3::ORIGIN) < WITHIN
        }
        RecognisedSurface::Cone(found) => {
            let half = (CONE_RADIUS / CONE_HEIGHT).atan();
            near(Found { got: found.half_angle.to_radians(), expected: half })
                && found.apex.distance(Point3 { x: 0.0, y: 0.0, z: CONE_HEIGHT }) < WITHIN
                && along(Found { got: found.axis, expected: Unit3::Z })
        }
        RecognisedSurface::Sphere(found) => {
            near(Found { got: found.radius.mm, expected: SPHERE_RADIUS })
                && found.centre.distance(Point3::ORIGIN) < WITHIN
        }
        RecognisedSurface::Torus(found) => {
            near(Found { got: found.major.mm, expected: TORUS_MAJOR })
                && near(Found { got: found.minor.mm, expected: TORUS_MINOR })
                && along(Found { got: found.axis, expected: Unit3::Z })
                && found.centre.distance(Point3::ORIGIN) < WITHIN
        }
        RecognisedSurface::Helix(_)
        | RecognisedSurface::RoundHelix(_)
        | RecognisedSurface::Coil(_)
        | RecognisedSurface::Spline(_)
        | RecognisedSurface::Free(_) => false,
    };
    if fine { Ok(()) } else { Err(format!("{surface:?}")) }
}

#[test]
fn every_fitted_surface_carries_the_numbers_it_was_cut_from() {
    let origin = Point3::ORIGIN;
    let table = [
        Row { name: "box", soup: cuboid(3), anchors: vec![origin, Point3 { x: BOX_X, y: BOX_Y, z: BOX_Z }] },
        Row {
            name: "cylinder",
            soup: cylinder(0.02),
            anchors: vec![origin, Point3 { x: 0.0, y: 0.0, z: CYLINDER_HEIGHT }],
        },
        Row { name: "cone", soup: cone(0.02), anchors: vec![origin] },
        Row { name: "sphere", soup: sphere(0.02), anchors: Vec::new() },
        Row { name: "torus", soup: torus(0.02), anchors: Vec::new() },
    ];
    let mut failures = Vec::new();
    for Row { name, soup, anchors } in table {
        let mesh = soup.mesh().expect("a generated mesh");
        let found =
            recognise(&mesh, &RecogniseSettings::default(), &Exact, None, &Counting::never()).expect("a recognition");
        for face in &found.faces {
            match face {
                RecognisedFace::Surface(face) => {
                    if let Err(wrong) = true_to(&face.surface, &anchors) {
                        failures.push(format!("{name}: {wrong}"));
                    }
                }
                RecognisedFace::Mesh(patch) => {
                    failures.push(format!("{name}: {} triangles left as mesh", patch.triangles.len()));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
