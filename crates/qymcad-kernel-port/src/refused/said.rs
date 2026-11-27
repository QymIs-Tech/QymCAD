//! How every refusal of the kernel is said: a catalogue key per reason, its numbers as typed arguments, and its tone.
//! Every match is exhaustive, so a new reason without words does not compile.

use qymcad_math::{Angle, Length};
use qymcad_phrase::{Arg, Key, Measure, Phrase, Precision, Said, Tone, key};

use super::{
    BlendStage, EdgeScope, EdgeTakes, HelixStage, InputBody, KernelRefusal, Named, OffsetCause, PathFault, PushStage,
    RecogniseStage, RefusalReason, ShellStage, SizeName, TakesNothing,
};
use crate::{NameId, PieceCount, Volume};

impl RefusalReason {
    /// The catalogue key of the reason; every reason has its own.
    #[must_use]
    pub fn key(&self) -> Key {
        match self {
            RefusalReason::NeedsSourceBody => key!("kernel-needs-source-body"),
            RefusalReason::SourceUnused => key!("kernel-source-unused"),
            RefusalReason::BodyNotHeld { .. } => key!("kernel-body-not-held"),
            RefusalReason::NeedsSolid => key!("kernel-needs-solid"),
            RefusalReason::NotAboveZero { .. } => key!("kernel-not-above-zero"),
            RefusalReason::NothingNamed { .. } => key!("kernel-nothing-named"),
            RefusalReason::EdgesNotFound { .. } => key!("kernel-edges-not-found"),
            RefusalReason::FacesNotFound { .. } => key!("kernel-faces-not-found"),
            RefusalReason::PathEdgesLost { .. } => key!("kernel-path-edges-lost"),
            RefusalReason::PathEdgesApart => key!("kernel-path-edges-apart"),
            RefusalReason::AllEdgesSmooth => key!("kernel-all-edges-smooth"),
            RefusalReason::BodyHasNoEdges => key!("kernel-body-has-no-edges"),
            RefusalReason::FilletRadiusTooBig { .. } => key!("kernel-fillet-radius-too-big"),
            RefusalReason::FilletEdgesOneByOne { .. } => key!("kernel-fillet-edges-one-by-one"),
            RefusalReason::ChamferTooBig { .. } => key!("kernel-chamfer-too-big"),
            RefusalReason::BlendNotBuilt { .. } => key!("kernel-blend-not-built"),
            RefusalReason::BlendSeamStuck => key!("kernel-blend-seam-stuck"),
            RefusalReason::BlendPastBody { .. } => key!("kernel-blend-past-body"),
            RefusalReason::BlendVolumeWrong { .. } => key!("kernel-blend-volume-wrong"),
            RefusalReason::ShellThicknessOverRound { .. } => key!("kernel-shell-thickness-over-round"),
            RefusalReason::ShellOfMultiShellBody { .. } => key!("kernel-shell-of-multi-shell-body"),
            RefusalReason::ShellNotBuilt { .. } => key!("kernel-shell-not-built"),
            RefusalReason::ThickenNotBuilt => key!("kernel-thicken-not-built"),
            RefusalReason::PlateNotJoined => key!("kernel-plate-not-joined"),
            RefusalReason::DraftFailed { .. } => key!("kernel-draft-failed"),
            RefusalReason::DraftFaceCannotTilt { .. } => key!("kernel-draft-face-cannot-tilt"),
            RefusalReason::PushCurvedFace => key!("kernel-push-curved-face"),
            RefusalReason::PushNotBuilt { .. } => key!("kernel-push-not-built"),
            RefusalReason::RemoveFacesNotClosed => key!("kernel-remove-faces-not-closed"),
            RefusalReason::RemovedNoFace => key!("kernel-removed-no-face"),
            RefusalReason::PlaneCrossesNoFace => key!("kernel-plane-crosses-no-face"),
            RefusalReason::SplitPieceCount { .. } => key!("kernel-split-piece-count"),
            RefusalReason::SolidMissing { .. } => key!("kernel-solid-missing"),
            RefusalReason::TrimDividesNothing => key!("kernel-trim-divides-nothing"),
            RefusalReason::TrimKeepsNothing => key!("kernel-trim-keeps-nothing"),
            RefusalReason::MirrorOfHollowBody => key!("kernel-mirror-of-hollow-body"),
            RefusalReason::OffsetPastRadius { .. } => key!("kernel-offset-past-radius"),
            RefusalReason::SurfaceDoesNotClose { .. } => key!("kernel-surface-does-not-close"),
            RefusalReason::StitchNothingJoined => key!("kernel-stitch-nothing-joined"),
            RefusalReason::PatchBoundaryOpen { .. } => key!("kernel-patch-boundary-open"),
            RefusalReason::PatchNotBuilt => key!("kernel-patch-not-built"),
            RefusalReason::HelixProfilePastAxis => key!("kernel-helix-profile-past-axis"),
            RefusalReason::HelixTooShort => key!("kernel-helix-too-short"),
            RefusalReason::HelixNotBuilt { .. } => key!("kernel-helix-not-built"),
            RefusalReason::TooManyStarts { .. } => key!("kernel-too-many-starts"),
            RefusalReason::RecessNotWider { .. } => key!("kernel-recess-not-wider"),
            RefusalReason::TorusThroughItself => key!("kernel-torus-through-itself"),
            RefusalReason::NoProfile => key!("kernel-no-profile"),
            RefusalReason::ProfileNotClosed => key!("kernel-profile-not-closed"),
            RefusalReason::WireVersion { .. } => key!("kernel-wire-version"),
            RefusalReason::ProfileCrossesAxis => key!("kernel-profile-crosses-axis"),
            RefusalReason::AxisAcrossProfilePlane => key!("kernel-axis-across-profile-plane"),
            RefusalReason::LoftNeedsTwoSections { .. } => key!("kernel-loft-needs-two-sections"),
            RefusalReason::SectionNotClosed { .. } => key!("kernel-section-not-closed"),
            RefusalReason::LoftNotBuilt => key!("kernel-loft-not-built"),
            RefusalReason::LoftHolesUnmatched => key!("kernel-loft-holes-unmatched"),
            RefusalReason::PathBroken { .. } => key!("kernel-path-broken"),
            RefusalReason::SweepNotBuilt => key!("kernel-sweep-not-built"),
            RefusalReason::SweepProfileLost => key!("kernel-sweep-profile-lost"),
            RefusalReason::FaceNotAhead => key!("kernel-face-not-ahead"),
            RefusalReason::NothingRemoved { .. } => key!("kernel-nothing-removed"),
            RefusalReason::NothingAdded { .. } => key!("kernel-nothing-added"),
            RefusalReason::NothingInCommon => key!("kernel-nothing-in-common"),
            RefusalReason::EmptyResult => key!("kernel-empty-result"),
            RefusalReason::CornerSetbackNotBuilt { .. } => key!("kernel-corner-setback-not-built"),
            RefusalReason::ToleranceOverCeiling { .. } => key!("kernel-tolerance-over-ceiling"),
            RefusalReason::BodyTooLoose { .. } => key!("kernel-body-too-loose"),
            RefusalReason::ChamferReferenceApart { .. } => key!("kernel-chamfer-reference-apart"),
            RefusalReason::ChordFacesTangent => key!("kernel-chord-faces-tangent"),
            RefusalReason::FilletRadiiAlongOneChain => key!("kernel-fillet-radii-along-one-chain"),
            RefusalReason::ChamferSizesAlongOneChain => key!("kernel-chamfer-sizes-along-one-chain"),
            RefusalReason::ChamferMitreNotBuilt => key!("kernel-chamfer-mitre-not-built"),
            RefusalReason::ChamferAngleOpen { .. } => key!("kernel-chamfer-angle-open"),
            RefusalReason::BlendStopAngleVaries { .. } => key!("kernel-blend-stop-angle-varies"),
            RefusalReason::FullRoundNotFound => key!("kernel-full-round-not-found"),
            RefusalReason::BrokenSolid => key!("kernel-broken-solid"),
            RefusalReason::MeshNotSewn => key!("kernel-mesh-not-sewn"),
            RefusalReason::MeshNotRecognised { .. } => key!("kernel-mesh-not-recognised"),
            RefusalReason::ShapeBytesUnreadable => key!("kernel-shape-bytes-unreadable"),
            RefusalReason::NotTessellated => key!("kernel-not-tessellated"),
            RefusalReason::Stopped => key!("kernel-stopped"),
            RefusalReason::KernelFault => key!("kernel-fault"),
            RefusalReason::HoleWiderThanFace { .. } => key!("kernel-hole-wider-than-face"),
            RefusalReason::AugerOuterNotAboveShaft { .. } => key!("kernel-auger-outer-not-above-shaft"),
            RefusalReason::ThreadNotOfFace { .. } => key!("kernel-thread-not-of-face"),
            RefusalReason::ThreadTooDeep { .. } => key!("kernel-thread-too-deep"),
            RefusalReason::ThreadLongerThanFace { .. } => key!("kernel-thread-longer-than-face"),
            RefusalReason::FeatureChangeNotFound => key!("kernel-feature-change-not-found"),
        }
    }
}

