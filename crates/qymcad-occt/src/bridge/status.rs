//! The reading of a status: a [`QymStatus`] the C++ side returned turned into the typed refusal of the port (the
//! table of `docs/FFI.md`, section 5), its facts into the payload, its words into the developer detail a
//! [`Diagnostic`] carries. A code that decodes to nothing, here or in a payload, is [`RefusalReason::KernelFault`]: the
//! C++ side wrote something the contract does not hold.

use qymcad_kernel_port::{
    BlendStage, Diagnostic, EdgeScope, HelixStage, InputBody, NameId, Named, OffsetCause, OpKind, PathFault,
    PieceCount, PushStage, RecogniseStage, RefusalReason, ShellStage, SizeName, SolidIndex,
};
use qymcad_math::{Angle, Length, Volume};

use crate::ffi::{
    QymBlendCame, QymEdgeScope, QymHelixStage, QymInput, QymNamed, QymOffsetCause, QymPathFault, QymPushStage,
    QymReason, QymRecogniseStage, QymShellStage, QymSizeName, QymStatus,
};

/// Why an exchange entry refused, before the format is put to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FileFault {
    /// The bytes are not a file of the format.
    NotReadable,
    /// The file holds no shape.
    NothingInside,
    /// The writer failed.
    WriteFailed,
}

/// What a refusal of the bridge is about: the build of a body, or a file.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Why {
    /// A refusal of the port.
    Kernel(RefusalReason),
    /// A refusal of an exchange entry.
    File(FileFault),
}

/// A refusal of an entry or of the Rust side of the bridge: why, the step it was given at, and the kernel's own words
/// for the diagnostics.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Refused {
    /// Why.
    pub(crate) why: Why,
    /// The step inside the kernel, named after the entry.
    pub(crate) step: &'static str,
    /// What the kernel said; empty for a refusal the Rust side made.
    pub(crate) detail: String,
    /// How far a blend refused came; [`BlendCame::NotBuilt`] for every other refusal.
    pub(crate) came: BlendCame,
}

/// How far a blend refused came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BlendCame {
    /// The kernel did not build it, or the refusal is of no blend.
    NotBuilt,
    /// The kernel built it, and it is not a sound solid: a size a hair smaller builds no other body.
    NotSound,
    /// Nothing was handed to the kernel: a run-out with no end to run out at, or one laying the law of a shorter one.
    Unasked,
}

impl Refused {
    /// A refusal the Rust side makes, with no words of the kernel.
    pub(crate) fn of(reason: RefusalReason, step: &'static str) -> Refused {
        Refused { why: Why::Kernel(reason), step, detail: String::new(), came: BlendCame::NotBuilt }
    }

    /// A fault the Rust side finds in what the C++ side handed back: a null result, a broken view, a code of no
    /// variant.
    pub(crate) fn fault(step: &'static str, detail: &str) -> Refused {
        Refused {
            why: Why::Kernel(RefusalReason::KernelFault),
            step,
            detail: detail.to_owned(),
            came: BlendCame::NotBuilt,
        }
    }

    /// The reason as the port says it: a file fault outside an exchange is a fault of the kernel.
    pub(crate) fn reason(&self) -> RefusalReason {
        match &self.why {
            Why::Kernel(reason) => reason.clone(),
            Why::File(_) => RefusalReason::KernelFault,
        }
    }

    /// The same refusal with another reason, the words kept: a payload the Rust side fills in (the lost names).
    pub(crate) fn with_reason(self, reason: RefusalReason) -> Refused {
        Refused { why: Why::Kernel(reason), ..self }
    }

    /// The developer detail of the refusal for the session's sink.
    pub(crate) fn diagnostic(&self, op: OpKind) -> Diagnostic {
        Diagnostic { op, step: self.step, detail: self.detail.clone() }
    }
}

