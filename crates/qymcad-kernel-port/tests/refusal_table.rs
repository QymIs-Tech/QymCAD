//! Every refusal reason, landing note and exchange error is said: its own catalogue key under `kernel-`, a tone that
//! fits what happened, and its numbers as typed arguments.

use std::collections::BTreeSet;
use std::path::PathBuf;

use qymcad_kernel_port::{
    BlendEdgeFault, BlendStage, BodyKey, EdgeScope, EdgeTakes, ExactFormat, ExchangeError, FaceName, FaceRole,
    FilletEdgeIssue, HelixStage, InputBody, KernelRefusal, LandingNote, NameId, NameSource, Named, NodeKey,
    OffsetCause, OpKind, PathFault, PieceCount, PushStage, RecogniseStage, RefusalReason, ShellStage, SizeName,
    SolidIndex, TakesNothing, Volume,
};
use qymcad_math::{Angle, Length, Relative};
use qymcad_phrase::{Arg, MessageKey, Phrase, Precision, Said, Tone};

/// A face name to fill the lists of a reason.
fn a_name(index: u32) -> NameId {
    NameId::of_face(&FaceName::whole(NodeKey::from_bits(7), FaceRole::Blend, NameSource::Index { index }))
}

/// One sample of every reason.
fn every_reason() -> Vec<RefusalReason> {
    vec![
        RefusalReason::NeedsSourceBody,
        RefusalReason::SourceUnused,
        RefusalReason::BodyNotHeld { input: InputBody::Tool },
        RefusalReason::NeedsSolid,
        RefusalReason::NotAboveZero { size: SizeName::Radius },
        RefusalReason::NothingNamed { what: Named::Edges },
        RefusalReason::EdgesNotFound { lost: vec![a_name(1), a_name(2)], held: 26 },
        RefusalReason::FacesNotFound { lost: vec![a_name(3)], held: 6 },
        RefusalReason::PathEdgesLost { lost: vec![a_name(4)] },
        RefusalReason::PathEdgesApart,
        RefusalReason::AllEdgesSmooth,
        RefusalReason::BodyHasNoEdges,
    ]
    .into_iter()
    .chain(blend_reasons())
    .chain(shell_causes())
    .chain([
        RefusalReason::BlendSeamStuck,
        RefusalReason::BlendPastBody { beyond: Length::mm(1.5) },
        RefusalReason::BlendVolumeWrong { before: Volume::mm3(1000.0), after: Volume::mm3(1200.0) },
        RefusalReason::ShellThicknessOverRound { thickness: Length::mm(3.0), round: Length::mm(2.0) },
        RefusalReason::ShellOfMultiShellBody { shells: 2 },
        RefusalReason::ShellNotBuilt { stage: ShellStage::Wall, cause: OffsetCause::Unsaid },
        RefusalReason::ThickenNotBuilt,
        RefusalReason::PlateNotJoined,
        RefusalReason::DraftFailed { angle: Angle::degrees(5.0) },
        RefusalReason::DraftFaceCannotTilt { angle: Angle::degrees(7.0) },
        RefusalReason::PushCurvedFace,
        RefusalReason::PushNotBuilt { stage: PushStage::Tool },
        RefusalReason::RemoveFacesNotClosed,
        RefusalReason::RemovedNoFace,
        RefusalReason::PlaneCrossesNoFace,
        RefusalReason::SplitPieceCount { asked: PieceCount::of(2), got: PieceCount::of(3) },
        RefusalReason::SolidMissing { solid: SolidIndex { index: 4 }, solids: PieceCount::of(2) },
        RefusalReason::TrimDividesNothing,
        RefusalReason::TrimKeepsNothing,
        RefusalReason::MirrorOfHollowBody,
        RefusalReason::OffsetPastRadius { radius: Length::mm(10.0) },
        RefusalReason::SurfaceDoesNotClose { free: 4 },
        RefusalReason::StitchNothingJoined,
        RefusalReason::PatchBoundaryOpen { found: 1, asked: 3 },
        RefusalReason::PatchNotBuilt,
        RefusalReason::HelixProfilePastAxis,
        RefusalReason::HelixTooShort,
        RefusalReason::HelixNotBuilt { stage: HelixStage::Sew },
        RefusalReason::TooManyStarts { starts: 9, limit: 8 },
        RefusalReason::RecessNotWider { recess: Length::mm(12.0), hole: Length::mm(14.0) },
        RefusalReason::TorusThroughItself,
        RefusalReason::NoProfile,
        RefusalReason::ProfileNotClosed,
        RefusalReason::WireVersion { got: 2 },
        RefusalReason::ProfileCrossesAxis,
        RefusalReason::AxisAcrossProfilePlane,
        RefusalReason::LoftNeedsTwoSections { given: 1 },
        RefusalReason::SectionNotClosed { section: 2, of: 3 },
        RefusalReason::LoftNotBuilt,
        RefusalReason::PathBroken { fault: PathFault::NoStartDirection },
        RefusalReason::SweepNotBuilt,
        RefusalReason::SweepProfileLost,
        RefusalReason::FaceNotAhead,
        RefusalReason::NothingRemoved { before: Volume::mm3(11546.04), after: Volume::mm3(11546.04) },
        RefusalReason::NothingAdded { before: Volume::mm3(8000.0), after: Volume::mm3(8000.0) },
        RefusalReason::NothingInCommon,
        RefusalReason::EmptyResult,
        RefusalReason::BrokenSolid,
        RefusalReason::MeshNotSewn,
        RefusalReason::MeshNotRecognised { stage: RecogniseStage::Faces },
        RefusalReason::MeshIsFreeForm { faces: 11_393 },
        RefusalReason::ShapeBytesUnreadable,
        RefusalReason::NotTessellated,
        RefusalReason::Stopped,
        RefusalReason::KernelFault,
        RefusalReason::HoleWiderThanFace { diameter: Length::mm(14.0), face: Length::mm(10.0) },
        RefusalReason::AugerOuterNotAboveShaft { outer: Length::mm(8.0), shaft: Length::mm(10.0) },
        RefusalReason::ThreadNotOfFace { nominal: Length::mm(20.0), face: Length::mm(10.0) },
        RefusalReason::ThreadTooDeep {
            depth: Length::mm(4.9),
            radius: Length::mm(5.0),
            nominal: Length::mm(10.0),
            pitch: Length::mm(8.0),
        },
        RefusalReason::ThreadLongerThanFace { length: Length::mm(30.0), face: Length::mm(20.0) },
        RefusalReason::FeatureChangeNotFound,
        RefusalReason::ToleranceOverCeiling { tolerance: Length::mm(0.004), ceiling: Length::mm(0.001) },
        RefusalReason::BodyTooLoose { tolerance: Length::mm(0.5), ceiling: Length::mm(0.001) },
        RefusalReason::CornerSetbackNotBuilt { setback: Length::mm(2.0) },
        RefusalReason::ChamferReferenceApart { face: a_name(4) },
        RefusalReason::ChamferAngleOpen { angle: Angle::degrees(50.0), most: Angle::degrees(45.0) },
        RefusalReason::FullRoundNotFound,
        RefusalReason::ChordFacesTangent,
        RefusalReason::ChordTiltPastFaces,
        RefusalReason::ChamferMitreNotBuilt,
        RefusalReason::FilletRadiiAlongOneChain,
        RefusalReason::ChamferSizesAlongOneChain,
    ])
    .collect()
}
/// A shell not built for every cause the kernel tells of its offset.
fn shell_causes() -> Vec<RefusalReason> {
    vec![
        RefusalReason::ShellNotBuilt { stage: ShellStage::Offset, cause: OffsetCause::BadNormals },
        RefusalReason::ShellNotBuilt { stage: ShellStage::Offset, cause: OffsetCause::C0Geometry },
        RefusalReason::ShellNotBuilt { stage: ShellStage::Offset, cause: OffsetCause::NotConnected },
        RefusalReason::ShellNotBuilt { stage: ShellStage::Offset, cause: OffsetCause::CannotTrimEdges },
        RefusalReason::ShellNotBuilt { stage: ShellStage::Offset, cause: OffsetCause::CannotFuseVertices },
        RefusalReason::ShellNotBuilt { stage: ShellStage::Offset, cause: OffsetCause::CannotExtendEdge },
        RefusalReason::ShellNotBuilt { stage: ShellStage::Offset, cause: OffsetCause::MixedConnectivity },
        RefusalReason::ShellNotBuilt { stage: ShellStage::Offset, cause: OffsetCause::DegeneratedFace },
        RefusalReason::ShellNotBuilt { stage: ShellStage::Offset, cause: OffsetCause::NoOffsetFaces },
    ]
}

