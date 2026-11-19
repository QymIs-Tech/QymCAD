//! The box of side 10 the checks of the mesh cut, lighten and stretch.

use qymcad_math::{Point3, Vec3};
use qymcad_mesh::{Mesh, Triangle};

/// One side of a box: a corner and the two edges from it whose cross product points out of the box.
struct Side {
    origin: Vec3,
    u: Vec3,
    v: Vec3,
}

/// A box of side 10 from the origin, each side a grid of `cells` x `cells` squares with its own vertices, as a mesh
/// file brings it: the corners along the box's edges are there once per side.
pub(crate) fn cube(cells: u32) -> Mesh {
    let x = Vec3 { x: 10.0, y: 0.0, z: 0.0 };
    let y = Vec3 { x: 0.0, y: 10.0, z: 0.0 };
    let z = Vec3 { x: 0.0, y: 0.0, z: 10.0 };
    let sides = [
        Side { origin: Vec3::ZERO, u: y, v: x },
        Side { origin: z, u: x, v: y },
        Side { origin: Vec3::ZERO, u: x, v: z },
        Side { origin: y, u: z, v: x },
        Side { origin: Vec3::ZERO, u: z, v: y },
        Side { origin: x, u: y, v: z },
    ];
    let mut verts = Vec::new();
    let mut tris = Vec::new();
    let share = |k: u32| f64::from(k) / f64::from(cells);
    for side in sides {
        let base = u32::try_from(verts.len()).unwrap();
        for j in 0..=cells {
            for i in 0..=cells {
                verts.push(Point3::from_vec(side.origin + side.u * share(i) + side.v * share(j)));
            }
        }
        let row = |j: u32| base + j * (cells + 1);
        for j in 0..cells {
            for i in 0..cells {
                tris.push(Triangle::from([row(j) + i, row(j) + i + 1, row(j + 1) + i + 1]));
                tris.push(Triangle::from([row(j) + i, row(j + 1) + i + 1, row(j + 1) + i]));
            }
        }
    }
    Mesh::new(verts, tris).unwrap()
}