/// `Ok` for a status of [`QymReason::Ok`]; the refusal it says otherwise.
pub(super) fn check(status: &QymStatus, step: &'static str) -> Result<(), Refused> {
    let detail = String::from_utf8_lossy(status.detail.bytes()).into_owned();
    let why = match status.reason.get() {
        Some(QymReason::Ok) => return Ok(()),
        Some(QymReason::FileNotReadable) => Why::File(FileFault::NotReadable),
        Some(QymReason::FileNothingInside) => Why::File(FileFault::NothingInside),
        Some(QymReason::FileWriteFailed) => Why::File(FileFault::WriteFailed),
        Some(reason) => Why::Kernel(reason_of(status, reason).unwrap_or(RefusalReason::KernelFault)),
        None => {
            let raw = status.reason.raw();
            let detail = format!("{detail} [reason code {raw}]");
            return Err(Refused {
                why: Why::Kernel(RefusalReason::KernelFault),
                step,
                detail,
                came: BlendCame::NotBuilt,
            });
        }
    };
    let came = match (status.reason.get(), status.blend_not_built().came.get()) {
        (Some(QymReason::BlendNotBuilt), Some(QymBlendCame::NotSound)) => BlendCame::NotSound,
        (Some(QymReason::BlendNotBuilt), Some(QymBlendCame::Unasked)) => BlendCame::Unasked,
        (
            Some(_) | None,
            Some(
                QymBlendCame::NotBuilt
                | QymBlendCame::NotSound
                | QymBlendCame::NoStart
                | QymBlendCame::WalkStopped
                | QymBlendCame::Twisted
                | QymBlendCame::Corner
                | QymBlendCame::Unasked
                | QymBlendCame::Crossing
                | QymBlendCame::FaceEaten
                | QymBlendCame::OverCeiling,
            )
            | None,
        ) => BlendCame::NotBuilt,
    };
    Err(Refused { why, step, detail, came })
}

/// Where a rounding the kernel did not build stopped, as the bridge read it from the kernel.
fn stage_of(came: QymBlendCame) -> BlendStage {
    match came {
        QymBlendCame::NotBuilt | QymBlendCame::Unasked => BlendStage::Unsaid,
        QymBlendCame::NotSound => BlendStage::NotSound,
        QymBlendCame::NoStart => BlendStage::NoStart,
        QymBlendCame::WalkStopped => BlendStage::WalkStopped,
        QymBlendCame::Twisted => BlendStage::Twisted,
        QymBlendCame::Corner => BlendStage::Corner,
        QymBlendCame::Crossing => BlendStage::Crossing,
        QymBlendCame::FaceEaten => BlendStage::FaceEaten,
        QymBlendCame::OverCeiling => BlendStage::OverCeiling,
    }
}