impl Said for RefusalReason {
    #[expect(clippy::too_many_lines, reason = "one arm per reason reads as the table of every refusal's arguments")]
    #[expect(clippy::match_same_arms, reason = "one arm per reason reads as the table of every refusal's arguments")]
    fn phrase(&self) -> Phrase {
        let phrase = Phrase::new(self.key());
        match self {
            RefusalReason::BodyNotHeld { input } => phrase.with("input", nested(input_name(*input))),
            RefusalReason::NotAboveZero { size } => phrase.with("size", nested(size_name(*size))),
            RefusalReason::NothingNamed { what } => phrase.with("what", nested(named_name(*what))),
            RefusalReason::EdgesNotFound { lost, held } | RefusalReason::FacesNotFound { lost, held } => {
                phrase.with("asked", names(lost)).with("held", Arg::count(*held))
            }
            RefusalReason::PathEdgesLost { lost } => phrase.with("lost", names(lost)),
            RefusalReason::FilletRadiusTooBig { radius, issues, smooth_skipped } => {
                let lowest = issues
                    .iter()
                    .filter_map(|i| match i.takes {
                        EdgeTakes::UpTo { radius } => Some(radius.mm),
                        EdgeTakes::Nothing { .. } => None,
                    })
                    .reduce(f64::min);
                // the smooth junction is said only where an edge that takes nothing ends at one
                let at_junction = issues
                    .iter()
                    .any(|i| matches!(i.takes, EdgeTakes::Nothing { why: TakesNothing::EndsAtSmoothJunction }));
                let takes = match lowest {
                    Some(mm) => Phrase::new(key!("kernel-fillet-takes-up-to")).with("radius", length(Length::mm(mm))),
                    None if at_junction => Phrase::new(key!("kernel-fillet-takes-nothing")),
                    None => Phrase::new(key!("kernel-fillet-takes-no-radius")),
                };
                phrase
                    .with("radius", length(*radius))
                    .with("edges", Arg::count(issues.len()))
                    .with("takes", nested(takes))
                    .with("smooth", Arg::count(*smooth_skipped))
            }
            RefusalReason::FilletEdgesOneByOne { radius } => phrase.with("radius", length(*radius)),
            RefusalReason::ChamferTooBig { leg, faults, largest } => {
                let takes = match largest {
                    Some(largest) => Phrase::new(key!("kernel-chamfer-takes-up-to")).with("leg", length(*largest)),
                    None => Phrase::new(key!("kernel-chamfer-takes-smaller")),
                };
                phrase.with("leg", length(*leg)).with("named", Arg::count(faults.len())).with("takes", nested(takes))
            }
            RefusalReason::BlendNotBuilt { scope, stage, faults, builds_at } => {
                let builds = match builds_at {
                    Some(share) => Phrase::new(key!("kernel-blend-builds-at")).with(
                        "percent",
                        Arg::Number(Measure { value: 100.0 * share.share, precision: Precision::Whole }),
                    ),
                    None => Phrase::new(key!("kernel-blend-builds-smaller")),
                };
                phrase
                    .with("scope", nested(scope_name(*scope)))
                    .with("why", nested(stage_name(*stage)))
                    .with("named", Arg::count(faults.len()))
                    .with("builds", nested(builds))
            }
            RefusalReason::BlendPastBody { beyond } => phrase.with("beyond", length(*beyond)),
            RefusalReason::CornerSetbackNotBuilt { setback } => phrase.with("setback", length(*setback)),
            RefusalReason::ChamferAngleOpen { angle, most } => {
                phrase.with("angle", degrees(*angle)).with("most", degrees(*most))
            }
            RefusalReason::BlendStopAngleVaries { least, most } => {
                phrase.with("least", degrees(*least)).with("most", degrees(*most))
            }
            RefusalReason::ToleranceOverCeiling { tolerance, ceiling }
            | RefusalReason::BodyTooLoose { tolerance, ceiling } => {
                phrase.with("tolerance", micrometres(*tolerance)).with("ceiling", micrometres(*ceiling))
            }
            RefusalReason::BlendVolumeWrong { before, after }
            | RefusalReason::NothingRemoved { before, after }
            | RefusalReason::NothingAdded { before, after } => {
                phrase.with("before", volume(*before)).with("after", volume(*after))
            }
            RefusalReason::ShellThicknessOverRound { thickness, round } => {
                phrase.with("thickness", length(*thickness)).with("round", length(*round))
            }
            RefusalReason::ShellOfMultiShellBody { shells } => phrase.with("shells", Arg::count(*shells)),
            RefusalReason::ShellNotBuilt { stage, cause } => {
                phrase.with("stage", nested(shell_stage_name(*stage))).with("cause", nested(offset_cause_name(*cause)))
            }
            RefusalReason::DraftFailed { angle } | RefusalReason::DraftFaceCannotTilt { angle } => {
                phrase.with("angle", degrees(*angle))
            }
            RefusalReason::PushNotBuilt { stage } => phrase.with("stage", nested(push_stage_name(*stage))),
            RefusalReason::SplitPieceCount { asked, got } => {
                phrase.with("asked", pieces(*asked)).with("got", pieces(*got))
            }
            RefusalReason::SolidMissing { solid, solids } => {
                phrase.with("solid", Arg::place(solid.index)).with("solids", pieces(*solids))
            }
            RefusalReason::OffsetPastRadius { radius } => phrase.with("radius", length(*radius)),
            RefusalReason::SurfaceDoesNotClose { free } => phrase.with("free", Arg::count(*free)),
            RefusalReason::PatchBoundaryOpen { found, asked } => {
                phrase.with("found", Arg::count(*found)).with("asked", Arg::count(*asked))
            }
            RefusalReason::HelixNotBuilt { stage } => phrase.with("stage", nested(helix_stage_name(*stage))),
            RefusalReason::TooManyStarts { starts, limit } => {
                phrase.with("starts", Arg::count(*starts)).with("limit", Arg::count(*limit))
            }
            RefusalReason::RecessNotWider { recess, hole } => {
                phrase.with("recess", length(*recess)).with("hole", length(*hole))
            }
            RefusalReason::HoleWiderThanFace { diameter, face } => {
                phrase.with("diameter", length(*diameter)).with("face", length(*face))
            }
            RefusalReason::AugerOuterNotAboveShaft { outer, shaft } => {
                phrase.with("outer", length(*outer)).with("shaft", length(*shaft))
            }
            RefusalReason::ThreadNotOfFace { nominal, face } => {
                phrase.with("nominal", length(*nominal)).with("face", length(*face))
            }
            // the words write "mm" after each number themselves, as the Thread tool says them
            RefusalReason::ThreadTooDeep { depth, radius, nominal, pitch } => phrase
                .with("depth", hundredths(*depth))
                .with("radius", hundredths(*radius))
                .with("dia", hundredths(*nominal))
                .with("pitch", hundredths(*pitch)),
            RefusalReason::ThreadLongerThanFace { length, face } => {
                phrase.with("length", hundredths(*length)).with("face", hundredths(*face))
            }
            RefusalReason::WireVersion { got } => phrase.with("got", Arg::count(*got)),
            RefusalReason::LoftNeedsTwoSections { given } => phrase.with("given", Arg::count(*given)),
            RefusalReason::SectionNotClosed { section, of } => {
                phrase.with("section", Arg::count(*section)).with("of", Arg::count(*of))
            }
            RefusalReason::PathBroken { fault } => phrase.with("fault", nested(path_fault_name(*fault))),
            RefusalReason::MeshNotRecognised { stage } => phrase.with("stage", nested(recognise_stage_name(*stage))),
            RefusalReason::NeedsSourceBody
            | RefusalReason::SourceUnused
            | RefusalReason::NeedsSolid
            | RefusalReason::PathEdgesApart
            | RefusalReason::AllEdgesSmooth
            | RefusalReason::BodyHasNoEdges
            | RefusalReason::BlendSeamStuck
            | RefusalReason::ChamferReferenceApart { .. }
            | RefusalReason::ChordFacesTangent
            | RefusalReason::FullRoundNotFound
            | RefusalReason::FilletRadiiAlongOneChain
            | RefusalReason::ChamferSizesAlongOneChain
            | RefusalReason::ChamferMitreNotBuilt
            | RefusalReason::ThickenNotBuilt
            | RefusalReason::PlateNotJoined
            | RefusalReason::PushCurvedFace
            | RefusalReason::RemoveFacesNotClosed
            | RefusalReason::RemovedNoFace
            | RefusalReason::PlaneCrossesNoFace
            | RefusalReason::TrimDividesNothing
            | RefusalReason::TrimKeepsNothing
            | RefusalReason::MirrorOfHollowBody
            | RefusalReason::StitchNothingJoined
            | RefusalReason::PatchNotBuilt
            | RefusalReason::HelixProfilePastAxis
            | RefusalReason::HelixTooShort
            | RefusalReason::TorusThroughItself
            | RefusalReason::NoProfile
            | RefusalReason::ProfileNotClosed
            | RefusalReason::ProfileCrossesAxis
            | RefusalReason::AxisAcrossProfilePlane
            | RefusalReason::LoftNotBuilt
            | RefusalReason::LoftHolesUnmatched
            | RefusalReason::SweepNotBuilt
            | RefusalReason::SweepProfileLost
            | RefusalReason::FaceNotAhead
            | RefusalReason::NothingInCommon
            | RefusalReason::FeatureChangeNotFound
            | RefusalReason::EmptyResult
            | RefusalReason::BrokenSolid
            | RefusalReason::MeshNotSewn
            | RefusalReason::ShapeBytesUnreadable
            | RefusalReason::NotTessellated
            | RefusalReason::Stopped
            | RefusalReason::KernelFault => phrase,
        }
    }