/// One sample of every reason of a blend the kernel refused, in their place among the others.
fn blend_reasons() -> Vec<RefusalReason> {
    vec![
        RefusalReason::FilletRadiusTooBig {
            radius: Length::mm(5.0),
            issues: vec![
                FilletEdgeIssue { edge: a_name(5), takes: EdgeTakes::UpTo { radius: Length::mm(2.5) }, narrow: None },
                FilletEdgeIssue { edge: a_name(6), takes: EdgeTakes::UpTo { radius: Length::mm(0.5) }, narrow: None },
                FilletEdgeIssue {
                    edge: a_name(7),
                    takes: EdgeTakes::Nothing { why: TakesNothing::EndsAtSmoothJunction },
                    narrow: None,
                },
            ],
            smooth_skipped: 2,
        },
        RefusalReason::FilletEdgesOneByOne { radius: Length::mm(3.0) },
        RefusalReason::ChamferTooBig {
            leg: Length::mm(4.0),
            faults: vec![BlendEdgeFault { edge: a_name(8), why: BlendStage::NoStart }],
            largest: Some(Length::mm(2.5)),
        },
        RefusalReason::BlendNotBuilt {
            scope: EdgeScope::TheseEdges,
            stage: BlendStage::Crossing,
            faults: vec![
                BlendEdgeFault { edge: a_name(9), why: BlendStage::Crossing },
                BlendEdgeFault { edge: a_name(10), why: BlendStage::Crossing },
            ],
            builds_at: Some(Relative { share: 0.62 }),
        },
    ]
}