/// The port's reason of a code, its payload read from the facts; `None` for a payload code of no variant. The lists
/// of names a payload carries are empty here: the Rust side fills them from `qym_ask_names_held`.
#[expect(clippy::too_many_lines, reason = "one arm per reason of the port: the table of docs/FFI.md, section 5")]
fn reason_of(status: &QymStatus, reason: QymReason) -> Option<RefusalReason> {
    let length = Length::mm;
    Some(match reason {
        QymReason::Ok
        | QymReason::KernelFault
        | QymReason::FileNotReadable
        | QymReason::FileNothingInside
        | QymReason::FileWriteFailed => RefusalReason::KernelFault,
        QymReason::NeedsSourceBody => RefusalReason::NeedsSourceBody,
        QymReason::SourceUnused => RefusalReason::SourceUnused,
        QymReason::BodyNotHeld => RefusalReason::BodyNotHeld { input: input_of(status.body_not_held().input.get()?) },
        QymReason::NeedsSolid => RefusalReason::NeedsSolid,
        QymReason::NotAboveZero => {
            RefusalReason::NotAboveZero { size: size_name_of(status.not_above_zero().size.get()?) }
        }
        QymReason::NothingNamed => RefusalReason::NothingNamed { what: named_of(status.nothing_named().what.get()?) },
        QymReason::EdgesNotFound => {
            RefusalReason::EdgesNotFound { lost: Vec::new(), held: status.edges_not_found().held }
        }
        QymReason::FacesNotFound => {
            RefusalReason::FacesNotFound { lost: Vec::new(), held: status.faces_not_found().held }
        }
        QymReason::PathEdgesLost => RefusalReason::PathEdgesLost { lost: Vec::new() },
        QymReason::PathEdgesApart => RefusalReason::PathEdgesApart,
        QymReason::AllEdgesSmooth => RefusalReason::AllEdgesSmooth,
        QymReason::BodyHasNoEdges => RefusalReason::BodyHasNoEdges,
        QymReason::FilletRadiusTooBig => {
            let facts = status.fillet_radius_too_big();
            RefusalReason::FilletRadiusTooBig {
                radius: length(facts.radius),
                issues: Vec::new(),
                smooth_skipped: facts.smooth_skipped,
            }
        }
        QymReason::FilletEdgesOneByOne => {
            RefusalReason::FilletEdgesOneByOne { radius: length(status.fillet_edges_one_by_one().radius) }
        }
        QymReason::ChamferTooBig => RefusalReason::ChamferTooBig {
            leg: length(status.chamfer_too_big().leg),
            faults: Vec::new(),
            largest: None,
        },
        QymReason::BlendNotBuilt => {
            let facts = status.blend_not_built();
            RefusalReason::BlendNotBuilt {
                scope: scope_of(facts.scope.get()?),
                stage: stage_of(facts.came.get()?),
                faults: Vec::new(),
                builds_at: None,
            }
        }
        QymReason::BlendSeamStuck => RefusalReason::BlendSeamStuck,
        QymReason::BlendPastBody => RefusalReason::BlendPastBody { beyond: length(status.blend_past_body().beyond) },
        QymReason::FilletChordTangent => RefusalReason::ChordFacesTangent,
        QymReason::FilletRadiiAlongOneChain => RefusalReason::FilletRadiiAlongOneChain,
        QymReason::ChamferSizesAlongOneChain => RefusalReason::ChamferSizesAlongOneChain,
        QymReason::ChamferReferenceApart => {
            RefusalReason::ChamferReferenceApart { face: NameId::from_bits(status.chamfer_reference_apart().face.bits) }
        }
        QymReason::ChamferAngleOpen => {
            let facts = status.chamfer_angle_open();
            RefusalReason::ChamferAngleOpen { angle: Angle::radians(facts.angle), most: Angle::radians(facts.most) }
        }
        QymReason::BlendStopAngleVaries => {
            let facts = status.blend_stop_angle_varies();
            RefusalReason::BlendStopAngleVaries { least: Angle::radians(facts.least), most: Angle::radians(facts.most) }
        }
        QymReason::FullRoundNotFound => RefusalReason::FullRoundNotFound,
        QymReason::ToleranceOverCeiling => {
            let facts = status.tolerance_over_ceiling();
            RefusalReason::ToleranceOverCeiling { tolerance: length(facts.tolerance), ceiling: length(facts.ceiling) }
        }
        QymReason::BodyTooLoose => {
            let facts = status.tolerance_over_ceiling();
            RefusalReason::BodyTooLoose { tolerance: length(facts.tolerance), ceiling: length(facts.ceiling) }
        }
        QymReason::BlendVolumeWrong => {
            let facts = status.blend_volume_wrong();
            RefusalReason::BlendVolumeWrong { before: Volume::mm3(facts.before), after: Volume::mm3(facts.after) }
        }
        QymReason::ShellThicknessOverRound => {
            let facts = status.shell_thickness_over_round();
            RefusalReason::ShellThicknessOverRound { thickness: length(facts.thickness), round: length(facts.round) }
        }
        QymReason::ShellOfMultiShellBody => {
            RefusalReason::ShellOfMultiShellBody { shells: status.shell_of_multi_shell_body().shells }
        }
        QymReason::ShellNotBuilt => {
            let facts = status.shell_not_built();
            RefusalReason::ShellNotBuilt {
                stage: shell_stage_of(facts.stage.get()?),
                cause: facts.cause.get().map_or(OffsetCause::Unsaid, offset_cause_of),
            }
        }
        QymReason::ThickenNotBuilt => RefusalReason::ThickenNotBuilt,
        QymReason::PlateNotJoined => RefusalReason::PlateNotJoined,
        QymReason::DraftFailed => RefusalReason::DraftFailed { angle: Angle::radians(status.draft_failed().angle) },
        QymReason::DraftFaceCannotTilt => {
            RefusalReason::DraftFaceCannotTilt { angle: Angle::radians(status.draft_face_cannot_tilt().angle) }
        }
        QymReason::PushCurvedFace => RefusalReason::PushCurvedFace,
        QymReason::PushNotBuilt => {
            RefusalReason::PushNotBuilt { stage: push_stage_of(status.push_not_built().stage.get()?) }
        }
        QymReason::RemoveFacesNotClosed => RefusalReason::RemoveFacesNotClosed,
        QymReason::RemovedNoFace => RefusalReason::RemovedNoFace,
        QymReason::PlaneCrossesNoFace => RefusalReason::PlaneCrossesNoFace,
        QymReason::SplitPieceCount => {
            let facts = status.split_piece_count();
            RefusalReason::SplitPieceCount { asked: PieceCount::of(facts.asked), got: PieceCount::of(facts.got) }
        }
        QymReason::SolidMissing => {
            let facts = status.solid_missing();
            RefusalReason::SolidMissing {
                solid: SolidIndex { index: facts.solid },
                solids: PieceCount::of(facts.solids),
            }
        }
        QymReason::TrimDividesNothing => RefusalReason::TrimDividesNothing,
        QymReason::TrimKeepsNothing => RefusalReason::TrimKeepsNothing,
        QymReason::MirrorOfHollowBody => RefusalReason::MirrorOfHollowBody,
        QymReason::OffsetPastRadius => {
            RefusalReason::OffsetPastRadius { radius: length(status.offset_past_radius().radius) }
        }
        QymReason::SurfaceDoesNotClose => {
            RefusalReason::SurfaceDoesNotClose { free: status.surface_does_not_close().free }
        }
        QymReason::StitchNothingJoined => RefusalReason::StitchNothingJoined,
        QymReason::PatchBoundaryOpen => {
            let facts = status.patch_boundary_open();
            RefusalReason::PatchBoundaryOpen { found: facts.found, asked: facts.asked }
        }
        QymReason::PatchNotBuilt => RefusalReason::PatchNotBuilt,
        QymReason::HelixProfilePastAxis => RefusalReason::HelixProfilePastAxis,
        QymReason::HelixTooShort => RefusalReason::HelixTooShort,
        QymReason::HelixNotBuilt => {
            RefusalReason::HelixNotBuilt { stage: helix_stage_of(status.helix_not_built().stage.get()?) }
        }
        QymReason::TooManyStarts => {
            let facts = status.too_many_starts();
            RefusalReason::TooManyStarts { starts: facts.starts, limit: facts.limit }
        }
        QymReason::RecessNotWider => {
            let facts = status.recess_not_wider();
            RefusalReason::RecessNotWider { recess: length(facts.recess), hole: length(facts.hole) }
        }
        QymReason::TorusThroughItself => RefusalReason::TorusThroughItself,
        QymReason::NoProfile => RefusalReason::NoProfile,
        QymReason::ProfileNotClosed => RefusalReason::ProfileNotClosed,
        QymReason::WireVersion => RefusalReason::WireVersion { got: status.wire_version().got },
        QymReason::ProfileCrossesAxis => RefusalReason::ProfileCrossesAxis,
        QymReason::AxisAcrossProfilePlane => RefusalReason::AxisAcrossProfilePlane,
        QymReason::LoftNeedsTwoSections => {
            RefusalReason::LoftNeedsTwoSections { given: status.loft_needs_two_sections().given }
        }
        QymReason::SectionNotClosed => {
            let facts = status.section_not_closed();
            RefusalReason::SectionNotClosed { section: facts.section, of: facts.of }
        }
        QymReason::LoftNotBuilt => RefusalReason::LoftNotBuilt,
        QymReason::LoftHolesUnmatched => RefusalReason::LoftHolesUnmatched,
        QymReason::PathBroken => RefusalReason::PathBroken { fault: path_fault_of(status.path_broken().fault.get()?) },
        QymReason::SweepNotBuilt => RefusalReason::SweepNotBuilt,
        QymReason::SweepProfileLost => RefusalReason::SweepProfileLost,
        QymReason::FaceNotAhead => RefusalReason::FaceNotAhead,
        QymReason::NothingRemoved => {
            let facts = status.nothing_removed();
            RefusalReason::NothingRemoved { before: Volume::mm3(facts.before), after: Volume::mm3(facts.after) }
        }
        QymReason::NothingAdded => {
            let facts = status.nothing_added();
            RefusalReason::NothingAdded { before: Volume::mm3(facts.before), after: Volume::mm3(facts.after) }
        }
        QymReason::NothingInCommon => RefusalReason::NothingInCommon,
        QymReason::EmptyResult => RefusalReason::EmptyResult,
        QymReason::BrokenSolid => RefusalReason::BrokenSolid,
        QymReason::MeshNotSewn => RefusalReason::MeshNotSewn,
        QymReason::MeshNotRecognised => {
            RefusalReason::MeshNotRecognised { stage: recognise_stage_of(status.mesh_not_recognised().stage.get()?) }
        }
        QymReason::ShapeBytesUnreadable => RefusalReason::ShapeBytesUnreadable,
        QymReason::NotTessellated => RefusalReason::NotTessellated,
        QymReason::Stopped => RefusalReason::Stopped,
        QymReason::HoleWiderThanFace => {
            let facts = status.hole_wider_than_face();
            RefusalReason::HoleWiderThanFace { diameter: length(facts.asked), face: length(facts.against) }
        }
        QymReason::AugerOuterNotAboveShaft => {
            let facts = status.auger_outer_not_above_shaft();
            RefusalReason::AugerOuterNotAboveShaft { outer: length(facts.asked), shaft: length(facts.against) }
        }
        QymReason::ThreadNotOfFace => {
            let facts = status.thread_not_of_face();
            RefusalReason::ThreadNotOfFace { nominal: length(facts.asked), face: length(facts.against) }
        }
    })
}

