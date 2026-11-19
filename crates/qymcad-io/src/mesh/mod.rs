//! The mesh formats: one reader and one writer per format, reached through [`read_mesh`] and [`write_mesh`] by the
//! format's row of the table.

mod amf;
mod gltf;
mod gltf_write;
mod obj;
mod ply;
mod stl;
mod threemf;
mod threemf_write;

use qymcad_math::Point3;
use qymcad_mesh::{Mesh, Triangle};

use crate::format::FormatId;
use crate::limits::{Budget, ReadLimits};
use crate::refusal::FileRefusal;
use crate::side::SideFiles;
use crate::tree::MeshTree;

/// The tree a mesh file holds, read from its bytes.
///
/// `beside` gives the files the read one names beside itself (glTF buffers, OBJ materials); a name leaving the
/// file's folder is refused there.
///
/// # Errors
///
/// A [`FileRefusal`]: [`FileRefusal::NotReadHere`] for a format that is no mesh, else what the format's reader
/// found - bytes of another format, a number that is not finite, an index out of range, nesting past the limit of
/// [`qymcad_value::Limits`], more pieces or triangles than `limits`, nothing to read.
pub fn read_mesh(
    bytes: &[u8],
    format: FormatId,
    limits: &ReadLimits,
    beside: &dyn SideFiles,
) -> Result<MeshTree, FileRefusal> {
    let mut budget = Budget::new(limits);
    let tree = match format {
        FormatId::Stl => stl::read(bytes, &mut budget)?,
        FormatId::Obj => obj::read(bytes, &mut budget, beside)?,
        FormatId::Ply => ply::read(bytes, &mut budget)?,
        FormatId::Glb => gltf::read(bytes, &mut budget, beside)?,
        FormatId::ThreeMf => threemf::read(bytes, &mut budget)?,
        FormatId::Amf => amf::read(bytes, &mut budget)?,
        FormatId::Qcad | FormatId::Qpart | FormatId::Step | FormatId::Iges | FormatId::Dxf | FormatId::Svg => {
            return Err(FileRefusal::NotReadHere { format });
        }
    };
    if tree.triangle_count() == 0 {
        return Err(FileRefusal::Empty { format });
    }
    Ok(tree)
}

/// The bytes of a mesh file holding `tree`, with what the format keeps of it ([`crate::Format::keeps`]): a format
/// of one level gets the pieces where they stand in the world, a format of one mesh gets every triangle in one.
///
/// # Errors
///
/// [`FileRefusal::NotWrittenHere`] for a format that is no mesh; [`FileRefusal::Empty`] for a tree with no
/// triangle; [`FileRefusal::TooMany`] past what the format counts; [`FileRefusal::Mesh`] when a piece moved to the
/// world lands past the farthest coordinate.
pub fn write_mesh(tree: &MeshTree, format: FormatId) -> Result<Vec<u8>, FileRefusal> {
    if tree.triangle_count() == 0 {
        return Err(FileRefusal::Empty { format });
    }
    match format {
        FormatId::Stl => stl::write(tree),
        FormatId::Obj => obj::write(tree),
        FormatId::Ply => ply::write(tree),
        FormatId::Glb => gltf_write::write(tree),
        FormatId::ThreeMf => threemf_write::write(tree),
        FormatId::Amf => amf::write(tree),
        FormatId::Qcad | FormatId::Qpart | FormatId::Step | FormatId::Iges | FormatId::Dxf | FormatId::Svg => {
            Err(FileRefusal::NotWrittenHere { format })
        }
    }
}

/// A mesh being read: vertices and triangles pushed in file order, checked once when it is made.
#[derive(Clone, Debug, Default)]
pub(crate) struct MeshBuild {
    pub(crate) verts: Vec<Point3>,
    pub(crate) tris: Vec<Triangle>,
}

impl MeshBuild {
    /// The mesh, checked by [`Mesh::new`].
    pub(crate) fn finish(self) -> Result<Mesh, FileRefusal> {
        Ok(Mesh::new(self.verts, self.tris)?)
    }

    /// The vertex count as the base of the indices of what follows.
    pub(crate) fn base(&self) -> Result<u32, FileRefusal> {
        crate::numbers::index_u32(self.verts.len())
            .ok_or(FileRefusal::Mesh { refusal: qymcad_mesh::MeshRefusal::TooManyVertices { count: self.verts.len() } })
    }
}

/// The bytes of a little-endian `u32` at `at`.
pub(crate) fn le_u32(bytes: &[u8], at: usize) -> Option<u32> {
    let four: [u8; 4] = bytes.get(at..at.checked_add(4)?)?.try_into().ok()?;
    Some(u32::from_le_bytes(four))
}

/// The number written in its shortest form that reads back to the same bits.
pub(crate) fn shortest(value: f64) -> String {
    format!("{value}")
}
