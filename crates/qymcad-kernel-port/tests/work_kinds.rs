//! Every work names its own operation kind, every kind of a build has a work, every kind has its own name for the
//! person, and the source a work reads agrees with what it is asked to make.

use std::collections::BTreeSet;
use std::sync::Arc;

use qymcad_curve2::wire::{ProfileWire, encode_curves};
use qymcad_curve2::{Curve, Segment2};
use qymcad_kernel_port::{
    BlockSize, BodyKey, BodyOperation, BooleanAsk, ChamferAsk, ChamferSize, Combine, Continuity, Crossing, DraftAsk,
    EdgeChoice, FaceName, FaceRole, FaceSet, FacesOn, FeatureCopy, FeaturePatternAsk, FilletAsk, FilletRadius, Hand,
    HelicalAsk, HelixKind, HelixPitch, HelixRun, HoleAsk, HoleDepth, HoleSite, HoleTool, ImportAsk, Intent, Joining,
    LoftAsk, LoftResult, LoftWalls, MeshAsk, MirrorAsk, MirrorKeeps, MirrorOf, MoveAsk, MovedNames, NameBook, NameId,
    NameSource, NoNames, NodeKey, OffsetAsk, OpKind, PatchAsk, PatternAsk, PiecesTaken, PlacedWire, PlateJoin,
    PrimitiveAsk, PrimitiveShape, PrismAsk, PrismReach, Profiles, PushAsk, Recess, RecogniseAsk, RefusalReason,
    ReplaceAsk, RevolveAsk, RevolveTurn, RoleRecipe, RoleSources, ShapeBytes, ShellAsk, ShellSide, SiteName,
    SolidIndex, SourceUse, SplitAsk, SplitFacesAsk, StitchAsk, SweepAsk, SweepPath, TakeSolidAsk, ThickenAsk, ToolEnds,
    ToolSpan, TrimAsk, UpToWay, Way, Work,
};
use qymcad_math::{Angle, AxisLine, Frame3, Length, Placement, Plane, Point2, Point3, Relative, Unit3};
use qymcad_mesh::Mesh;
use qymcad_phrase::MessageKey;

/// A face name to fill the asks.
fn a_name(index: u32) -> NameId {
    NameId::of_face(&FaceName::whole(NodeKey::from_bits(3), FaceRole::Wall, NameSource::Index { index }))
}

/// A 10 x 10 square as a profile wire.
fn square() -> ProfileWire {
    let corner = |x: f64, y: f64| Point2 { x, y };
    let side = |from: Point2, to: Point2| Curve::Line(Segment2 { from, to });
    let a = corner(0.0, 0.0);
    let b = corner(10.0, 0.0);
    let c = corner(10.0, 10.0);
    let d = corner(0.0, 10.0);
    encode_curves(&[side(a, b), side(b, c), side(c, d), side(d, a)])
}

/// The square on the world XY plane.
fn on_table() -> PlacedWire {
    PlacedWire { plane: Frame3::WORLD, wire: square() }
}

/// The square as the one region of a profile operation.
fn profiles() -> Profiles {
    Profiles { plane: Frame3::WORLD, regions: vec![square()] }
}

/// The plane z = 5.
fn mid_plane() -> Plane {
    Plane { origin: Point3 { x: 0.0, y: 0.0, z: 5.0 }, normal: Unit3::Z }
}

/// An empty mesh: the kinds do not read it.
fn a_mesh() -> Arc<Mesh> {
    Arc::new(Mesh::default())
}

/// A work of every variant, with the source use each must report.
struct Sample {
    work: Work,
    source: SourceUse,
}

/// A fillet of `edges` of 2.
fn a_fillet(edges: EdgeChoice) -> Work {
    Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges,
        radius: FilletRadius::Constant { radius: Length::mm(2.0) },
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    })
}

