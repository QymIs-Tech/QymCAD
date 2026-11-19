//! A corner where faces meet at a graze stays by the corner of the mesh: the faces barely tell the point along them.

use qymcad_math::{Plane, Point3, Unit3, Vec3};

use super::place;
use crate::surface::Surface;

/// How far the corner may go from the mesh's corner, mm.
const STAYS_WITHIN: f64 = 0.01;

#[test]
fn a_corner_of_grazing_faces_stays_by_its_mesh_corner() {
    let tilt: f64 = 1e-4;
    let up = |normal: Vec3| normal.unit().expect("a normal");
    let flat = Surface::Plane(Plane { origin: Point3::ORIGIN, normal: Unit3::Z });
    let grazing = Surface::Plane(Plane {
        origin: Point3 { x: 10.0, y: 0.0, z: 0.0 },
        normal: up(Vec3 { x: -tilt.sin(), y: 0.0, z: tilt.cos() }),
    });
    let across = Surface::Plane(Plane { origin: Point3::ORIGIN, normal: Unit3::Y });
    let at = place(Point3::ORIGIN, &[&flat, &grazing, &across]);
    let moved = at.distance(Point3::ORIGIN);
    assert!(moved < STAYS_WITHIN, "the corner went {moved} mm off, to {at:?}");
}