/// [`InputBody`] of its code.
fn input_of(code: QymInput) -> InputBody {
    match code {
        QymInput::Source => InputBody::Source,
        QymInput::Tool => InputBody::Tool,
        QymInput::Surface => InputBody::Surface,
        QymInput::Sheet => InputBody::Sheet,
        QymInput::Join => InputBody::Join,
        QymInput::PathBody => InputBody::PathBody,
        QymInput::Asked => InputBody::Asked,
    }
}

/// [`SizeName`] of its code.
fn size_name_of(code: QymSizeName) -> SizeName {
    match code {
        QymSizeName::Radius => SizeName::Radius,
        QymSizeName::Leg => SizeName::Leg,
        QymSizeName::Distance => SizeName::Distance,
        QymSizeName::Thickness => SizeName::Thickness,
        QymSizeName::Lead => SizeName::Lead,
        QymSizeName::Length => SizeName::Length,
        QymSizeName::SurfaceRadius => SizeName::SurfaceRadius,
        QymSizeName::Depth => SizeName::Depth,
        QymSizeName::Diameter => SizeName::Diameter,
        QymSizeName::Height => SizeName::Height,
        QymSizeName::Angle => SizeName::Angle,
        QymSizeName::Starts => SizeName::Starts,
        QymSizeName::Chord => SizeName::Chord,
    }
}

