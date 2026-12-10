//! The ask records of the operations that copy, place, split, combine or bring in whole bodies: split, pattern,
//! mirror, move, boolean, take one solid, a mesh made solid, a mesh recognised, an imported shape landed.

use std::sync::Arc;

use qymcad_math::{Angle, Length, Placement, Plane, Relative};
use qymcad_mesh::Mesh;

use crate::{BodyKey, Joining, ShapeBytes, SolidIndex};

/// A split of the source body by a plane into pieces, kept as one body of several solids ordered along the plane's
/// normal, back to front; each piece becomes a body of its own by [`crate::Work::TakeSolid`]. The order along the
/// normal, not the kernel's, keeps a piece on its body when the plane moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitAsk {
    /// The cutting plane.
    pub plane: Plane,
}

/// A pattern: copies of the source body placed by each placement and united by one fuse, or the copies alone set side
/// by side. The first placement is the source in its own place and keeps its names; every other copy is named as an
/// instance of the node before the union, after which the copies could not be told apart.
#[derive(Clone, Debug, PartialEq)]
pub struct PatternAsk {
    /// The placements, the identity first, two or more in all.
    pub copies: Vec<Placement>,
    /// Whether the copies are united with the source or stand apart from it and from one another.
    pub joins: PatternJoins,
}

/// What a pattern of a body makes of its copies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatternJoins {
    /// The source and its copies united into one body.
    United,
    /// The copies alone, not united, each a solid of its own beside the others: the source is left as it is, and the
    /// rebuild makes every solid a body.
    Apart,
}

/// A pattern of features: what each feature did to its body - the material it added and the material it took away,
/// found as the difference of the body after it and before it - repeated at every placement on the source body, the
/// first, in place, changing nothing of a source that still holds the feature. The copies of each difference are named
/// as instances of the node, as the copies of a pattern of a body are; each copy is laid in turn as the features would
/// lay it there - for each feature in order, its addition united, then its removal cut.
#[derive(Clone, Debug, PartialEq)]
pub struct FeaturePatternAsk {
    /// The features, each by the bodies before and after it.
    pub features: Vec<FeatureCopy>,
    /// The placements, the identity first, two or more in all.
    pub copies: Vec<Placement>,
}

/// One feature of a pattern of features: the body it read and the body it made, both held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FeatureCopy {
    /// The body before the feature; `None` for a feature that read no body - all it made is an addition.
    pub before: Option<BodyKey>,
    /// The body the feature made.
    pub after: BodyKey,
}

/// What a mirror keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MirrorKeeps {
    /// The image alone.
    Image,
    /// The image united with the body it reflects.
    Both,
}

impl MirrorKeeps {
    /// The names the image takes: those of its source where it replaces it, the second instance's where it stands
    /// beside it, so no face of the image wears the name of the face it reflects.
    #[must_use]
    pub fn image_names(self) -> crate::ImageNames {
        match self {
            MirrorKeeps::Image => crate::ImageNames::Source,
            MirrorKeeps::Both => crate::ImageNames::Instance,
        }
    }
}

/// A mirror of the source body about a plane (a base plane, a datum or a face), of the whole body or of what features
/// did to it.
#[derive(Clone, Debug, PartialEq)]
pub struct MirrorAsk {
    /// The mirror plane.
    pub plane: Plane,
    /// What is reflected.
    pub of: MirrorOf,
    /// The held bodies reflected with the source, set beside it and parted into a body each: the bodies of a part a
    /// mirror of it repeats. Empty for one body.
    pub with: Vec<BodyKey>,
}

/// What a mirror reflects.
#[derive(Clone, Debug, PartialEq)]
pub enum MirrorOf {
    /// The whole body, its image kept alone or with the body.
    Body {
        /// What is kept.
        keeps: MirrorKeeps,
    },
    /// What features did - each change found as a pattern of features finds it - reflected and laid on the source,
    /// which keeps itself.
    Features {
        /// The features, each by the bodies before and after it.
        features: Vec<FeatureCopy>,
    },
}

