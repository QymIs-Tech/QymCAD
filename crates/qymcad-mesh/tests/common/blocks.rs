//! A box of any size anywhere, made of the box of side 10 stretched into place.

use qymcad_math::{Affine3, Matrix3, Vec3};
use qymcad_mesh::Mesh;

/// Where a box stands: its least corner and its size.
#[derive(Clone, Copy)]
pub(crate) struct Block {
    /// The least corner.
    pub(crate) min: Vec3,
    /// The size along X, Y and Z.
    pub(crate) size: Vec3,
}

/// The box of `block`, made of the box of side 10 of `common/cube.rs` stretched into place.
pub(crate) fn box_at(block: Block) -> Mesh {
    let linear = Matrix3 {
        x: Vec3 { x: block.size.x / 10.0, y: 0.0, z: 0.0 },
        y: Vec3 { x: 0.0, y: block.size.y / 10.0, z: 0.0 },
        z: Vec3 { x: 0.0, y: 0.0, z: block.size.z / 10.0 },
    };
    crate::cube(1).transformed(Affine3 { linear, shift: block.min }).expect("a box")
}