/// [`Named`] of its code.
fn named_of(code: QymNamed) -> Named {
    match code {
        QymNamed::Edges => Named::Edges,
        QymNamed::Faces => Named::Faces,
        QymNamed::PathEdges => Named::PathEdges,
        QymNamed::BoundaryEdges => Named::BoundaryEdges,
        QymNamed::Sites => Named::Sites,
        QymNamed::Sheets => Named::Sheets,
        QymNamed::Copies => Named::Copies,
    }
}

/// [`EdgeScope`] of its code.
fn scope_of(code: QymEdgeScope) -> EdgeScope {
    match code {
        QymEdgeScope::EveryEdge => EdgeScope::EveryEdge,
        QymEdgeScope::TheseEdges => EdgeScope::TheseEdges,
    }
}

/// [`OffsetCause`] of its code.
fn offset_cause_of(code: QymOffsetCause) -> OffsetCause {
    match code {
        QymOffsetCause::Unsaid => OffsetCause::Unsaid,
        QymOffsetCause::BadNormals => OffsetCause::BadNormals,
        QymOffsetCause::C0Geometry => OffsetCause::C0Geometry,
        QymOffsetCause::NotConnected => OffsetCause::NotConnected,
        QymOffsetCause::CannotTrimEdges => OffsetCause::CannotTrimEdges,
        QymOffsetCause::CannotFuseVertices => OffsetCause::CannotFuseVertices,
        QymOffsetCause::CannotExtendEdge => OffsetCause::CannotExtendEdge,
        QymOffsetCause::MixedConnectivity => OffsetCause::MixedConnectivity,
        QymOffsetCause::DegeneratedFace => OffsetCause::DegeneratedFace,
        QymOffsetCause::NoOffsetFaces => OffsetCause::NoOffsetFaces,
    }
}

