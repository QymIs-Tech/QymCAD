//! A mesh whose every triangle has corners of its own, as a triangle file holds them.

use qymcad_mesh::{Mesh, Triangle};

/// The mesh with every triangle on corners of its own, three new vertices a triangle: a triangle file's soup.
pub(crate) fn unshared(mesh: &Mesh) -> Mesh {
    let mut verts = Vec::new();
    let mut tris = Vec::new();
    for placed in mesh.placed_triangles() {
        let base = u32::try_from(verts.len()).expect("fewer than 2^32 vertices");
        verts.extend(placed.corners);
        tris.push(Triangle::from([base, base + 1, base + 2]));
    }
    Mesh::new(verts, tris).expect("a soup of a mesh")
}
