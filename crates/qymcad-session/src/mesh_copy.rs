//! The copy of a bare mesh an add-on keeps of a body it works on. The one job owned here: which bytes such a copy is -
//! a binary PLY, its corners as doubles that read back to the bit, told from an exact shape by the first bytes of the
//! file - and the drawing of it. A relief or a scan has no exact shape for the kernel to save, and a machining cuts it
//! by its triangles.

use std::sync::Arc;

use qymcad_io::{
    FileUnit, FileUnitSeen, FormatId, MeshNode, MeshPiece, MeshTree, NoSideFiles, NodeContent, ReadLimits, read_mesh,
    write_mesh,
};
use qymcad_kernel_port::{Drawn, NodeKey};
use qymcad_math::Placement;
use qymcad_mesh::Mesh;
use qymcad_rebuild::drawn_mesh;

/// The first bytes of a PLY file; the kernel's shapes begin otherwise.
const MARK: &[u8] = b"ply\n";

/// The bytes of the copy of `mesh`; `None` for one of no triangle, or of more than the format counts.
pub(crate) fn mesh_bytes(mesh: &Mesh) -> Option<Arc<[u8]>> {
    let piece = MeshPiece { mesh: mesh.clone(), colour: None, triangle_colours: Vec::new() };
    let node = MeshNode { name: None, parent: None, place: Placement::IDENTITY, content: NodeContent::Piece(piece) };
    let tree = MeshTree::new(vec![node], FileUnitSeen::Stated(FileUnit::Millimetre)).ok()?;
    write_mesh(&tree, FormatId::Ply).ok().map(Arc::from)
}

/// Whether `bytes` are a copy of a bare mesh, not of an exact shape.
pub(crate) fn of_mesh(bytes: &[u8]) -> bool {
    bytes.starts_with(MARK)
}

/// THE COPY `bytes` OF A BARE MESH, DRAWN as a body of the mesh is ([`drawn_mesh`]); `None` for bytes that do not read.
pub(crate) fn mesh_drawn(bytes: &[u8]) -> Option<Drawn> {
    let tree = read_mesh(bytes, FormatId::Ply, &ReadLimits::STANDARD, &NoSideFiles).ok()?;
    let piece = tree.into_nodes().into_iter().find_map(|node| match node.content {
        NodeContent::Piece(piece) => Some(piece),
        NodeContent::Group | NodeContent::Repeat { .. } => None,
    })?;
    drawn_mesh(piece.mesh, NodeKey::from_bits(0)).ok()
}
