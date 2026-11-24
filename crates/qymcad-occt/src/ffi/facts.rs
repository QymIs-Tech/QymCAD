//! The facts a status carries: one record per [`super::QymReason`] that carries a payload, and the union of them a
//! status holds. Mirrored field for field by `cpp/ffi_records.hpp`; every record carries its size, alignment and
//! offsets as compile-time checks on both sides.

use super::{
    Code, QymBlendCame, QymEdgeScope, QymHelixStage, QymInput, QymName, QymNamed, QymOffsetCause, QymPathFault,
    QymPushStage, QymRecogniseStage, QymShellStage, QymSizeName,
};

/// The payload of a [`QymReason`] that names its target.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymInputFacts {
    /// Which input.
    pub(crate) input: Code<QymInput>,
}
layout!(QymInputFacts, size 4, align 4, input @ 0);

/// The payload of `NotAboveZero`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymSizeFacts {
    /// Which size.
    pub(crate) size: Code<QymSizeName>,
}
layout!(QymSizeFacts, size 4, align 4, size @ 0);

/// The payload of `NothingNamed`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymNamedFacts {
    /// What was named none of.
    pub(crate) what: Code<QymNamed>,
}
layout!(QymNamedFacts, size 4, align 4, what @ 0);

/// The payload of `EdgesNotFound` and `FacesNotFound`. The lost names themselves are asked of `qym_ask_names_held`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymLostFacts {
    /// How many names asked are not on the body.
    pub(crate) missing: u32,
    /// How many elements of that kind the body holds under a name of the document.
    pub(crate) held: u32,
}
layout!(QymLostFacts, size 8, align 4, missing @ 0, held @ 4);

/// The payload of `PathEdgesLost`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymPathLostFacts {
    /// How many path edges are not on the body.
    pub(crate) missing: u32,
}
layout!(QymPathLostFacts, size 4, align 4, missing @ 0);

/// The scalar payload of `FilletRadiusTooBig` (set by the Rust door only; the issues are its own).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymFilletTooBigFacts {
    /// The radius asked.
    pub(crate) radius: f64,
    /// How many smooth junctions were passed over.
    pub(crate) smooth_skipped: u32,
}
layout!(QymFilletTooBigFacts, size 16, align 8, radius @ 0, smooth_skipped @ 8);

/// A radius: `FilletEdgesOneByOne`, `OffsetPastRadius`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymRadiusFacts {
    /// The radius.
    pub(crate) radius: f64,
}
layout!(QymRadiusFacts, size 8, align 8, radius @ 0);

/// The payload of `ChamferTooBig`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymLegFacts {
    /// The leg asked.
    pub(crate) leg: f64,
}
layout!(QymLegFacts, size 8, align 8, leg @ 0);

/// The payload of `BlendNotBuilt`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymScopeFacts {
    /// How much of the blend.
    pub(crate) scope: Code<QymEdgeScope>,
    /// How far it came.
    pub(crate) came: Code<QymBlendCame>,
}
layout!(QymScopeFacts, size 8, align 4, scope @ 0, came @ 4);

/// The payload of `ToleranceOverCeiling`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymCeilingFacts {
    /// The largest tolerance the repair left, mm.
    pub(crate) tolerance: f64,
    /// The ceiling, mm.
    pub(crate) ceiling: f64,
}
layout!(QymCeilingFacts, size 16, align 8, tolerance @ 0, ceiling @ 8);

/// The payload of `ChamferReferenceApart`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymFaceFacts {
    /// The face named as the reference.
    pub(crate) face: QymName,
}
layout!(QymFaceFacts, size 8, align 8, face @ 0);

/// The payload of `BlendStopAngleVaries`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymAngleSpreadFacts {
    /// The least angle between the faces along the chain, radians.
    pub(crate) least: f64,
    /// The most, radians.
    pub(crate) most: f64,
}
layout!(QymAngleSpreadFacts, size 16, align 8, least @ 0, most @ 8);

/// The payload of `ChamferAngleOpen`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymAngleOpenFacts {
    /// The angle asked, radians.
    pub(crate) angle: f64,
    /// The angle between the faces of the edge, radians: the angle must stay under it.
    pub(crate) most: f64,
}
layout!(QymAngleOpenFacts, size 16, align 8, angle @ 0, most @ 8);

/// The payload of `BlendPastBody`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymBeyondFacts {
    /// How far past the body.
    pub(crate) beyond: f64,
}
layout!(QymBeyondFacts, size 8, align 8, beyond @ 0);

/// A volume before and after: `BlendVolumeWrong`, `NothingRemoved`, `NothingAdded`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymVolumeFacts {
    /// The volume before.
    pub(crate) before: f64,
    /// The volume after.
    pub(crate) after: f64,
}
layout!(QymVolumeFacts, size 16, align 8, before @ 0, after @ 8);

