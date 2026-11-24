//! The ask records of the operations on faces of a held body: shell, thicken, draft, push, remove, split, the surface
//! layer (copy, offset, patch, replace, stitch) and trim. Faces and edges are named, never indexed: a name survives
//! an edit above in the timeline, an index does not.

use qymcad_math::{Angle, Length, Plane, Point3, Unit3};

use crate::{BodyKey, ChainReach, NameId};

/// Which way the wall of a shell goes from the faces it is measured on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellSide {
    /// Taken out of the body; the outer surface stays.
    Inward,
    /// Added outside; the inner surface stays.
    Outward,
    /// Half on each side of the surface.
    Centred,
}

/// A shell: the faces opened, walls of a thickness left, each inner wall named after the face it is the image of.
#[derive(Clone, Debug, PartialEq)]
pub struct ShellAsk {
    /// The wall thickness, above zero.
    pub thickness: Length,
    /// Which way the wall goes.
    pub side: ShellSide,
    /// The faces opened; at least one of them must be on the body.
    pub open: Vec<NameId>,
    /// Whether they take along the faces running on tangentially from them.
    pub reach: ChainReach,
}

/// Where a thickened plate goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlateJoin {
    /// A body of its own.
    Apart,
    /// United with a held body (the part the face was taken from), so the part stays one body.
    Into {
        /// The body it joins.
        body: BodyKey,
    },
}

/// A thickening: a face of the source body becomes a plate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThickenAsk {
    /// The face.
    pub face: NameId,
    /// The thickness, signed: positive along the face's normal, out of the material.
    pub thickness: Length,
    /// Where the plate goes.
    pub join: PlateJoin,
}

/// A draft: faces tilted about a neutral plane so a mould comes out along the pull.
#[derive(Clone, Debug, PartialEq)]
pub struct DraftAsk {
    /// The faces to tilt, one or more.
    pub faces: Vec<NameId>,
    /// The lean, strictly between zero and a quarter turn.
    pub angle: Angle,
    /// The direction the mould is drawn in.
    pub pull: Unit3,
    /// The plane where the faces keep their size.
    pub neutral: Plane,
}

/// A push of one face along its own normal: positive adds material, negative removes it. The result follows the
/// exact surface, not its tessellation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PushAsk {
    /// The face.
    pub face: NameId,
    /// The distance, not zero.
    pub distance: Length,
}

/// A set of faces of the source body: what is removed, or what is copied into a sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FaceSet {
    /// The faces, one or more.
    pub faces: Vec<NameId>,
}

/// A split of the faces a plane crosses, the body staying one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitFacesAsk {
    /// The cutting plane.
    pub plane: Plane,
}

/// An offset of faces into a sheet of their own: each face moved along its normal. A round face moved to or past its
/// axis is refused with its radius.
#[derive(Clone, Debug, PartialEq)]
pub struct OffsetAsk {
    /// The faces, one or more.
    pub faces: Vec<NameId>,
    /// The distance along the normals, signed.
    pub distance: Length,
}

/// How a patch meets the faces beside its boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Continuity {
    /// Tangent to the face beside each boundary edge, where there is one.
    Tangent,
    /// Touching the boundary only.
    Position,
}

/// A patch: a surface spanned over a chain of edges of the source body. One closed edge (the rim of a hole) bounds a
/// patch alone.
#[derive(Clone, Debug, PartialEq)]
pub struct PatchAsk {
    /// The boundary edges.
    pub edges: Vec<NameId>,
    /// How it meets the faces beside.
    pub continuity: Continuity,
}

/// Faces of the source body replaced by a held sheet. If the sheet does not close the opening, the count of edges it
/// leaves free is said.
#[derive(Clone, Debug, PartialEq)]
pub struct ReplaceAsk {
    /// The faces replaced.
    pub faces: Vec<NameId>,
    /// The sheet put in their place.
    pub surface: BodyKey,
}

/// Held sheets stitched along shared edges into one surface; a surface that closes becomes a solid.
#[derive(Clone, Debug, PartialEq)]
pub struct StitchAsk {
    /// The sheets, two or more.
    pub sheets: Vec<BodyKey>,
    /// The largest gap between edges that are joined.
    pub gap: Length,
}

/// A trim of the source body by a held tool body: the piece nearest a point is kept.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrimAsk {
    /// The tool.
    pub tool: BodyKey,
    /// A point on the side kept.
    pub keep: Point3,
}
