//! A closed tube about the Z axis, the body the checks of a section and of a cylinder cut and read.

use core::f64::consts::TAU;

use qymcad_math::Point3;
use qymcad_mesh::{Mesh, Triangle};

/// The size of a tube along the Z axis.
pub(crate) struct Tube {
    pub(crate) outer: f64,
    pub(crate) inner: f64,
    pub(crate) height: f64,
    pub(crate) segments: u32,
}

/// A circle of the tube's vertices: its radius and height.
struct Level {
    radius: f64,
    z: f64,
}

/// A closed tube of shared vertices, wound outward: the outer wall's triangles first, then the inner wall's, then
/// the two ends'.
pub(crate) fn tube(t: &Tube) -> Mesh {
    let n = t.segments;
    let levels = [
        Level { radius: t.outer, z: 0.0 },
        Level { radius: t.outer, z: t.height },
        Level { radius: t.inner, z: 0.0 },
        Level { radius: t.inner, z: t.height },
    ];
    let mut verts = Vec::new();
    for level in levels {
        for k in 0..n {
            let turn = TAU * f64::from(k) / f64::from(n);
            verts.push(Point3 { x: level.radius * turn.cos(), y: level.radius * turn.sin(), z: level.z });
        }
    }
    let ring = |level: u32| move |k: u32| level * n + k % n;
    let outer_bottom = ring(0);
    let outer_top = ring(1);
    let inner_bottom = ring(2);
    let inner_top = ring(3);
    let mut tris = Vec::new();
    for k in 0..n {
        tris.push([outer_bottom(k), outer_bottom(k + 1), outer_top(k + 1)]);
        tris.push([outer_bottom(k), outer_top(k + 1), outer_top(k)]);
    }
    for k in 0..n {
        tris.push([inner_bottom(k), inner_top(k + 1), inner_bottom(k + 1)]);
        tris.push([inner_bottom(k), inner_top(k), inner_top(k + 1)]);
    }
    for k in 0..n {
        tris.push([outer_top(k), outer_top(k + 1), inner_top(k + 1)]);
        tris.push([outer_top(k), inner_top(k + 1), inner_top(k)]);
        tris.push([outer_bottom(k), inner_bottom(k + 1), outer_bottom(k + 1)]);
        tris.push([outer_bottom(k), inner_bottom(k), inner_bottom(k + 1)]);
    }
    Mesh::new(verts, tris.into_iter().map(Triangle::from).collect()).unwrap()
}