/// The place of a reason in the enum. Exhaustive, so a new reason does not compile here until it has a sample above.
fn place(reason: &RefusalReason) -> usize {
    match reason {
        RefusalReason::NeedsSourceBody => 0,
        RefusalReason::SourceUnused => 1,
        RefusalReason::BodyNotHeld { .. } => 2,
        RefusalReason::NeedsSolid => 3,
        RefusalReason::NotAboveZero { .. } => 4,
        RefusalReason::NothingNamed { .. } => 5,
        RefusalReason::EdgesNotFound { .. } => 6,
        RefusalReason::FacesNotFound { .. } => 7,
        RefusalReason::PathEdgesLost { .. } => 8,
        RefusalReason::PathEdgesApart => 9,
        RefusalReason::AllEdgesSmooth => 10,
        RefusalReason::BodyHasNoEdges => 11,
        RefusalReason::FilletRadiusTooBig { .. } => 12,
        RefusalReason::FilletEdgesOneByOne { .. } => 13,
        RefusalReason::ChamferTooBig { .. } => 14,
        RefusalReason::BlendNotBuilt { .. } => 15,
        RefusalReason::BlendSeamStuck => 16,
        RefusalReason::BlendPastBody { .. } => 17,
        RefusalReason::BlendVolumeWrong { .. } => 18,
        RefusalReason::ShellThicknessOverRound { .. } => 19,
        RefusalReason::ShellOfMultiShellBody { .. } => 20,
        RefusalReason::ShellNotBuilt { .. } => 21,
        RefusalReason::ThickenNotBuilt => 22,
        RefusalReason::PlateNotJoined => 23,
        RefusalReason::DraftFailed { .. } => 24,
        RefusalReason::DraftFaceCannotTilt { .. } => 25,
        RefusalReason::PushCurvedFace => 26,
        RefusalReason::PushNotBuilt { .. } => 27,
        RefusalReason::RemoveFacesNotClosed => 28,
        RefusalReason::RemovedNoFace => 29,
        RefusalReason::PlaneCrossesNoFace => 30,
        RefusalReason::SplitPieceCount { .. } => 31,
        RefusalReason::SolidMissing { .. } => 32,
        RefusalReason::TrimDividesNothing => 33,
        RefusalReason::TrimKeepsNothing => 34,
        RefusalReason::MirrorOfHollowBody => 35,
        RefusalReason::OffsetPastRadius { .. } => 36,
        RefusalReason::SurfaceDoesNotClose { .. } => 37,
        RefusalReason::StitchNothingJoined => 38,
        RefusalReason::PatchBoundaryOpen { .. } => 39,
        RefusalReason::PatchNotBuilt => 40,
        RefusalReason::HelixProfilePastAxis => 41,
        RefusalReason::HelixTooShort => 42,
        RefusalReason::HelixNotBuilt { .. } => 43,
        RefusalReason::TooManyStarts { .. } => 44,
        RefusalReason::RecessNotWider { .. } => 45,
        RefusalReason::TorusThroughItself => 46,
        RefusalReason::NoProfile => 47,
        RefusalReason::ProfileNotClosed => 48,
        RefusalReason::WireVersion { .. } => 49,
        RefusalReason::ProfileCrossesAxis => 50,
        RefusalReason::AxisAcrossProfilePlane => 51,
        RefusalReason::LoftNeedsTwoSections { .. } => 52,
        RefusalReason::SectionNotClosed { .. } => 53,
        RefusalReason::LoftNotBuilt => 54,
        RefusalReason::PathBroken { .. } => 55,
        RefusalReason::SweepNotBuilt => 56,
        RefusalReason::SweepProfileLost => 57,
        RefusalReason::FaceNotAhead => 58,
        RefusalReason::NothingRemoved { .. } => 59,
        RefusalReason::NothingAdded { .. } => 60,
        RefusalReason::NothingInCommon => 61,
        RefusalReason::EmptyResult => 62,
        RefusalReason::BrokenSolid => 63,
        RefusalReason::MeshNotSewn => 64,
        RefusalReason::MeshNotRecognised { .. } => 65,
        RefusalReason::ShapeBytesUnreadable => 66,
        RefusalReason::NotTessellated => 67,
        RefusalReason::Stopped => 68,
        RefusalReason::KernelFault => 69,
        RefusalReason::HoleWiderThanFace { .. } => 70,
        RefusalReason::AugerOuterNotAboveShaft { .. } => 71,
        RefusalReason::ThreadNotOfFace { .. } => 72,
        RefusalReason::ThreadTooDeep { .. } => 73,
        RefusalReason::ThreadLongerThanFace { .. } => 74,
        RefusalReason::FeatureChangeNotFound => 75,
        RefusalReason::ToleranceOverCeiling { .. } => 76,
        RefusalReason::CornerSetbackNotBuilt { .. } => 77,
        RefusalReason::ChamferReferenceApart { .. } => 78,
        RefusalReason::ChamferAngleOpen { .. } => 79,
        RefusalReason::ChordFacesTangent => 80,
        RefusalReason::ChamferMitreNotBuilt => 81,
        RefusalReason::FilletRadiiAlongOneChain => 82,
        RefusalReason::ChamferSizesAlongOneChain => 83,
        RefusalReason::FullRoundNotFound => 84,
        RefusalReason::BodyTooLoose { .. } => 85,
        RefusalReason::ChordTiltPastFaces => 86,
        RefusalReason::MeshIsFreeForm { .. } => 87,
    }
}