    fn tone(&self) -> Tone {
        match self {
            // what the person asked cannot be built as asked; they can change the request
            RefusalReason::NeedsSourceBody
            | RefusalReason::NeedsSolid
            | RefusalReason::NotAboveZero { .. }
            | RefusalReason::NothingNamed { .. }
            | RefusalReason::EdgesNotFound { .. }
            | RefusalReason::FacesNotFound { .. }
            | RefusalReason::PathEdgesLost { .. }
            | RefusalReason::PathEdgesApart
            | RefusalReason::AllEdgesSmooth
            | RefusalReason::BodyHasNoEdges
            | RefusalReason::FilletRadiusTooBig { .. }
            | RefusalReason::FilletEdgesOneByOne { .. }
            | RefusalReason::ChamferTooBig { .. }
            | RefusalReason::BlendNotBuilt { .. }
            | RefusalReason::ShellThicknessOverRound { .. }
            | RefusalReason::ShellOfMultiShellBody { .. }
            | RefusalReason::ShellNotBuilt { .. }
            | RefusalReason::ThickenNotBuilt
            | RefusalReason::PlateNotJoined
            | RefusalReason::DraftFailed { .. }
            | RefusalReason::DraftFaceCannotTilt { .. }
            | RefusalReason::PushCurvedFace
            | RefusalReason::PushNotBuilt { .. }
            | RefusalReason::RemoveFacesNotClosed
            | RefusalReason::RemovedNoFace
            | RefusalReason::PlaneCrossesNoFace
            | RefusalReason::SplitPieceCount { .. }
            | RefusalReason::SolidMissing { .. }
            | RefusalReason::TrimDividesNothing
            | RefusalReason::TrimKeepsNothing
            | RefusalReason::MirrorOfHollowBody
            | RefusalReason::OffsetPastRadius { .. }
            | RefusalReason::SurfaceDoesNotClose { .. }
            | RefusalReason::StitchNothingJoined
            | RefusalReason::PatchBoundaryOpen { .. }
            | RefusalReason::PatchNotBuilt
            | RefusalReason::HelixProfilePastAxis
            | RefusalReason::HelixTooShort
            | RefusalReason::HelixNotBuilt { .. }
            | RefusalReason::TooManyStarts { .. }
            | RefusalReason::RecessNotWider { .. }
            | RefusalReason::HoleWiderThanFace { .. }
            | RefusalReason::AugerOuterNotAboveShaft { .. }
            | RefusalReason::ThreadNotOfFace { .. }
            | RefusalReason::ThreadTooDeep { .. }
            | RefusalReason::ThreadLongerThanFace { .. }
            | RefusalReason::TorusThroughItself
            | RefusalReason::NoProfile
            | RefusalReason::ProfileNotClosed
            | RefusalReason::ProfileCrossesAxis
            | RefusalReason::AxisAcrossProfilePlane
            | RefusalReason::LoftNeedsTwoSections { .. }
            | RefusalReason::SectionNotClosed { .. }
            | RefusalReason::LoftNotBuilt
            | RefusalReason::LoftHolesUnmatched
            | RefusalReason::PathBroken { .. }
            | RefusalReason::SweepNotBuilt
            | RefusalReason::SweepProfileLost
            | RefusalReason::FaceNotAhead
            | RefusalReason::NothingRemoved { .. }
            | RefusalReason::NothingAdded { .. }
            | RefusalReason::NothingInCommon
            | RefusalReason::FeatureChangeNotFound
            | RefusalReason::EmptyResult
            | RefusalReason::MeshNotSewn
            | RefusalReason::MeshNotRecognised { .. }
            | RefusalReason::CornerSetbackNotBuilt { .. }
            | RefusalReason::ChamferReferenceApart { .. }
            | RefusalReason::ChamferAngleOpen { .. }
            | RefusalReason::BlendStopAngleVaries { .. }
            | RefusalReason::FullRoundNotFound
            | RefusalReason::ChordFacesTangent
            | RefusalReason::FilletRadiiAlongOneChain
            | RefusalReason::ChamferSizesAlongOneChain
            | RefusalReason::ChamferMitreNotBuilt
            | RefusalReason::BodyTooLoose { .. } => Tone::Refusal,
            // something failed that the person did not cause: a malformed request, a missing input, the kernel itself
            RefusalReason::SourceUnused
            | RefusalReason::BodyNotHeld { .. }
            | RefusalReason::BlendSeamStuck
            | RefusalReason::BlendPastBody { .. }
            | RefusalReason::BlendVolumeWrong { .. }
            | RefusalReason::WireVersion { .. }
            | RefusalReason::BrokenSolid
            | RefusalReason::ToleranceOverCeiling { .. }
            | RefusalReason::ShapeBytesUnreadable
            | RefusalReason::NotTessellated
            | RefusalReason::KernelFault => Tone::Error,
            // the person asked it to stop
            RefusalReason::Stopped => Tone::Info,
        }
    }
}

