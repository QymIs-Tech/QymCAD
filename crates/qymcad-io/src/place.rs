//! The placements of files, taken into the program's types: every matrix a format writes becomes an [`Affine3`]
//! here, and a placement of a piece is split into the rigid [`Placement`] a component holds and the rest, which the
//! reader bakes into the geometry.
//!
//! A component stands rigidly in its group. A file's transform may also scale, shear or mirror (a glTF node, a 3MF
//! component); such a transform is split into the turn nearest to it and what is left over ([`Affine3::split`]), and
//! the left-over goes into the mesh under it. So a model its author scaled keeps its tree, and only its numbers
//! change.

use qymcad_math::{Affine3, Matrix3, Placement, Vec3};

/// Below this share of its size cubed the determinant of a map is zero: the map flattens space and no rotation is
/// nearest to it. 1e-12 lies far under any scale a file writes (a scale of 1e-3 cubed is 1e-9) and far above the
/// rounding of a product of unit-scale numbers.
const FLAT_MAP: f64 = 1e-12;

/// The map that leaves every point where it is.
pub(crate) fn identity() -> Affine3 {
    Affine3::from(Placement::IDENTITY)
}

/// The map of a linear part and no shift.
pub(crate) fn linear(m: Matrix3) -> Affine3 {
    Affine3 { linear: m, shift: Vec3::ZERO }
}

/// A map split for a piece: the rigid placement a component holds, and the rest the reader bakes into the mesh.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RigidSplit {
    /// The placement: the nearest turn and the shift.
    pub(crate) place: Placement,
    /// What is left beyond the turn, applied before it.
    pub(crate) rest: Affine3,
}

/// `map` as a placement and a rest: `map = place after rest`. A map that flattens space (a scale of 0, which hides
/// a glTF node) keeps its shift as the placement and the whole linear part as the rest.
pub(crate) fn rigid_split(map: Affine3) -> RigidSplit {
    let m = map.linear;
    let size = (m.x.dot(m.x) + m.y.dot(m.y) + m.z.dot(m.z)).sqrt();
    if !size.is_finite() || m.determinant().abs() < FLAT_MAP * size.powi(3) {
        return RigidSplit { place: Placement::shift(map.shift), rest: linear(m) };
    }
    let parts = map.split();
    RigidSplit { place: parts.rigid, rest: linear(parts.rest) }
}