/// The text of a built-in key of a phrase; `None` for a plugin's key.
fn key_text(phrase: &Phrase) -> Option<&'static str> {
    match &phrase.key {
        MessageKey::Builtin(key) => Some(key.as_str()),
        MessageKey::Plugin(_) => None,
    }
}

/// The argument of a phrase by its placeholder.
fn arg<'a>(phrase: &'a Phrase, name: &str) -> Option<&'a Arg> {
    phrase.args.iter().find(|a| a.name == name).map(|a| &a.value)
}

/// Whether a key is kebab-case English under the kernel's prefix.
fn is_kernel_key(text: &str) -> bool {
    text.starts_with("kernel-")
        && text.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !text.ends_with('-')
        && !text.contains("--")
}

#[test]
fn every_refusal_reason_has_a_sample_its_own_key_and_a_tone() {
    let reasons = every_reason();
    // one sample a reason, but a shell not built, sampled once for each cause the kernel tells of its offset
    let shells = reasons.iter().filter(|reason| matches!(reason, RefusalReason::ShellNotBuilt { .. })).count();
    let places: BTreeSet<usize> = reasons.iter().map(place).collect();
    assert_eq!(places.len() + shells.saturating_sub(1), reasons.len(), "two samples stand for one reason");
    assert_eq!(places, (0..places.len()).collect(), "a reason has no sample");

    let mut keys = BTreeSet::new();
    for reason in &reasons {
        let phrase = reason.phrase();
        let text = key_text(&phrase).expect("a kernel reason is said from the built-in catalogue");
        assert_eq!(text, reason.key().as_str(), "the phrase of {reason:?} is not under its own key");
        assert!(is_kernel_key(text), "{text} is not a kebab-case kernel key");
        let sampled_again = matches!(reason, RefusalReason::ShellNotBuilt { .. }) && keys.contains(text);
        assert!(keys.insert(text) || sampled_again, "{text} is said for two reasons");
        let tone = reason.tone();
        let faults = [RefusalReason::KernelFault, RefusalReason::BrokenSolid, RefusalReason::SourceUnused];
        let fits = if *reason == RefusalReason::Stopped {
            tone == Tone::Info
        } else if faults.contains(reason) {
            tone == Tone::Error
        } else {
            matches!(tone, Tone::Refusal | Tone::Error)
        };
        assert!(fits, "{reason:?} is said in the tone {tone:?}");
    }
}

