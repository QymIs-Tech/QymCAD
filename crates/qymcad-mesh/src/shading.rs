//! The normals a mesh is shaded by: at the corners of triangles with a crease angle, and at the vertices.

use qymcad_math::{Angle, Unit3, Vec3, unpack_direction};

use crate::mesh::{Mesh, Triangle3};
use crate::topology::VertexStar;

impl Mesh {
    /// The smoothed normal at every corner of every triangle, `3 * t + k` for corner `k` of triangle `t`, smoothed
    /// only where the surface turns by less than `crease` between two triangles.
    ///
    /// For a mesh that shares its vertices across its sharp edges too (a mesh from a file), where
    /// [`Mesh::vertex_normals`] would smooth the light over every edge: a corner takes the area-weighted normals of
    /// the triangles around its vertex that turn from its own by less than the crease, so a fillet stays round and
    /// an edge stays sharp. `None` at the corners of a triangle with no area: it faces no way, so no neighbour is
    /// within the crease of it.
    #[must_use]
    pub fn corner_normals(&self, crease: Angle) -> Vec<Option<Unit3>> {
        let raw: Vec<Vec3> = self.placed_triangles().map(Triangle3::area_vector).collect();
        let unit: Vec<Option<Unit3>> = raw.iter().copied().map(Vec3::unit).collect();
        let star = VertexStar::of(self);
        let cos = crease.cos();
        let mut out = Vec::with_capacity(self.triangles().len() * 3);
        for (t, own) in self.triangles().iter().zip(&unit) {
            for corner in t.corners {
                let mut sum = Vec3::ZERO;
                for s in star.around(corner) {
                    let near = match (unit[s.slot()], own) {
                        (Some(other), Some(mine)) => other.get().dot(mine.get()) >= cos,
                        (None, _) | (_, None) => false,
                    };
                    if near {
                        sum += raw[s.slot()];
                    }
                }
                out.push(sum.unit().or(*own));
            }
        }
        out
    }

    /// The normal at every vertex for smooth shading: the surface's own normal where the kernel gave one, otherwise
    /// the area-weighted mean of the normals of the triangles around the vertex.
    ///
    /// The weighted mean needs no angle rule on a kernel's mesh: it is laid face by face, so across a sharp edge the
    /// vertices are distinct and are not averaged, while inside one smooth face they are shared and the light runs
    /// smooth. The surface's own normal is still preferred: a mean of the triangles stood up to 6.4 deg off a
    /// sphere's normal and broke the light along its seam and where a rounding meets the face it is tangent to.
    /// `None` at a vertex of triangles with no area only.
    #[must_use]
    pub fn vertex_normals(&self) -> Vec<Option<Unit3>> {
        let mut sums = vec![Vec3::ZERO; self.vertices().len()];
        for t in self.triangles() {
            let doubled = self.place(*t).area_vector();
            for corner in t.corners {
                sums[corner.slot()] += doubled;
            }
        }
        let averaged = sums.into_iter().map(Vec3::unit);
        if self.normals().len() == self.vertices().len() {
            averaged.zip(self.normals()).map(|(mean, own)| unpack_direction(*own).or(mean)).collect()
        } else {
            averaged.collect()
        }
    }
}