/// [`ShellStage`] of its code.
fn shell_stage_of(code: QymShellStage) -> ShellStage {
    match code {
        QymShellStage::Offset => ShellStage::Offset,
        QymShellStage::Opening => ShellStage::Opening,
        QymShellStage::Wall => ShellStage::Wall,
        QymShellStage::Halves => ShellStage::Halves,
    }
}

/// [`PushStage`] of its code.
fn push_stage_of(code: QymPushStage) -> PushStage {
    match code {
        QymPushStage::Tool => PushStage::Tool,
        QymPushStage::Offset => PushStage::Offset,
        QymPushStage::Result => PushStage::Result,
    }
}

/// [`HelixStage`] of its code.
fn helix_stage_of(code: QymHelixStage) -> HelixStage {
    match code {
        QymHelixStage::Profile => HelixStage::Profile,
        QymHelixStage::Rail => HelixStage::Rail,
        QymHelixStage::Face => HelixStage::Face,
        QymHelixStage::Cap => HelixStage::Cap,
        QymHelixStage::Sew => HelixStage::Sew,
        QymHelixStage::Pipe => HelixStage::Pipe,
    }
}

/// [`PathFault`] of its code.
fn path_fault_of(code: QymPathFault) -> PathFault {
    match code {
        QymPathFault::NotJoined => PathFault::NotJoined,
        QymPathFault::NoStartDirection => PathFault::NoStartDirection,
        QymPathFault::TooShort => PathFault::TooShort,
    }
}

/// [`RecogniseStage`] of its code.
fn recognise_stage_of(code: QymRecogniseStage) -> RecogniseStage {
    match code {
        QymRecogniseStage::Regions => RecogniseStage::Regions,
        QymRecogniseStage::Faces => RecogniseStage::Faces,
        QymRecogniseStage::Sew => RecogniseStage::Sew,
    }
}