#[test]
fn a_kernel_refusal_is_its_reason_with_the_operation_named() {
    for reason in every_reason() {
        let refusal = KernelRefusal { op: OpKind::Chamfer, reason: reason.clone() };
        let phrase = refusal.phrase();
        assert_eq!(
            key_text(&phrase),
            Some("kernel-refused-in"),
            "the refusal of {reason:?} is not said in its operation"
        );
        assert_eq!(refusal.tone(), reason.tone(), "the refusal of {reason:?} changed its tone");
        let Some(Arg::Phrase(op)) = arg(&phrase, "op") else { panic!("the operation of {reason:?} is not a phrase") };
        assert_eq!(key_text(op), Some("kernel-op-chamfer"), "the refusal of {reason:?} names another operation");
        let Some(Arg::Phrase(why)) = arg(&phrase, "why") else { panic!("the reason of {reason:?} is not a phrase") };
        assert_eq!(**why, reason.phrase(), "the refusal of {reason:?} says another reason");
        let names: Vec<&str> = phrase.args.iter().map(|a| a.name.as_ref()).collect();
        assert_eq!(names, ["op", "why"], "the refusal of {reason:?} passes other arguments");
    }
}

#[test]
fn numbers_of_a_reason_travel_as_typed_arguments() {
    let shell = RefusalReason::ShellThicknessOverRound { thickness: Length::mm(3.0), round: Length::mm(2.0) }.phrase();
    let Some(Arg::Length(thickness)) = arg(&shell, "thickness") else { panic!("the thickness is not a length") };
    let Some(Arg::Length(round)) = arg(&shell, "round") else { panic!("the rounding is not a length") };
    assert!((thickness.mm - 3.0).abs() < 1e-12 && (round.mm - 2.0).abs() < 1e-12, "{shell:?}");

    let fillet = every_reason().into_iter().find(|r| place(r) == 12).expect("the fillet sample").phrase();
    let Some(Arg::Phrase(takes)) = arg(&fillet, "takes") else { panic!("what the edges take is not a phrase") };
    assert_eq!(key_text(takes), Some("kernel-fillet-takes-up-to"), "{fillet:?}");
    let Some(Arg::Length(up_to)) = arg(takes, "radius") else { panic!("the radius taken is not a length") };
    assert!((up_to.mm - 0.5).abs() < 1e-12, "the radius the refused edges take is not the smallest: {fillet:?}");
    let stuck = RefusalReason::FilletRadiusTooBig {
        radius: Length::mm(5.0),
        issues: vec![FilletEdgeIssue {
            edge: a_name(5),
            takes: EdgeTakes::Nothing { why: TakesNothing::EndsAtSmoothJunction },
            narrow: None,
        }],
        smooth_skipped: 0,
    }
    .phrase();
    let Some(Arg::Phrase(none)) = arg(&stuck, "takes") else { panic!("what a stuck edge takes is not a phrase") };
    assert_eq!(key_text(none), Some("kernel-fillet-takes-nothing"), "{stuck:?}");
    // an edge that takes nothing with no smooth junction at its ends is not told one stops it
    let unsaid = RefusalReason::FilletRadiusTooBig {
        radius: Length::mm(5.0),
        issues: vec![FilletEdgeIssue {
            edge: a_name(5),
            takes: EdgeTakes::Nothing { why: TakesNothing::Unsaid },
            narrow: None,
        }],
        smooth_skipped: 0,
    }
    .phrase();
    let Some(Arg::Phrase(none)) = arg(&unsaid, "takes") else { panic!("what an edge taking nothing takes is unsaid") };
    assert_eq!(key_text(none), Some("kernel-fillet-takes-no-radius"), "{unsaid:?}");
    let Some(Arg::Count(edges)) = arg(&fillet, "edges") else { panic!("the refused edges are not a count") };
    assert_eq!(*edges, 3, "{fillet:?}");

    let lost = RefusalReason::EdgesNotFound { lost: vec![a_name(1), a_name(2)], held: 26 }.phrase();
    let Some(Arg::Count(asked)) = arg(&lost, "asked") else { panic!("the edges asked are not a count") };
    let Some(Arg::Count(held)) = arg(&lost, "held") else { panic!("the edges held are not a count") };
    assert_eq!(*asked, 2, "{lost:?}");
    assert_eq!(*held, 26, "{lost:?}");

    let missing = RefusalReason::SolidMissing { solid: SolidIndex { index: 4 }, solids: PieceCount::of(2) }.phrase();
    let Some(Arg::Count(solid)) = arg(&missing, "solid") else { panic!("the solid asked is not a count") };
    assert_eq!(*solid, 5, "the solid asked is not told counted from 1: {missing:?}");

    let draft = RefusalReason::DraftFailed { angle: Angle::degrees(5.0) }.phrase();
    let Some(Arg::Angle(angle)) = arg(&draft, "angle") else { panic!("the draft angle is not an angle") };
    assert!((*angle - 5.0).abs() < 1e-9, "the draft angle is not told in degrees: {draft:?}");

    let wide = RefusalReason::HoleWiderThanFace { diameter: Length::mm(14.0), face: Length::mm(10.0) }.phrase();
    let Some(Arg::Length(diameter)) = arg(&wide, "diameter") else { panic!("the hole diameter is not a length") };
    let Some(Arg::Length(face)) = arg(&wide, "face") else { panic!("the face width is not a length") };
    assert!((diameter.mm - 14.0).abs() < 1e-12 && (face.mm - 10.0).abs() < 1e-12, "{wide:?}");

    let held = RefusalReason::BodyNotHeld { input: InputBody::Tool }.phrase();
    let Some(Arg::Phrase(input)) = arg(&held, "input") else { panic!("the input is not a phrase") };
    assert_eq!(key_text(input), Some("kernel-input-tool"), "{held:?}");
}