/// The payload of `ShellThicknessOverRound`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymOverRoundFacts {
    /// The thickness asked.
    pub(crate) thickness: f64,
    /// The smallest rounding radius of the body.
    pub(crate) round: f64,
}
layout!(QymOverRoundFacts, size 16, align 8, thickness @ 0, round @ 8);

/// The payload of `ShellOfMultiShellBody`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymShellsFacts {
    /// How many shells.
    pub(crate) shells: u32,
}
layout!(QymShellsFacts, size 4, align 4, shells @ 0);

/// The payload of `ShellNotBuilt`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymShellStageFacts {
    /// The step.
    pub(crate) stage: Code<QymShellStage>,
    /// Why the kernel could not offset the faces.
    pub(crate) cause: Code<QymOffsetCause>,
}
layout!(QymShellStageFacts, size 8, align 4, stage @ 0, cause @ 4);

/// The payload of `PushNotBuilt`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymPushStageFacts {
    /// The step.
    pub(crate) stage: Code<QymPushStage>,
}
layout!(QymPushStageFacts, size 4, align 4, stage @ 0);

/// The payload of `HelixNotBuilt`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymHelixStageFacts {
    /// The step.
    pub(crate) stage: Code<QymHelixStage>,
}
layout!(QymHelixStageFacts, size 4, align 4, stage @ 0);

/// The payload of `MeshNotRecognised`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymRecogniseStageFacts {
    /// The step.
    pub(crate) stage: Code<QymRecogniseStage>,
}
layout!(QymRecogniseStageFacts, size 4, align 4, stage @ 0);

/// An angle: `DraftFailed`, `DraftFaceCannotTilt`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymAngleFacts {
    /// The angle asked.
    pub(crate) angle: f64,
}
layout!(QymAngleFacts, size 8, align 8, angle @ 0);

/// The payload of `SplitPieceCount` (set by the Rust door only).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymPieceCountFacts {
    /// The pieces asked.
    pub(crate) asked: u32,
    /// The pieces it fell into.
    pub(crate) got: u32,
}
layout!(QymPieceCountFacts, size 8, align 4, asked @ 0, got @ 4);

/// The payload of `SolidMissing`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymSolidMissingFacts {
    /// The place asked.
    pub(crate) solid: u32,
    /// How many solids the body has.
    pub(crate) solids: u32,
}
layout!(QymSolidMissingFacts, size 8, align 4, solid @ 0, solids @ 4);

/// The payload of `SurfaceDoesNotClose`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymFreeFacts {
    /// The edges left free.
    pub(crate) free: u32,
}
layout!(QymFreeFacts, size 4, align 4, free @ 0);

/// The payload of `PatchBoundaryOpen`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymBoundaryFacts {
    /// The edges found on the body.
    pub(crate) found: u32,
    /// The edges named.
    pub(crate) asked: u32,
}
layout!(QymBoundaryFacts, size 8, align 4, found @ 0, asked @ 4);

/// The payload of `TooManyStarts`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymStartsFacts {
    /// The starts asked.
    pub(crate) starts: u32,
    /// The most the builder takes.
    pub(crate) limit: u32,
}
layout!(QymStartsFacts, size 8, align 4, starts @ 0, limit @ 4);

/// The payload of `RecessNotWider`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymRecessFacts {
    /// The recess diameter.
    pub(crate) recess: f64,
    /// The hole diameter.
    pub(crate) hole: f64,
}
layout!(QymRecessFacts, size 16, align 8, recess @ 0, hole @ 8);

/// The payload of a size told against the size of what it is asked of: `HoleWiderThanFace` (the hole's diameter
/// against the width of its face), `AugerOuterNotAboveShaft` (the outer diameter against the shaft's),
/// `ThreadNotOfFace` (the nominal diameter against the face's).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymSizeAgainstFacts {
    /// The size asked.
    pub(crate) asked: f64,
    /// The size it is told against.
    pub(crate) against: f64,
}
layout!(QymSizeAgainstFacts, size 16, align 8, asked @ 0, against @ 8);

/// The payload of `WireVersion`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymWireVersionFacts {
    /// The version received.
    pub(crate) got: u32,
}
layout!(QymWireVersionFacts, size 4, align 4, got @ 0);

/// The payload of `LoftNeedsTwoSections`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymSectionsFacts {
    /// The sections given.
    pub(crate) given: u32,
}
layout!(QymSectionsFacts, size 4, align 4, given @ 0);

/// The payload of `SectionNotClosed`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymSectionFacts {
    /// Which section, from 1.
    pub(crate) section: u32,
    /// Of how many.
    pub(crate) of: u32,
}
layout!(QymSectionFacts, size 8, align 4, section @ 0, of @ 4);

