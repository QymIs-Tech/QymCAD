//! The name of the undo step a new node takes: the name the released Part gave the step of each tool
//! (`feat_cmd_name`) - the kind's own short name for the kinds it named ("Extrusion", "Cut", "Intersection",
//! "Fillet", ...), "Operation" for every other (a primitive, a datum, a hole, a boolean, an array, a split, a stitch,
//! a trim, a thickening, a move). The one job owned here: that table.

use qymcad_doc::{Combine, FeatureKind};
use qymcad_phrase::{Key, key};

/// The catalogue key of the step that makes a node of `kind`.
pub(super) fn created(kind: &FeatureKind) -> Key {
    match kind {
        FeatureKind::Prism(prism) => match prism.combine {
            Combine::Cut(_) => key!("f-cut"),
            Combine::Intersect(_) => key!("f-intersection"),
            Combine::NewBody | Combine::Add(_) => key!("f-extrusion"),
        },
        FeatureKind::Revolve(_) => key!("f-revolution"),
        FeatureKind::Sweep(_) => key!("f-sweep"),
        FeatureKind::Loft(_) => key!("f-loft"),
        FeatureKind::Fillet(_) => key!("f-fillet"),
        FeatureKind::Chamfer(_) => key!("f-chamfer"),
        FeatureKind::Shell(_) => key!("f-shell"),
        FeatureKind::Draft(_) => key!("f-draft"),
        FeatureKind::Thread(_) | FeatureKind::Auger(_) => key!("f-thread"),
        FeatureKind::PushFace(_) => key!("f-push-face"),
        FeatureKind::RemoveFace(_) => key!("f-remove-face"),
        FeatureKind::FaceCopy(_) => key!("f-face-copy"),
        FeatureKind::OffsetSurface(_) => key!("feat-name-offset-surface"),
        FeatureKind::SurfaceReplace(_) => key!("f-surface-replace"),
        FeatureKind::Patch(_) => key!("f-patch"),
        FeatureKind::Mirror(_) => key!("f-mirror"),
        FeatureKind::MirrorPart(_) => key!("mp-title"),
        FeatureKind::CompPattern(_) => key!("f-comp-array"),
        FeatureKind::MeshRecognised(_) => key!("f-recognise"),
        FeatureKind::Sketch(_) => key!("status-new-sketch"),
        FeatureKind::Plane(_)
        | FeatureKind::Point(_)
        | FeatureKind::Axis(_)
        | FeatureKind::Primitive(_)
        | FeatureKind::Hole(_)
        | FeatureKind::Thicken(_)
        | FeatureKind::Stitch(_)
        | FeatureKind::Trim(_)
        | FeatureKind::SplitFace(_)
        | FeatureKind::SplitBody(_)
        | FeatureKind::LinearArray(_)
        | FeatureKind::CircularArray(_)
        | FeatureKind::BodyBoolean(_)
        | FeatureKind::Move(_)
        | FeatureKind::Piece(_)
        | FeatureKind::Instance(_)
        | FeatureKind::Import(_)
        | FeatureKind::MeshPiece(_)
        | FeatureKind::MeshSolid(_) => key!("f-operation"),
    }
}