impl Said for KernelRefusal {
    /// The reason said inside the words of the operation it stopped (`kernel-refused-in`: the operation's name as `op`,
    /// the reason's own phrase as `why`), so the person reads which operation refused and the words of each reason
    /// keep only the placeholders of their own numbers.
    fn phrase(&self) -> Phrase {
        Phrase::new(key!("kernel-refused-in"))
            .with("op", nested(self.op.name()))
            .with("why", nested(self.reason.phrase()))
    }

    fn tone(&self) -> Tone {
        self.reason.tone()
    }
}

/// The name of an input body.
fn input_name(input: InputBody) -> Phrase {
    Phrase::new(match input {
        InputBody::Source => key!("kernel-input-source"),
        InputBody::Tool => key!("kernel-input-tool"),
        InputBody::Surface => key!("kernel-input-surface"),
        InputBody::Sheet => key!("kernel-input-sheet"),
        InputBody::Join => key!("kernel-input-join"),
        InputBody::PathBody => key!("kernel-input-path-body"),
        InputBody::Asked => key!("kernel-input-asked"),
    })
}

/// The name of a size.
fn size_name(size: SizeName) -> Phrase {
    Phrase::new(match size {
        SizeName::Radius => key!("kernel-size-radius"),
        SizeName::Leg => key!("kernel-size-leg"),
        SizeName::Distance => key!("kernel-size-distance"),
        SizeName::Thickness => key!("kernel-size-thickness"),
        SizeName::Lead => key!("kernel-size-lead"),
        SizeName::Length => key!("kernel-size-length"),
        SizeName::SurfaceRadius => key!("kernel-size-surface-radius"),
        SizeName::Depth => key!("kernel-size-depth"),
        SizeName::Diameter => key!("kernel-size-diameter"),
        SizeName::Height => key!("kernel-size-height"),
        SizeName::Angle => key!("kernel-size-angle"),
        SizeName::Starts => key!("kernel-size-starts"),
        SizeName::Chord => key!("kernel-size-chord"),
    })
}

