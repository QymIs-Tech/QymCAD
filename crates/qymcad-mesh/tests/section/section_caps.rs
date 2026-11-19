//! The cap of a plane section on the bodies the released program held it on and `tests/section.rs` does not: a box
//! with a box-shaped cavity as a second shell, the walls of a C swept along Y, the box cut at 45 deg off Z, an empty
//! mesh, and the cost of ten caps of a 9800-triangle wall, as many as a dragged gizmo asks in ten frames.
//!
//! The cube across its middle and the plane beside it are rows of
//! `tests/section.rs::every_section_of_the_table_gives_its_cap`; the square with a square hole and two points are rows
//! of `tests/triangulate.rs`.

use std::time::{Duration, Instant};

use qymcad_math::{Plane, Point2, Point3, Unit3, Vec3};

use qymcad_mesh::{Mesh, Triangle};

use crate::blocks::{Block, box_at};
use crate::joined::joined;
use crate::walls::{Facing, Wall};
use crate::{Cut, faults, plane};

/// A box 20 x 20 x 20 with a 10 x 10 cavity through z = -1 .. 21 as a second shell wound the same way: the released
/// body, the cavity standing out of both ends.
fn hollow() -> Mesh {
    let outer = box_at(Block { min: Vec3::ZERO, size: Vec3 { x: 20.0, y: 20.0, z: 20.0 } });
    let inner = box_at(Block { min: Vec3 { x: 5.0, y: 5.0, z: -1.0 }, size: Vec3 { x: 10.0, y: 10.0, z: 22.0 } });
    joined(&[outer, inner])
}

/// The walls of a C 30 x 30 in XZ with a 20 x 10 notch open to +X, swept 10 along Y.
fn c_walls() -> Mesh {
    let corner = |x: f64, y: f64| Point2 { x, y };
    let profile = [
        corner(0.0, 0.0),
        corner(30.0, 0.0),
        corner(30.0, 10.0),
        corner(10.0, 10.0),
        corner(10.0, 20.0),
        corner(30.0, 20.0),
        corner(30.0, 30.0),
        corner(0.0, 30.0),
    ];
    swept_walls(&profile, 10.0)
}

fn cuts() -> Vec<Cut> {
    let cube = || box_at(Block { min: Vec3::ZERO, size: Vec3 { x: 10.0, y: 10.0, z: 10.0 } });
    vec![
        Cut {
            name: "a box with a cavity of its own shell, across the middle",
            mesh: hollow(),
            plane: plane(Point3 { x: 0.0, y: 0.0, z: 10.0 }, Vec3 { x: 0.0, y: 0.0, z: 1.0 }),
            area: 400.0 - 100.0,
            regions: 1,
            holes: 1,
        },
        Cut {
            name: "the walls of a C, across the sweep: the C itself, the notch left open",
            mesh: c_walls(),
            plane: plane(Point3 { x: 0.0, y: 5.0, z: 0.0 }, Vec3 { x: 0.0, y: 1.0, z: 0.0 }),
            area: 30.0 * 30.0 - 20.0 * 10.0,
            regions: 1,
            holes: 0,
        },
        Cut {
            name: "a box cut at 45 deg off Z through its centre: 10 by 10 sqrt 2",
            mesh: cube(),
            plane: plane(Point3 { x: 5.0, y: 5.0, z: 5.0 }, Vec3 { x: 0.0, y: 1.0, z: 1.0 }),
            area: 100.0 * 2.0_f64.sqrt(),
            regions: 1,
            holes: 0,
        },
        Cut {
            name: "a box, the plane 40 clear of it",
            mesh: cube(),
            plane: plane(Point3 { x: 0.0, y: 0.0, z: 50.0 }, Vec3 { x: 0.0, y: 0.0, z: 1.0 }),
            area: 0.0,
            regions: 0,
            holes: 0,
        },
        Cut {
            name: "an empty mesh",
            mesh: Mesh::default(),
            plane: plane(Point3::ORIGIN, Vec3 { x: 0.0, y: 0.0, z: 1.0 }),
            area: 0.0,
            regions: 0,
            holes: 0,
        },
    ]
}

#[test]
fn every_released_section_gives_its_cap() {
    let mut failures = Vec::new();
    for cut in cuts() {
        let cap = cut.mesh.section(cut.plane);
        failures.extend(faults(&cut, &cap));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The released budget: 50 ms a frame for ten frames on a body of ten thousand triangles, held in the tier of time of a
/// release build ([`qymcad_math::work::measures_time`]); the budget is ten times what a cap of this size took in the
/// released program. Every run checks the caps themselves.
#[test]
fn ten_caps_of_a_wall_of_ten_thousand_triangles_fit_ten_frames() {
    // the released cylindroid of 100 segments, here as a shaft's wall about a bore's: a ring of 100 corners each
    let shaft = Wall { bottom: 20.0, top: 20.0, height: 49.0, segments: 100, bands: 24, facing: Facing::Out };
    let bore = Wall { bottom: 18.0, top: 18.0, height: 49.0, segments: 100, bands: 24, facing: Facing::In };
    let wall = joined(&[shaft.mesh(), bore.mesh()]);
    assert_eq!(wall.triangles().len(), 9600, "setup: two walls of 24 bands of 100 quadrilaterals");
    let started = Instant::now();
    let mut empty = Vec::new();
    for k in 0..10_u32 {
        let height = 10.0 + f64::from(k) * 0.1;
        let cap = wall.section(Plane { origin: Point3 { x: 0.0, y: 0.0, z: height }, normal: Unit3::Z });
        if cap.triangles.is_empty() {
            empty.push(height);
        }
    }
    let took = started.elapsed();
    assert!(empty.is_empty(), "the walls gave no cap at z = {empty:?}");
    assert!(
        !qymcad_math::work::measures_time() || took < Duration::from_millis(50) * 10,
        "ten caps of {} triangles took {took:?}",
        wall.triangles().len()
    );
}

/// The side walls of the polygon `profile` (in the XZ plane: `x` along X, `y` along Z) swept along Y from y = 0 to
/// `depth`, without its two ends: a section across Y crosses the walls only and closes.
fn swept_walls(profile: &[Point2], depth: f64) -> Mesh {
    let n = u32::try_from(profile.len()).expect("a profile of fewer than 2^32 corners");
    let mut verts = Vec::new();
    for y in [0.0, depth] {
        verts.extend(profile.iter().map(|p| Point3 { x: p.x, y, z: p.y }));
    }
    let mut tris = Vec::new();
    for i in 0..n {
        let j = (i + 1) % n;
        tris.push(Triangle::from([i, j, j + n]));
        tris.push(Triangle::from([i, j + n, i + n]));
    }
    Mesh::new(verts, tris).expect("swept walls")
}
