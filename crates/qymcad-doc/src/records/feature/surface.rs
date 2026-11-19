//! The operations on surfaces and on the faces of a body as a surface: copy, offset, replace, patch, stitch, trim,
//! and the splits of faces and bodies by a plane.

use super::{BasePlane, BodyRef, BodySlot, Deserialize, Id, PlaneRec, Point3, Serialize, TopoRef, Value};

/// Faces of a body copied out as a sheet of its own. The source is read, not consumed: the body stays while the copy
/// lives its own life, and returns to the body through a face replacement.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FaceCopyFeature {
    /// The body.
    pub source: BodyRef,
    /// The faces.
    pub faces: TopoRef,
}

/// Faces of a body (or a whole sheet) copied out as a sheet moved along their normals: outward for the faces of a
/// solid, a negative offset going in, zero a copy in place. The source is read, not consumed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OffsetSurfaceFeature {
    /// The body.
    pub source: BodyRef,
    /// The faces.
    pub faces: TopoRef,
    /// How far along the normals (key [`crate::FeatureField::OffsetDistance`]).
    pub offset: Value,
}

/// Faces of a body replaced by a sheet: a face taken off, edited on its own and returned. Both inputs are consumed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurfaceReplaceFeature {
    /// The body.
    pub source: BodyRef,
    /// The faces replaced.
    pub faces: TopoRef,
    /// The sheet put in their place.
    pub surface: BodyRef,
}

/// A surface spanned over a chain of edges of a body; the body is read, not consumed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PatchFeature {
    /// The body.
    pub source: BodyRef,
    /// The edges.
    pub edges: TopoRef,
    /// How the patch meets the faces beside the edges.
    pub meeting: PatchMeeting,
}

/// How a patch meets the faces beside its edges.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PatchMeeting {
    /// In position only: the seam can be seen and felt.
    Touching,
    /// Tangent to the faces beside the edges: a smooth seam.
    Tangent,
}

/// Sheets sewn into one surface; a closed result is a solid. Every input is consumed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StitchFeature {
    /// The sheets.
    pub sheets: Vec<BodyRef>,
    /// The widest gap sewn shut, in mm (key [`crate::FeatureField::StitchTolerance`]).
    pub tolerance: Value,
}

/// A sheet cut by a body, the piece nearest a point kept.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrimFeature {
    /// The sheet.
    pub sheet: BodyRef,
    /// The body that cuts it.
    pub tool: BodyRef,
    /// Where the person clicked the piece to keep, in the part's frame. A point rather than a piece number: a number
    /// belongs to one traversal order and points at another piece after the base is edited.
    pub keep: Point3,
}

/// Faces split by a plane, the body left whole: one body, more faces.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SplitFaceFeature {
    /// The body.
    pub source: BodyRef,
    /// The plane.
    pub plane: FeaturePlane,
    /// The shift of the plane along its normal (key [`crate::FeatureField::SplitOffset`]).
    pub offset: Value,
}

/// A body split by a plane into pieces, each a body of the same part. The pieces take the node's slots from bottom to
/// top along the normal when they first appear; booleans between them work, and a piece becomes a part of its own
/// only by [`crate::PieceFeature`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SplitBodyFeature {
    /// The body.
    pub source: BodyRef,
    /// The plane.
    pub plane: FeaturePlane,
    /// The shift of the plane along its normal (key [`crate::FeatureField::SplitOffset`]), so a cut can stand next to
    /// a plane without a datum made for one number.
    pub offset: Value,
    /// How many pieces the split leaves, as the tool saw it when the person applied it (two of a block, three of a U
    /// across its arms): what the intent of the node is checked against, so a later edit above it that makes the plane
    /// miss an arm turns the node red instead of quietly leaving fewer pieces.
    pub pieces: qymcad_kernel_port::PieceCount,
    /// The pieces the person deleted, by slot: the split still parts the body into [`SplitBodyFeature::pieces`]
    /// pieces (its intent is checked against all of them), and the rebuild leaves these slots out of what the node
    /// makes. A piece is no node of its own, so deleting one is written here; deleting the node would take every
    /// piece with it and bring back the body before the split.
    #[serde(default)]
    pub dropped: Vec<BodySlot>,
}

/// A plane a node cuts, splits or mirrors by: read at every rebuild, so the node follows a datum or a face that moves.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum FeaturePlane {
    /// A base plane of the part.
    World(BasePlane),
    /// A datum plane.
    Datum(Id<PlaneRec>),
    /// The plane of a planar face, held by its topological name.
    Face(TopoRef),
}
