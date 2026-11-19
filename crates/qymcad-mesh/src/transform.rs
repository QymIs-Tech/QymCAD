//! The one move of a mesh by an affine map, and the rule for turning a normal with it.
//!
//! Reported behaviour: a mesh scaled by a negative factor kept its winding, so every triangle faced into the body,
//! the volume came out negative and the light fell on the inside. A map that mirrors ([`Handedness::Mirrored`])
//! turns every triangle's winding over, and the normals turn by the inverse transpose of the linear part, which is
//! right for scale, shear and mirror alike.

use qymcad_math::{Affine3, Handedness, Matrix3, Point3, Unit3, pack_direction, tol, unpack_direction};

use crate::mesh::{Mesh, MeshRefusal, Triangle, check_points};

/// How a linear map turns normals: the inverse transpose, kept as the cofactor matrix and the sign of the
/// determinant (the inverse transpose is the cofactor matrix over the determinant, and only its direction is
/// wanted).
pub(crate) struct NormalMap {
    cofactor: Matrix3,
    sign: f64,
}

impl NormalMap {
    /// The normal map of `linear`.
    ///
    /// Refused when the map flattens space: its determinant is not above [`tol::RANK`] share of the product of the
    /// lengths of its columns (that product is the largest determinant columns of those lengths can have, so the
    /// test does not change when the map is scaled), or a value is not finite.
    pub(crate) fn of(linear: Matrix3) -> Result<NormalMap, MeshRefusal> {
        let Matrix3 { x, y, z } = linear;
        let determinant = linear.determinant();
        let largest = x.length() * y.length() * z.length();
        if !determinant.is_finite() || !largest.is_finite() || determinant.abs() <= tol::RANK.share * largest {
            return Err(MeshRefusal::MapSingular);
        }
        Ok(NormalMap { cofactor: Matrix3 { x: y.cross(z), y: z.cross(x), z: x.cross(y) }, sign: determinant.signum() })
    }

    /// The normal `n` turned by the map.
    pub(crate) fn normal(&self, n: Unit3) -> Option<Unit3> {
        (self.cofactor.apply(n.get()) * self.sign).unit()
    }
}

impl Mesh {
    /// The mesh moved by `by`: every vertex mapped, every normal turned, and the winding of every triangle turned
    /// over when the map mirrors, so the triangles still face out of the body and the volume keeps its sign.
    ///
    /// The one move of a mesh: a shift, a turn about a line, a scale about a point and a mirror are all an
    /// [`Affine3`] (a [`qymcad_math::Placement`] converts with `Affine3::from`).
    ///
    /// # Errors
    ///
    /// [`MeshRefusal::MapSingular`] when the map flattens space or holds a value that is not finite;
    /// [`MeshRefusal::VertexNotFinite`] or [`MeshRefusal::VertexTooFar`] when a moved vertex lands past
    /// [`tol::MAX_COORD`].
    pub fn transformed(&self, by: Affine3) -> Result<Mesh, MeshRefusal> {
        // the identity moves nothing, as the released program lifted a body only through a frame that is not the
        // identity: a vertex at -0 keeps its sign and a normal is not packed again
        if by == Affine3::IDENTITY {
            return Ok(self.clone());
        }
        let map = NormalMap::of(by.linear)?;
        let verts: Vec<Point3> = self.vertices().iter().map(|p| by.point(*p)).collect();
        check_points(&verts)?;
        let tris = match by.split().handedness {
            Handedness::Kept => self.triangles().to_vec(),
            Handedness::Mirrored => self.triangles().iter().copied().map(Triangle::reversed).collect(),
        };
        let normals =
            self.normals().iter().map(|n| pack_direction(unpack_direction(*n).and_then(|d| map.normal(d)))).collect();
        Ok(Mesh::assembled(verts, tris, normals))
    }
}