#[test]
fn every_landing_note_is_a_warning_with_its_own_key() {
    let notes = [
        LandingNote::SteppedBack { by: Relative::of(2e-8) },
        LandingNote::EdgesDropped { asked: 4, dropped: vec![a_name(1)] },
        LandingNote::KeptAsItCame { why: RefusalReason::BrokenSolid },
        LandingNote::RanOut { over: Relative::of(0.5) },
        LandingNote::InnerRoundingSharp { edges: 1 },
        LandingNote::KeptOnSurface { contours: 1 },
        LandingNote::CutLeftOpen { ends: 2 },
        LandingNote::LeftOpen { sides: 2 },
    ];
    let mut keys = BTreeSet::new();
    for note in &notes {
        let phrase = note.phrase();
        let text = key_text(&phrase).expect("a landing note is said from the built-in catalogue");
        assert!(is_kernel_key(text), "{text} is not a kebab-case kernel key");
        assert!(keys.insert(text), "{text} is said for two notes");
        assert_eq!(note.tone(), Tone::Warning, "{note:?} is not said in yellow");
    }
    let dropped = notes[1].phrase();
    let Some(Arg::Count(asked)) = arg(&dropped, "asked") else { panic!("the edges asked are not a count") };
    let Some(Arg::Count(left)) = arg(&dropped, "dropped") else { panic!("the edges dropped are not a count") };
    assert_eq!(*asked, 4, "{dropped:?}");
    assert_eq!(*left, 1, "{dropped:?}");
    let kept = notes[2].phrase();
    let Some(Arg::Phrase(why)) = arg(&kept, "why") else { panic!("why an import was kept is not a phrase") };
    assert_eq!(key_text(why), Some("kernel-broken-solid"), "{kept:?}");
}

/// A step back of a share, and the whole number of parts it is said in.
struct StepRow {
    share: f64,
    parts: f64,
}

