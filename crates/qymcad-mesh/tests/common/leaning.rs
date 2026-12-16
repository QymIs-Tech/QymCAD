//! Whether a surface closes.

use qymcad_math::Vec3;
use qymcad_mesh::Mesh;

/// The areas of the triangles with their normals, summed: nothing for a closed surface.
pub(crate) fn leaning(mesh: &Mesh) -> Vec3 {
    mesh.placed_triangles().fold(Vec3::ZERO, |sum, triangle| sum + triangle.area_vector())
}