/// The payload of `PathBroken`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymPathFaultFacts {
    /// What is wrong.
    pub(crate) fault: Code<QymPathFault>,
}
layout!(QymPathFaultFacts, size 4, align 4, fault @ 0);

/// The facts of a status: one member per [`QymReason`] that carries a payload, named after it in snake case. The C++
/// side value-initialises the whole status (`QymStatus s{}`, every byte zero) and then assigns the fields of the one
/// member of its reason one by one, so every byte of the union is initialised whichever member is read.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) union QymReasonFacts {
    /// `BodyNotHeld`.
    pub(crate) body_not_held: QymInputFacts,
    /// `NotAboveZero`.
    pub(crate) not_above_zero: QymSizeFacts,
    /// `NothingNamed`.
    pub(crate) nothing_named: QymNamedFacts,
    /// `EdgesNotFound`.
    pub(crate) edges_not_found: QymLostFacts,
    /// `FacesNotFound`.
    pub(crate) faces_not_found: QymLostFacts,
    /// `PathEdgesLost`.
    pub(crate) path_edges_lost: QymPathLostFacts,
    /// `FilletRadiusTooBig`.
    pub(crate) fillet_radius_too_big: QymFilletTooBigFacts,
    /// `FilletEdgesOneByOne`.
    pub(crate) fillet_edges_one_by_one: QymRadiusFacts,
    /// `ChamferTooBig`.
    pub(crate) chamfer_too_big: QymLegFacts,
    /// `BlendNotBuilt`.
    pub(crate) blend_not_built: QymScopeFacts,
    /// `BlendPastBody`.
    pub(crate) blend_past_body: QymBeyondFacts,
    /// `ToleranceOverCeiling`.
    pub(crate) tolerance_over_ceiling: QymCeilingFacts,
    /// `ChamferReferenceApart`.
    pub(crate) chamfer_reference_apart: QymFaceFacts,
    /// `ChamferAngleOpen`.
    pub(crate) chamfer_angle_open: QymAngleOpenFacts,
    /// `BlendStopAngleVaries`.
    pub(crate) blend_stop_angle_varies: QymAngleSpreadFacts,
    /// `BlendVolumeWrong`.
    pub(crate) blend_volume_wrong: QymVolumeFacts,
    /// `ShellThicknessOverRound`.
    pub(crate) shell_thickness_over_round: QymOverRoundFacts,
    /// `ShellOfMultiShellBody`.
    pub(crate) shell_of_multi_shell_body: QymShellsFacts,
    /// `ShellNotBuilt`.
    pub(crate) shell_not_built: QymShellStageFacts,
    /// `DraftFailed`.
    pub(crate) draft_failed: QymAngleFacts,
    /// `DraftFaceCannotTilt`.
    pub(crate) draft_face_cannot_tilt: QymAngleFacts,
    /// `PushNotBuilt`.
    pub(crate) push_not_built: QymPushStageFacts,
    /// `SplitPieceCount`.
    pub(crate) split_piece_count: QymPieceCountFacts,
    /// `SolidMissing`.
    pub(crate) solid_missing: QymSolidMissingFacts,
    /// `OffsetPastRadius`.
    pub(crate) offset_past_radius: QymRadiusFacts,
    /// `SurfaceDoesNotClose`.
    pub(crate) surface_does_not_close: QymFreeFacts,
    /// `PatchBoundaryOpen`.
    pub(crate) patch_boundary_open: QymBoundaryFacts,
    /// `HelixNotBuilt`.
    pub(crate) helix_not_built: QymHelixStageFacts,
    /// `TooManyStarts`.
    pub(crate) too_many_starts: QymStartsFacts,
    /// `RecessNotWider`.
    pub(crate) recess_not_wider: QymRecessFacts,
    /// `WireVersion`.
    pub(crate) wire_version: QymWireVersionFacts,
    /// `LoftNeedsTwoSections`.
    pub(crate) loft_needs_two_sections: QymSectionsFacts,
    /// `SectionNotClosed`.
    pub(crate) section_not_closed: QymSectionFacts,
    /// `PathBroken`.
    pub(crate) path_broken: QymPathFaultFacts,
    /// `NothingRemoved`.
    pub(crate) nothing_removed: QymVolumeFacts,
    /// `NothingAdded`.
    pub(crate) nothing_added: QymVolumeFacts,
    /// `MeshNotRecognised`.
    pub(crate) mesh_not_recognised: QymRecogniseStageFacts,
    /// `HoleWiderThanFace`.
    pub(crate) hole_wider_than_face: QymSizeAgainstFacts,
    /// `AugerOuterNotAboveShaft`.
    pub(crate) auger_outer_not_above_shaft: QymSizeAgainstFacts,
    /// `ThreadNotOfFace`.
    pub(crate) thread_not_of_face: QymSizeAgainstFacts,
}
layout!(QymReasonFacts, size 16, align 8);
