//! An open wall of a cylinder or a cone in bands.

use core::f64::consts::TAU;

use qymcad_math::Point3;
use qymcad_mesh::{Mesh, Triangle};

/// Which way the triangles of a wall face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Facing {
    /// Away from the axis: the wall of a shaft.
    Out,
    /// Toward the axis: the wall of a bore.
    In,
}

/// An open wall about Z from z = 0 to `height`: its radius runs from `bottom` to `top` (a cylinder when equal, a
/// cone otherwise), `segments` around and `bands` rings of quadrilaterals up.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Wall {
    /// The radius at z = 0.
    pub(crate) bottom: f64,
    /// The radius at z = `height`.
    pub(crate) top: f64,
    /// The height.
    pub(crate) height: f64,
    /// The corners of every ring.
    pub(crate) segments: u32,
    /// The bands of quadrilaterals from bottom to top, one at least.
    pub(crate) bands: u32,
    /// Which way the triangles face.
    pub(crate) facing: Facing,
}

impl Wall {
    /// The mesh: band `j` of the wall is triangles `2 segments j .. 2 segments (j + 1)`.
    pub(crate) fn mesh(&self) -> Mesh {
        let n = self.segments;
        let bands = self.bands.max(1);
        let mut verts = Vec::new();
        for j in 0..=bands {
            let share = f64::from(j) / f64::from(bands);
            let radius = self.bottom + (self.top - self.bottom) * share;
            for k in 0..n {
                let turn = TAU * f64::from(k) / f64::from(n);
                verts.push(Point3 { x: radius * turn.cos(), y: radius * turn.sin(), z: self.height * share });
            }
        }
        let at = |j: u32, k: u32| j * n + k % n;
        let mut tris = Vec::new();
        for j in 0..bands {
            for k in 0..n {
                let low = at(j, k);
                let low_next = at(j, k + 1);
                let high = at(j + 1, k);
                let high_next = at(j + 1, k + 1);
                match self.facing {
                    Facing::Out => {
                        tris.push(Triangle::from([low, low_next, high]));
                        tris.push(Triangle::from([low_next, high_next, high]));
                    }
                    Facing::In => {
                        tris.push(Triangle::from([low, high, low_next]));
                        tris.push(Triangle::from([low_next, high, high_next]));
                    }
                }
            }
        }
        Mesh::new(verts, tris).expect("a wall")
    }
}