/// The name of what was to be named.
fn named_name(what: Named) -> Phrase {
    Phrase::new(match what {
        Named::Edges => key!("kernel-named-edges"),
        Named::Faces => key!("kernel-named-faces"),
        Named::PathEdges => key!("kernel-named-path-edges"),
        Named::BoundaryEdges => key!("kernel-named-boundary-edges"),
        Named::Sites => key!("kernel-named-sites"),
        Named::Sheets => key!("kernel-named-sheets"),
        Named::Copies => key!("kernel-named-copies"),
    })
}

/// The name of the scope of a blend.
fn scope_name(scope: EdgeScope) -> Phrase {
    Phrase::new(match scope {
        EdgeScope::EveryEdge => key!("kernel-scope-every-edge"),
        EdgeScope::TheseEdges => key!("kernel-scope-these-edges"),
    })
}

/// The words of where a rounding the kernel did not build stopped.
fn stage_name(stage: BlendStage) -> Phrase {
    Phrase::new(match stage {
        BlendStage::Unsaid => key!("kernel-blend-stage-unsaid"),
        BlendStage::NoStart => key!("kernel-blend-stage-no-start"),
        BlendStage::WalkStopped => key!("kernel-blend-stage-walk-stopped"),
        BlendStage::Twisted => key!("kernel-blend-stage-twisted"),
        BlendStage::Corner => key!("kernel-blend-stage-corner"),
        BlendStage::NotSound => key!("kernel-blend-stage-not-sound"),
        BlendStage::Crossing => key!("kernel-blend-stage-crossing"),
        BlendStage::FaceEaten => key!("kernel-blend-stage-face-eaten"),
        BlendStage::OverCeiling => key!("kernel-blend-stage-over-ceiling"),
    })
}

