//! The operations that bring a body from a file or from a mesh: a solid of an exact file, a piece of a mesh file, a
//! mesh turned into a solid of flat faces, and a mesh recognised into exact surfaces. The original file is embedded in
//! the document ([`SourceRec`]), so a body is raised again from it and a rescale reads it at its own numbers.

use super::{BodyRef, Deserialize, Id, Serialize, SourceRec, Value};

/// A solid of an imported exact file as the base body of a part. Sketches, fillets and booleans build on it as on any
/// body.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImportFeature {
    /// The embedded file.
    pub source: Id<SourceRec>,
    /// Which solid of the file.
    pub solid: SourceItem,
    /// The factor the solid is taken at from the file's own numbers; 1 is the file as it is. A file can name the
    /// wrong unit (key [`crate::FeatureField::Scale`]).
    pub scale: Value,
    /// The colours the file gives single faces of the solid, by the place of each face among the faces of the solid
    /// as read ([`qymcad_kernel_port::FaceIndex`]). Authored: what the file said, kept as it said it. The faces have
    /// no topological names before the solid is first built, so the rebuild maps each place to the name of the face
    /// it lands as; a colour keyed by name here would need a build to be landed at all.
    pub face_colours: Vec<qymcad_kernel_port::ReadFaceColour>,
}

/// A piece of an imported mesh file as the body of a part. Apart from [`ImportFeature`] on purpose: a mesh piece never
/// has an exact body, its mesh is the geometry and it is exported as a mesh.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MeshPieceFeature {
    /// The embedded file.
    pub source: Id<SourceRec>,
    /// Which piece of the file, in the order the reader gave them.
    pub piece: SourceItem,
    /// The factor the piece is taken at from the file's own numbers; 1 is the file as it is (key
    /// [`crate::FeatureField::Scale`]).
    pub scale: Value,
}

/// The place of a solid or a piece among those a file was read into: stable for one file, which is never re-read
/// differently, since the file is embedded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SourceItem {
    /// The place, from 0.
    pub index: u32,
}

/// A mesh body turned into a solid a person can cut and drill: every triangle a flat face, flat neighbours merged,
/// sewn - a polyhedron, not the exact geometry a recognition gives. The mesh body is consumed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MeshSolidFeature {
    /// The mesh body.
    pub source: BodyRef,
    /// The deviation in mm the mesh is made lighter within first, edges collapsed by their quadric error; zero keeps
    /// every triangle (key [`crate::FeatureField::Simplify`]).
    pub simplify: Value,
}

/// A mesh body recognised into a body of exact surfaces: planes, cylinders, cones, spheres and tori found on it, their
/// edges where those surfaces meet. The mesh body is consumed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MeshRecognisedFeature {
    /// The mesh body.
    pub source: BodyRef,
    /// The factor on the distance a corner may lie from its surface: 1 for a mesh from an exact model, more for a
    /// coarser one (key [`crate::FeatureField::RecogniseTolerance`]).
    pub tolerance: Value,
    /// The angle between neighbouring triangles above which their common edge is sharp (key
    /// [`crate::FeatureField::SharpAngle`]).
    pub sharp: Value,
    /// The deviation the mesh is made lighter within first, as for [`MeshSolidFeature`] (key
    /// [`crate::FeatureField::Simplify`]).
    pub simplify: Value,
}