#[expect(clippy::too_many_lines, reason = "one sample of every kind of work, a table read top to bottom")]
fn samples() -> Vec<Sample> {
    let edges = EdgeChoice::Named { edges: vec![a_name(1), a_name(2)] };
    let tool = BodyKey::from_bits(90);
    let reads = |work: Work| Sample { work, source: SourceUse::Reads };
    let makes = |work: Work| Sample { work, source: SourceUse::None };
    vec![
        reads(Work::Prism(PrismAsk {
            profiles: profiles(),
            reach: PrismReach::Span(ToolSpan { start: Length::mm(0.0), length: Length::mm(5.0), ends: ToolEnds::Kept }),
            combine: Combine::Cut,
        })),
        reads(Work::Revolve(RevolveAsk {
            profiles: profiles(),
            axis: AxisLine { origin: Point3::ORIGIN, direction: Unit3::Y },
            turn: RevolveTurn { angle: Angle::degrees(90.0), way: Way::Forward },
            combine: Combine::Add,
        })),
        makes(Work::Sweep(SweepAsk {
            profiles: profiles(),
            path: SweepPath::Sketch { path: on_table() },
            combine: Combine::NewBody,
        })),
        makes(Work::Loft(LoftAsk {
            sections: vec![on_table(), on_table()],
            walls: LoftWalls::Ruled,
            result: LoftResult::Surface,
            path: None,
        })),
        makes(Work::Primitive(PrimitiveAsk {
            shape: PrimitiveShape::Block {
                size: BlockSize { x: Length::mm(10.0), y: Length::mm(20.0), z: Length::mm(30.0) },
            },
            placement: Placement::IDENTITY,
            combine: Combine::NewBody,
        })),
        reads(a_fillet(edges.clone())),
        reads(a_chamfer(edges)),
        reads(Work::Hole(HoleAsk {
            tool: HoleTool {
                diameter: Length::mm(6.0),
                depth: HoleDepth::ThroughAll,
                recess: Recess::Counterbore { diameter: Length::mm(10.0), depth: Length::mm(4.0) },
            },
            sites: vec![HoleSite { frame: Frame3::WORLD, name: SiteName::OnFace }],
        })),
        reads(Work::Helical(HelicalAsk {
            axis: AxisLine { origin: Point3::ORIGIN, direction: Unit3::Z },
            radius: Length::mm(5.0),
            profile: square(),
            pitch: HelixPitch { lead: Length::mm(1.0), starts: 1, hand: Hand::Right },
            run: HelixRun { length: Length::mm(20.0), lead_in: Length::mm(0.0), lead_out: Length::mm(1.0) },
            kind: HelixKind::Groove,
            crest_relief: Length::mm(0.0),
        })),
        reads(Work::Shell(ShellAsk {
            reach: qymcad_kernel_port::ChainReach::Asked,
            thickness: Length::mm(1.0),
            side: ShellSide::Inward,
            open: vec![a_name(3)],
        })),
        reads(Work::Thicken(ThickenAsk { face: a_name(4), thickness: Length::mm(2.0), join: PlateJoin::Apart })),
        reads(Work::Draft(DraftAsk {
            faces: vec![a_name(5)],
            angle: Angle::degrees(3.0),
            pull: Unit3::Z,
            neutral: mid_plane(),
        })),
        reads(Work::PushFace(PushAsk { face: a_name(6), distance: Length::mm(-2.0) })),
        reads(Work::RemoveFaces(FaceSet { faces: vec![a_name(7)] })),
        reads(Work::SplitFaces(SplitFacesAsk { plane: mid_plane() })),
        reads(Work::SplitBody(SplitAsk { plane: mid_plane() })),
        reads(Work::Pattern(PatternAsk {
            joins: qymcad_kernel_port::PatternJoins::United,
            copies: vec![Placement::IDENTITY, Placement::IDENTITY],
        })),
        reads(Work::FeaturePattern(FeaturePatternAsk {
            features: vec![FeatureCopy { before: Some(tool), after: tool }],
            copies: vec![Placement::IDENTITY, Placement::IDENTITY],
        })),
        reads(Work::Mirror(MirrorAsk {
            plane: mid_plane(),
            of: MirrorOf::Body { keeps: MirrorKeeps::Both },
            with: vec![],
        })),
        reads(Work::Move(MoveAsk { by: Placement::IDENTITY, names: MovedNames::Kept, with: vec![] })),
        reads(Work::Trim(TrimAsk { tool, keep: Point3::ORIGIN })),
        reads(Work::CopyFaces(FaceSet { faces: vec![a_name(8)] })),
        reads(Work::OffsetFaces(OffsetAsk { faces: vec![a_name(9)], distance: Length::mm(1.0) })),
        reads(Work::Patch(PatchAsk { edges: vec![a_name(10)], continuity: Continuity::Tangent })),
        reads(Work::ReplaceFaces(ReplaceAsk { faces: vec![a_name(11)], surface: tool })),
        makes(Work::Stitch(StitchAsk { sheets: vec![tool, BodyKey::from_bits(91)], gap: Length::mm(0.01) })),
        reads(Work::Boolean(BooleanAsk { tool, joining: Joining::Intersect, carry: Placement::IDENTITY })),
        reads(Work::TakeSolid(TakeSolidAsk { solid: SolidIndex { index: 1 }, pieces: PiecesTaken::AsCarried })),
        makes(Work::FromMesh(MeshAsk { mesh: a_mesh() })),
        makes(Work::Recognise(RecogniseAsk {
            mesh: a_mesh(),
            tolerance: Relative::of(1.0),
            sharp: Angle::degrees(30.0),
            within: Length::mm(0.0),
        })),
        makes(Work::LandImport(ImportAsk { shape: ShapeBytes::new(Vec::new()), scale: Relative::of(1.0) })),
    ]
}