/// The name of a step of a shell.
fn shell_stage_name(stage: ShellStage) -> Phrase {
    Phrase::new(match stage {
        ShellStage::Offset => key!("kernel-shell-stage-offset"),
        ShellStage::Opening => key!("kernel-shell-stage-opening"),
        ShellStage::Wall => key!("kernel-shell-stage-wall"),
        ShellStage::Halves => key!("kernel-shell-stage-halves"),
    })
}

/// What a cause of an offset the kernel told says, after the step of a shell; nothing for no cause told.
fn offset_cause_name(cause: OffsetCause) -> Phrase {
    Phrase::new(match cause {
        OffsetCause::Unsaid => key!("kernel-offset-cause-unsaid"),
        OffsetCause::BadNormals => key!("kernel-offset-cause-bad-normals"),
        OffsetCause::C0Geometry => key!("kernel-offset-cause-c0"),
        OffsetCause::NotConnected => key!("kernel-offset-cause-not-connected"),
        OffsetCause::CannotTrimEdges => key!("kernel-offset-cause-trim-edges"),
        OffsetCause::CannotFuseVertices => key!("kernel-offset-cause-fuse-vertices"),
        OffsetCause::CannotExtendEdge => key!("kernel-offset-cause-extend-edge"),
        OffsetCause::MixedConnectivity => key!("kernel-offset-cause-mixed"),
        OffsetCause::DegeneratedFace => key!("kernel-offset-cause-degenerated-face"),
        OffsetCause::NoOffsetFaces => key!("kernel-offset-cause-no-faces"),
    })
}