#[test]
fn a_step_back_is_said_as_one_part_in_a_whole_number_that_never_reads_zero() {
    let rows = [
        // the finest step the kernel takes (a fillet of R5 on a 10 mm cube) and the coarsest (a chamfer leg)
        StepRow { share: 2e-8, parts: 50_000_000.0 },
        StepRow { share: 1e-5, parts: 100_000.0 },
        StepRow { share: 3e-7, parts: 3_333_333.0 },
        StepRow { share: 1e-3, parts: 1000.0 },
        StepRow { share: 0.5, parts: 2.0 },
        StepRow { share: 1.0, parts: 1.0 },
        // no step, or one past the whole: said at the bounds, never as zero or an endless number
        StepRow { share: 0.0, parts: 1e12 },
        StepRow { share: 4.0, parts: 1.0 },
    ];
    for row in &rows {
        let phrase = LandingNote::SteppedBack { by: Relative::of(row.share) }.phrase();
        let Some(Arg::Number(parts)) = arg(&phrase, "parts") else {
            panic!("the step of {} is not a number", row.share)
        };
        assert_eq!(parts.precision, Precision::Whole, "the step of {} is not a whole number of parts", row.share);
        assert!((parts.value - row.parts).abs() < 0.5, "the step of {} is said as {}", row.share, parts.value);
        let names: Vec<&str> = phrase.args.iter().map(|a| a.name.as_ref()).collect();
        assert_eq!(names, ["parts"], "the step of {} passes other arguments", row.share);
    }
}

#[test]
fn every_exchange_error_is_said_with_its_own_key() {
    let errors = [
        ExchangeError::FileMissing { path: PathBuf::from("/nowhere/part.step") },
        ExchangeError::NotReadable { format: ExactFormat::Step },
        ExchangeError::NothingInside { format: ExactFormat::Iges },
        ExchangeError::NothingToWrite,
        ExchangeError::BodyNotHeld { body: BodyKey::from_bits(3) },
        ExchangeError::WriteFailed { format: ExactFormat::Step },
        ExchangeError::Stopped,
    ];
    let mut keys = BTreeSet::new();
    for error in &errors {
        let phrase = error.phrase();
        let text = key_text(&phrase).expect("an exchange error is said from the built-in catalogue");
        assert_eq!(text, error.key().as_str(), "the phrase of {error:?} is not under its own key");
        assert!(is_kernel_key(text), "{text} is not a kebab-case kernel key");
        assert!(keys.insert(text), "{text} is said for two errors");
        // the person's own stop is no refusal
        let said_well = match error {
            ExchangeError::Stopped => error.tone() == Tone::Info,
            ExchangeError::FileMissing { .. }
            | ExchangeError::NotReadable { .. }
            | ExchangeError::NothingInside { .. }
            | ExchangeError::NothingToWrite
            | ExchangeError::BodyNotHeld { .. }
            | ExchangeError::WriteFailed { .. } => matches!(error.tone(), Tone::Refusal | Tone::Error),
        };
        assert!(said_well, "{error:?} is said as {:?}", error.tone());
    }
    let missing = errors[0].phrase();
    let Some(Arg::Text(path)) = arg(&missing, "path") else { panic!("the missing path is not the person's text") };
    assert_eq!(path, "/nowhere/part.step", "{missing:?}");
}

/// THE EDGES A REFUSAL NAMES, over every reason: the samples name edges 5 to 10 - the three edges of a fillet past its
/// faces, the edge of a chamfer too big and the two of a blend not built - and no other reason names any.
#[test]
fn the_edges_a_refusal_names_are_the_edges_of_its_blend_and_no_other_reason_names_one() {
    let mut named = Vec::new();
    let mut faults = Vec::new();
    for reason in every_reason() {
        let edges = reason.edges();
        let of_blend = matches!(
            reason,
            RefusalReason::FilletRadiusTooBig { .. }
                | RefusalReason::ChamferTooBig { .. }
                | RefusalReason::BlendNotBuilt { .. }
        );
        if !edges.is_empty() && !of_blend {
            faults.push(format!("{:?} named {} edges", reason.key(), edges.len()));
        }
        if edges.is_empty() && of_blend {
            faults.push(format!("{:?} named no edge", reason.key()));
        }
        named.extend(edges);
    }
    let wanted: Vec<NameId> = (5..=10).map(a_name).collect();
    if named != wanted {
        faults.push(format!("named {named:?}, not edges 5 to 10"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