/// The place of a work in the enum. Exhaustive, so a new work does not compile here until it has a sample above.
fn place(work: &Work) -> usize {
    match work {
        Work::Prism(_) => 0,
        Work::Revolve(_) => 1,
        Work::Sweep(_) => 2,
        Work::Loft(_) => 3,
        Work::Primitive(_) => 4,
        Work::Fillet(_) => 5,
        Work::Chamfer(_) => 6,
        Work::Hole(_) => 7,
        Work::Helical(_) => 8,
        Work::Shell(_) => 9,
        Work::Thicken(_) => 10,
        Work::Draft(_) => 11,
        Work::PushFace(_) => 12,
        Work::RemoveFaces(_) => 13,
        Work::SplitFaces(_) => 14,
        Work::SplitBody(_) => 15,
        Work::Pattern(_) => 16,
        Work::FeaturePattern(_) => 17,
        Work::Mirror(_) => 18,
        Work::Move(_) => 19,
        Work::Trim(_) => 20,
        Work::CopyFaces(_) => 21,
        Work::OffsetFaces(_) => 22,
        Work::Patch(_) => 23,
        Work::ReplaceFaces(_) => 24,
        Work::Stitch(_) => 25,
        Work::Boolean(_) => 26,
        Work::TakeSolid(_) => 27,
        Work::FromMesh(_) => 28,
        Work::Recognise(_) => 29,
        Work::LandImport(_) => 30,
    }
}

/// The text of the name of a kind; `None` for a plugin's key.
fn name_text(kind: OpKind) -> Option<&'static str> {
    match kind.name().key {
        MessageKey::Builtin(key) => Some(key.as_str()),
        MessageKey::Plugin(_) => None,
    }
}

#[test]
fn every_work_variant_names_its_own_build_kind() {
    let works = samples();
    let places: BTreeSet<usize> = works.iter().map(|s| place(&s.work)).collect();
    assert_eq!(places.len(), works.len(), "two samples stand for one work");
    assert_eq!(places, (0..works.len()).collect(), "a work has no sample");

    let kinds: Vec<OpKind> = works.iter().map(|s| s.work.kind()).collect();
    let distinct: BTreeSet<OpKind> = kinds.iter().copied().collect();
    assert_eq!(distinct.len(), kinds.len(), "two works are told under one kind: {kinds:?}");
    assert_eq!(kinds, OpKind::BUILDS, "the build kinds are not one per work, in the order of the works");
}