/// The name of a step of a push.
fn push_stage_name(stage: PushStage) -> Phrase {
    Phrase::new(match stage {
        PushStage::Tool => key!("kernel-push-stage-tool"),
        PushStage::Offset => key!("kernel-push-stage-offset"),
        PushStage::Result => key!("kernel-push-stage-result"),
    })
}

/// The name of a step of a helix.
fn helix_stage_name(stage: HelixStage) -> Phrase {
    Phrase::new(match stage {
        HelixStage::Profile => key!("kernel-helix-stage-profile"),
        HelixStage::Rail => key!("kernel-helix-stage-rail"),
        HelixStage::Face => key!("kernel-helix-stage-face"),
        HelixStage::Cap => key!("kernel-helix-stage-cap"),
        HelixStage::Sew => key!("kernel-helix-stage-sew"),
        HelixStage::Pipe => key!("kernel-helix-stage-pipe"),
    })
}

/// The name of a fault of a sweep path.
fn path_fault_name(fault: PathFault) -> Phrase {
    Phrase::new(match fault {
        PathFault::NotJoined => key!("kernel-path-not-joined"),
        PathFault::NoStartDirection => key!("kernel-path-no-start-direction"),
        PathFault::TooShort => key!("kernel-path-too-short"),
    })
}

/// The name of a step of a recognition.
fn recognise_stage_name(stage: RecogniseStage) -> Phrase {
    Phrase::new(match stage {
        RecogniseStage::Regions => key!("kernel-recognise-stage-regions"),
        RecogniseStage::Faces => key!("kernel-recognise-stage-faces"),
        RecogniseStage::Sew => key!("kernel-recognise-stage-sew"),
    })
}

/// A nested phrase argument.
fn nested(phrase: Phrase) -> Arg {
    Arg::Phrase(Box::new(phrase))
}

/// The count of names in a list.
fn names(list: &[NameId]) -> Arg {
    Arg::count(list.len())
}

/// A count of pieces.
fn pieces(p: PieceCount) -> Arg {
    Arg::count(p.pieces)
}

/// A length argument.
fn length(l: Length) -> Arg {
    Arg::length(l.mm)
}

/// A length as a bare number to the hundredth, for words that write their unit themselves.
/// A length in micrometres to two places: a gap of a ten-thousandth of a millimetre, which the person's two places of a
/// millimetre show as nought.
fn micrometres(l: Length) -> Arg {
    Arg::Number(Measure { value: l.mm * 1000.0, precision: Precision::Hundredths })
}

fn hundredths(l: Length) -> Arg {
    Arg::Number(Measure { value: l.mm, precision: Precision::Hundredths })
}

/// An angle argument in degrees.
fn degrees(a: Angle) -> Arg {
    Arg::Angle(a.to_degrees())
}

/// A volume argument in mm^3, shown to hundredths.
fn volume(v: Volume) -> Arg {
    Arg::Number(Measure { value: v.mm3, precision: Precision::Hundredths })
}