impl MirrorOf {
    /// The names the image takes: as [`MirrorKeeps::image_names`] says for a body; the second instance's for the
    /// images of features, which stand beside the faces they reflect.
    #[must_use]
    pub fn image_names(&self) -> crate::ImageNames {
        match self {
            MirrorOf::Body { keeps } => keeps.image_names(),
            MirrorOf::Features { .. } => crate::ImageNames::Instance,
        }
    }
}

/// A rigid move of the source body.
#[derive(Clone, Debug, PartialEq)]
pub struct MoveAsk {
    /// The move.
    pub by: Placement,
    /// How the moved body's faces are named.
    pub names: MovedNames,
    /// The held bodies moved with the source, set beside it and parted into a body each: the bodies of a part a clone
    /// of it repeats. Empty for one body.
    pub with: Vec<BodyKey>,
}

/// HOW THE FACES OF A MOVED BODY ARE NAMED: as they were - the body itself moved - or apart from the body it copies,
/// which stands where it was beside it, so a reference to a face of either finds one face.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MovedNames {
    /// As they were.
    Kept,
    /// Apart from the original's.
    Apart,
}

/// A boolean of the source body with a held tool body; a tool of another part met where that part stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BooleanAsk {
    /// The tool.
    pub tool: BodyKey,
    /// How the tool meets the source.
    pub joining: Joining,
    /// Where the tool's body stands in the frame of the source: the identity for a body of the same part, the
    /// placement of another part in it for a tool of that part, whose body stays where its own part has it.
    pub carry: Placement,
}

/// One solid of a body of several, as a body of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TakeSolidAsk {
    /// Which solid.
    pub solid: SolidIndex,
    /// What the pieces of a face in it are named.
    pub pieces: PiecesTaken,
}

/// WHAT THE PIECE OF A FACE IN A SOLID TAKEN IS NAMED.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PiecesTaken {
    /// As it was named in the body it is taken from: the pieces of a cut that went right through a body.
    AsCarried,
    /// After the face it was cut from where no other piece of that face, nor the face itself, is in the solid: a half
    /// of a body split by a plane is a body of its own, and the released program named each half alone, the piece of a
    /// wall in it under the name of the wall.
    Whole,
}

/// A mesh made into a body of its flat faces, sewn: a solid where the mesh closes, a sheet where it does not. The
/// mesh's own triangulation is kept as the display mesh of its planar faces.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshAsk {
    /// The mesh.
    pub mesh: Arc<Mesh>,
}

/// A mesh recognised into a body of exact surfaces (planes, cylinders, cones, spheres, tori, helical and free
/// walls). The recognition asks [`crate::Stop`] at least once per region.
#[derive(Clone, Debug, PartialEq)]
pub struct RecogniseAsk {
    /// The mesh.
    pub mesh: Arc<Mesh>,
    /// The share of the mesh size a corner may lie from its surface; 1.0 is the recogniser's own measure.
    pub tolerance: Relative,
    /// The angle across an edge above which two regions are not one surface.
    pub sharp: Angle,
    /// The distance a corner may lie off its surface at least: what the mesh was made lighter within, zero if it
    /// was not.
    pub within: Length,
}

/// A solid read from an exchange file, landed through the door: cleaned and checked on a copy; when the door refuses
/// the copy, the body lands as it came and the landing says so ([`crate::LandingNote::KeptAsItCame`]). The file is
/// all there is of such a body, so a refusal must not take it away.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportAsk {
    /// The solid as [`crate::KernelSession::read`] gave it.
    pub shape: ShapeBytes,
    /// The factor it is brought in at; 1.0 keeps the file's millimetres. Faces are named by where they lie in the
    /// frame of the file, so a rescale renames nothing.
    pub scale: Relative,
}