#[test]
fn every_operation_kind_has_its_own_name() {
    let others = [
        OpKind::Ask,
        OpKind::Tessellate,
        OpKind::SaveBodies,
        OpKind::LoadBodies,
        OpKind::ProcessStart,
        OpKind::ExchangeRead,
        OpKind::ExchangeWrite,
    ];
    let mut names = BTreeSet::new();
    for kind in OpKind::BUILDS.iter().chain(others.iter()) {
        let text = name_text(*kind).expect("an operation is named from the built-in catalogue");
        assert!(text.starts_with("kernel-op-"), "{kind:?} is named {text}");
        assert!(names.insert(text), "{text} names two kinds");
    }
}

#[test]
fn the_source_of_an_operation_agrees_with_its_work() {
    let book = NameBook::new(Arc::new(NoNames));
    let roles = RoleRecipe { node: NodeKey::from_bits(1), book, sources: RoleSources::NodeOnly };
    let held = BodyKey::from_bits(5);
    for sample in samples() {
        assert_eq!(sample.work.source(), sample.source, "{:?} reads its source otherwise", sample.work.kind());
        let with = |source: Option<BodyKey>| BodyOperation {
            body: BodyKey::from_bits(6),
            source,
            work: sample.work.clone(),
            roles: roles.clone(),
            intent: Intent::ChangesFaces,
        };
        let given = with(Some(held)).source_check();
        let none = with(None).source_check();
        if sample.source == SourceUse::Reads {
            assert_eq!(given, Ok(()), "{:?} refused the body it reads", sample.work.kind());
            assert_eq!(none, Err(RefusalReason::NeedsSourceBody), "{:?} ran with no body", sample.work.kind());
        } else {
            assert_eq!(given, Err(RefusalReason::SourceUnused), "{:?} ignored a source", sample.work.kind());
            assert_eq!(none, Ok(()), "{:?} wanted a source for a new body", sample.work.kind());
        }
    }
}

#[test]
fn a_new_body_reads_no_source_and_a_boolean_reads_one() {
    let prism = |combine: Combine| {
        Work::Prism(PrismAsk { profiles: profiles(), reach: PrismReach::ThroughAll { way: Way::BothWays }, combine })
    };
    assert_eq!(prism(Combine::NewBody).source(), SourceUse::None, "a new body read a source");
    for combine in [Combine::Add, Combine::Cut, Combine::Intersect] {
        assert_eq!(prism(combine).source(), SourceUse::Reads, "{combine:?} read no source");
        assert!(combine.joining().is_some(), "{combine:?} has no boolean");
    }
    assert_eq!(Combine::NewBody.joining(), None, "a new body has a boolean");
    let faces = FacesOn { body: BodyKey::from_bits(5), faces: vec![a_name(1)] };
    let up_to = PrismReach::UpToFace {
        start: Length::mm(0.0),
        faces,
        carry: Placement::IDENTITY,
        way: UpToWay::Toward,
        crossing: Crossing::First,
    };
    let reaching = Work::Prism(PrismAsk { profiles: profiles(), reach: up_to, combine: Combine::Add });
    assert_eq!(reaching.kind(), OpKind::Prism, "a prism up to a face is told as another operation");
}

/// A chamfer of one leg 1 of `edges`.
fn a_chamfer(edges: EdgeChoice) -> Work {
    Work::Chamfer(ChamferAsk {
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges,
        size: ChamferSize::Equal { leg: Length::mm(1.0) },
        sets: Vec::new(),
        turned: Vec::new(),
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::ChamferCorner::Flat,
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
    })
}
