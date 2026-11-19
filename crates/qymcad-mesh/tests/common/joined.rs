//! Several meshes joined into one.

use qymcad_mesh::{Mesh, Triangle};

/// The meshes as one: their vertices one after another, every triangle renumbered into its own mesh's run.
pub(crate) fn joined(parts: &[Mesh]) -> Mesh {
    let mut verts = Vec::new();
    let mut tris = Vec::new();
    for part in parts {
        let base = u32::try_from(verts.len()).expect("fewer than 2^32 vertices");
        verts.extend_from_slice(part.vertices());
        tris.extend(part.triangles().iter().map(|t| Triangle::from(t.corners.map(|c| base + c.get()))));
    }
    Mesh::new(verts, tris).expect("joined meshes")
}
