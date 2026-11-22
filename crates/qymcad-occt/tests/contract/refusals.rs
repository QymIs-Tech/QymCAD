//! EVERY REFUSAL REASON REACHABLE: a table of minimal inputs, one per reason, each refused with its own reason and
//! never with no reason at all. The reasons no minimal input of a sound kernel reaches are listed with why, and the two
//! lists together hold every reason of the port.

use std::collections::BTreeSet;
use std::f64::consts::TAU;
use std::sync::Arc;

use qymcad_curve2::wire::encode_curves;
use qymcad_curve2::{Curve, Segment2};
use qymcad_kernel_port::{
    BodyKey, BooleanAsk, ChamferAsk, ChamferSize, Combine, Continuity, EdgeChoice, FaceOn, FaceSet, FilletAsk,
    FilletRadius, Hand, HelicalAsk, HelixKind, HelixPitch, HelixRun, HoleAsk, HoleDepth, HoleSite, HoleTool, ImportAsk,
    Intent, Joining, Junction, KernelRefusal, Landed, LoftAsk, LoftResult, LoftWalls, NameId, OffsetAsk, PatchAsk,
    PieceCount, PiecesTaken, PlacedWire, PrimitiveAsk, PrimitiveShape, PrismAsk, PrismReach, Recess, RecogniseAsk,
    ReferenceFace, RevolveAsk, RevolveTurn, ShapeBytes, ShellAsk, ShellSide, SiteName, SolidIndex, SplitAsk,
    SplitFacesAsk, StitchAsk, SweepAsk, SweepPath, TakeSolidAsk, ToolEnds, ToolSpan, TrimAsk, Way, Work,
};
use qymcad_math::{Angle, AxisLine, Frame3, Length, Placement, Point2, Point3, Relative, Span2, Unit3, Vec3};
use qymcad_mesh::Mesh;

use super::cross_shapes::fillet;
use super::fixture::{Ask, Asked, Kernel, Lands, block_work, level, on_table, rectangle};
use super::reasons::{ALL, tag};

/// The block of 10 at the origin.
const BLOCK: u64 = 1;
/// The body a row lands.
const OUT: u64 = 10;
/// The block with its top front edge bevelled 3: two edges of 135 deg beside the bevel.
const OBTUSE: u64 = 2;

/// One row: the reason and the minimal input that reaches it.
struct Row {
    /// The tag of the reason.
    reason: &'static str,
    /// The input.
    run: fn(&mut Kernel) -> Result<Landed, KernelRefusal>,
}

/// A name no body carries.
fn stale() -> NameId {
    NameId::from_bits(0x5eed_5eed_5eed_5eed)
}

/// A block of 10 at the origin as body 1.
fn with_block(k: &mut Kernel) {
    k.block(BLOCK, 10.0, Point3 { x: 0.0, y: 0.0, z: 0.0 });
}

/// How deep a groove reaches in and how long it runs.
#[derive(Clone, Copy)]
struct GrooveSize {
    depth: f64,
    length: f64,
}

/// A helical groove in a cylinder of radius 5 with `starts`, a profile reaching `size.depth` in, running
/// `size.length`.
fn groove(starts: u32, size: GrooveSize) -> Work {
    let GrooveSize { depth, length } = size;
    Work::Helical(HelicalAsk {
        axis: AxisLine { origin: Point3 { x: 0.0, y: 0.0, z: 0.0 }, direction: Unit3::Z },
        radius: Length::mm(5.0),
        profile: encode_curves(&[
            Curve::Line(Segment2 { from: Point2 { x: -0.4, y: -depth }, to: Point2 { x: 0.4, y: -depth } }),
            Curve::Line(Segment2 { from: Point2 { x: 0.4, y: -depth }, to: Point2 { x: 0.0, y: 0.2 } }),
            Curve::Line(Segment2 { from: Point2 { x: 0.0, y: 0.2 }, to: Point2 { x: -0.4, y: -depth } }),
        ]),
        pitch: HelixPitch { lead: Length::mm(2.0), starts, hand: Hand::Right },
        run: HelixRun { length: Length::mm(length), lead_in: Length::mm(0.0), lead_out: Length::mm(0.0) },
        kind: HelixKind::Groove,
        crest_relief: Length::mm(0.0),
    })
}

/// A revolve of `profile` about `axis`.
pub(crate) fn revolve(profile: qymcad_curve2::wire::ProfileWire, axis: AxisLine) -> Work {
    Work::Revolve(RevolveAsk {
        profiles: on_table(profile),
        axis,
        turn: RevolveTurn { angle: Angle::radians(TAU), way: Way::Forward },
        combine: Combine::NewBody,
    })
}

/// Every row.
#[expect(clippy::too_many_lines, reason = "one row per reason: the table is one list")]
fn rows() -> Vec<Row> {
    vec![
        Row { reason: "NeedsSourceBody", run: |k| k.apply(Ask::new_body(OUT, fillet(EdgeChoice::Every, 1.0))) },
        Row {
            reason: "SourceUnused",
            run: |k| {
                with_block(k);
                k.apply(Ask::on(
                    Lands { body: OUT, from: BLOCK },
                    block_work(5.0, Point3::ORIGIN, Combine::NewBody),
                    Intent::AddsVolume,
                ))
            },
        },
        Row {
            reason: "BodyNotHeld",
            run: |k| {
                k.apply(Ask::on(Lands { body: OUT, from: 99 }, fillet(EdgeChoice::Every, 1.0), Intent::ChangesFaces))
            },
        },
        Row {
            reason: "NeedsSolid",
            run: |k| {
                with_block(k);
                let top = k.face(BLOCK, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 5.0, y: 5.0, z: 10.0 });
                k.apply(Ask::on(
                    Lands { body: 3, from: BLOCK },
                    Work::CopyFaces(FaceSet { faces: vec![top] }),
                    Intent::ChangesFaces,
                ))?;
                let work =
                    Work::Shell(ShellAsk { thickness: Length::mm(1.0), side: ShellSide::Inward, open: vec![top] });
                k.apply(Ask::on(Lands { body: OUT, from: 3 }, work, Intent::ChangesFaces))
            },
        },
        Row {
            reason: "NotAboveZero",
            run: |k| k.apply(Ask::new_body(OUT, block_work(0.0, Point3::ORIGIN, Combine::NewBody))),
        },
        Row {
            reason: "NothingNamed",
            run: |k| {
                with_block(k);
                let work = Work::Shell(ShellAsk { thickness: Length::mm(1.0), side: ShellSide::Inward, open: vec![] });
                k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::RemovesVolumeInside))
            },
        },
        Row {
            reason: "EdgesNotFound",
            run: |k| {
                with_block(k);
                k.apply(Ask::on(
                    Lands { body: OUT, from: BLOCK },
                    fillet(EdgeChoice::Named { edges: vec![stale()] }, 1.0),
                    Intent::ChangesFaces,
                ))
            },
        },
        Row {
            reason: "FacesNotFound",
            run: |k| {
                with_block(k);
                let work =
                    Work::Shell(ShellAsk { thickness: Length::mm(1.0), side: ShellSide::Inward, open: vec![stale()] });
                k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::RemovesVolumeInside))
            },
        },
        Row {
            reason: "PathEdgesLost",
            run: |k| {
                with_block(k);
                let path = SweepPath::Edges { body: BodyKey::from_bits(BLOCK), edges: vec![stale()] };
                let profiles =
                    on_table(rectangle(Span2 { min: Point2 { x: -1.0, y: -1.0 }, max: Point2 { x: 1.0, y: 1.0 } }));
                k.apply(Ask::new_body(OUT, Work::Sweep(SweepAsk { profiles, path, combine: Combine::NewBody })))
            },
        },
        Row {
            reason: "PathEdgesApart",
            run: |k| {
                with_block(k);
                let edges = vec![
                    k.edge(BLOCK, Point3 { x: 0.0, y: 5.0, z: 10.0 }),
                    k.edge(BLOCK, Point3 { x: 10.0, y: 5.0, z: 0.0 }),
                ];
                let path = SweepPath::Edges { body: BodyKey::from_bits(BLOCK), edges };
                let profiles =
                    on_table(rectangle(Span2 { min: Point2 { x: -1.0, y: -1.0 }, max: Point2 { x: 1.0, y: 1.0 } }));
                k.apply(Ask::new_body(OUT, Work::Sweep(SweepAsk { profiles, path, combine: Combine::NewBody })))
            },
        },
        Row {
            reason: "AllEdgesSmooth",
            run: |k| {
                with_block(k);
                let edge = k.edge(BLOCK, Point3 { x: 10.0, y: 5.0, z: 10.0 });
                k.apply(Ask::on(
                    Lands { body: 3, from: BLOCK },
                    fillet(EdgeChoice::Named { edges: vec![edge] }, 1.0),
                    Intent::ChangesFaces,
                ))?;
                let smooth: Vec<NameId> =
                    k.edges(3).into_iter().filter(|e| e.junction == Junction::Smooth).map(|e| e.edge.name).collect();
                k.apply(Ask::on(
                    Lands { body: OUT, from: 3 },
                    fillet(EdgeChoice::Named { edges: smooth }, 0.5),
                    Intent::ChangesFaces,
                ))
            },
        },
        Row {
            reason: "FilletRadiusTooBig",
            run: |k| {
                with_block(k);
                let edge = k.edge(BLOCK, Point3 { x: 10.0, y: 5.0, z: 10.0 });
                k.apply(Ask::on(
                    Lands { body: OUT, from: BLOCK },
                    fillet(EdgeChoice::Named { edges: vec![edge] }, 20.0),
                    Intent::ChangesFaces,
                ))
            },
        },
        Row {
            reason: "CornerSetbackNotBuilt",
            run: |k| {
                with_block(k);
                let corner = [
                    Point3 { x: 5.0, y: 0.0, z: 0.0 },
                    Point3 { x: 0.0, y: 5.0, z: 0.0 },
                    Point3 { x: 0.0, y: 0.0, z: 5.0 },
                ];
                let edges = corner.iter().map(|at| k.edge(BLOCK, *at)).collect();
                let work = Work::Fillet(FilletAsk {
                    edges: EdgeChoice::Named { edges },
                    radius: FilletRadius::Constant { radius: Length::mm(3.0) },
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::FilletCorner::Setback { distance: Length::mm(2.0) },
                    section: qymcad_kernel_port::FilletSection::Circular,
                });
                k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::ChangesFaces))
            },
        },
        Row {
            reason: "ChamferTooBig",
            run: |k| {
                with_block(k);
                let edge = k.edge(BLOCK, Point3 { x: 10.0, y: 5.0, z: 10.0 });
                let work = Work::Chamfer(ChamferAsk {
                    edges: EdgeChoice::Named { edges: vec![edge] },
                    size: ChamferSize::Equal { leg: Length::mm(20.0) },
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::ChamferCorner::Flat,
                });
                k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::ChangesFaces))
            },
        },
        Row {
            reason: "ChordFacesTangent",
            run: |k| {
                // where two cylinders of one radius cross, their faces meet tangent at the ends of each edge
                let at = super::fixture::tee(k, super::fixture::TeeAt { upright: BLOCK, tee: OBTUSE });
                let edge = k.edge(OBTUSE, at);
                let work = Work::Fillet(FilletAsk {
                    edges: EdgeChoice::Named { edges: vec![edge] },
                    radius: FilletRadius::Chord { width: Length::mm(2.0) },
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::FilletCorner::Ball,
                    section: qymcad_kernel_port::FilletSection::Circular,
                });
                k.apply(Ask::on(Lands { body: OUT, from: OBTUSE }, work, Intent::ChangesFaces))
            },
        },
        Row {
            reason: "ChamferMitreNotBuilt",
            run: |k| {
                // the inner corner of an L: two top edges meeting going in, whose bevels carried past it reach into
                // the other arm
                let el = super::fixture::block_at(Vec3 { x: 20.0, y: 20.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody);
                k.apply(Ask::new_body(BLOCK, el)).expect("the block of the L");
                let quarter = super::fixture::block_at(
                    Vec3 { x: 10.0, y: 10.0, z: 10.0 },
                    Point3 { x: 10.0, y: 10.0, z: 0.0 },
                    Combine::Cut,
                );
                k.apply(Ask::on(Lands { body: OBTUSE, from: BLOCK }, quarter, Intent::RemovesVolumeInside))
                    .expect("the L");
                let inner = [Point3 { x: 15.0, y: 10.0, z: 10.0 }, Point3 { x: 10.0, y: 15.0, z: 10.0 }];
                let work = Work::Chamfer(ChamferAsk {
                    edges: EdgeChoice::Named { edges: inner.iter().map(|at| k.edge(OBTUSE, *at)).collect() },
                    size: ChamferSize::Equal { leg: Length::mm(1.0) },
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::ChamferCorner::Mitre,
                });
                k.apply(Ask::on(Lands { body: OUT, from: OBTUSE }, work, Intent::ChangesFaces))
            },
        },
        Row {
            reason: "ChamferReferenceApart",
            run: |k| {
                // the bottom of the block borders none of the edges of its top
                with_block(k);
                let edge = k.edge(BLOCK, Point3 { x: 5.0, y: 0.0, z: 10.0 });
                let bottom = k.face(BLOCK, Vec3 { x: 0.0, y: 0.0, z: -1.0 }, Point3 { x: 5.0, y: 5.0, z: 0.0 });
                let work = Work::Chamfer(ChamferAsk {
                    edges: EdgeChoice::Named { edges: vec![edge] },
                    size: ChamferSize::TwoLegs {
                        first: Length::mm(1.0),
                        second: Length::mm(3.0),
                        from: ReferenceFace::Face { face: bottom },
                    },
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::ChamferCorner::Flat,
                });
                k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::ChangesFaces))
            },
        },
        Row {
            reason: "ChamferAngleOpen",
            run: |k| {
                // the top front edge bevelled 3 leaves an edge of 135 deg between the bevel and the top, whose faces
                // stand 45 deg apart: a bevel at 50 deg from either runs off into the air
                with_block(k);
                let edge = k.edge(BLOCK, Point3 { x: 5.0, y: 0.0, z: 10.0 });
                let first = Work::Chamfer(ChamferAsk {
                    edges: EdgeChoice::Named { edges: vec![edge] },
                    size: ChamferSize::Equal { leg: Length::mm(3.0) },
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::ChamferCorner::Flat,
                });
                k.apply(Ask::on(Lands { body: OBTUSE, from: BLOCK }, first, Intent::ChangesFaces))
                    .expect("the first bevel");
                let obtuse = k.edge(OBTUSE, Point3 { x: 5.0, y: 3.0, z: 10.0 });
                let work = Work::Chamfer(ChamferAsk {
                    edges: EdgeChoice::Named { edges: vec![obtuse] },
                    size: ChamferSize::LegAndAngle {
                        leg: Length::mm(1.0),
                        angle: Angle::degrees(50.0),
                        from: ReferenceFace::FirstSide,
                    },
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::ChamferCorner::Flat,
                });
                k.apply(Ask::on(Lands { body: OUT, from: OBTUSE }, work, Intent::ChangesFaces))
            },
        },
        Row {
            reason: "BlendNotBuilt",
            run: |k| {
                // round faces are not measured before the build: the kernel tells
                k.cylinder(BLOCK);
                k.apply(Ask::on(
                    Lands { body: OUT, from: BLOCK },
                    fillet(EdgeChoice::Every, 20.0),
                    Intent::ChangesFaces,
                ))
            },
        },
        Row {
            reason: "ShellThicknessOverRound",
            run: |k| {
                k.cylinder(2);
                let top = k.face(2, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 0.0, y: 0.0, z: 10.0 });
                let work =
                    Work::Shell(ShellAsk { thickness: Length::mm(6.0), side: ShellSide::Inward, open: vec![top] });
                k.apply(Ask::on(Lands { body: OUT, from: 2 }, work, Intent::RemovesVolumeInside))
            },
        },
        Row {
            reason: "RemovedNoFace",
            run: |k| {
                with_block(k);
                let top = k.face(BLOCK, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 5.0, y: 5.0, z: 10.0 });
                k.apply(Ask::on(
                    Lands { body: OUT, from: BLOCK },
                    Work::RemoveFaces(FaceSet { faces: vec![top] }),
                    Intent::ChangesFaces,
                ))
            },
        },
        Row {
            reason: "SplitPieceCount",
            run: |k| {
                with_block(k);
                let intent = Intent::SplitsInto { pieces: PieceCount::of(3) };
                k.apply(Ask::on(
                    Lands { body: OUT, from: BLOCK },
                    Work::SplitBody(SplitAsk { plane: level(5.0) }),
                    intent,
                ))
            },
        },
        Row {
            reason: "PlaneCrossesNoFace",
            run: |k| {
                with_block(k);
                k.apply(Ask::on(
                    Lands { body: OUT, from: BLOCK },
                    Work::SplitFaces(SplitFacesAsk { plane: level(50.0) }),
                    Intent::ChangesFaces,
                ))
            },
        },
        Row {
            reason: "SolidMissing",
            run: |k| {
                with_block(k);
                let work =
                    Work::TakeSolid(TakeSolidAsk { solid: SolidIndex { index: 5 }, pieces: PiecesTaken::AsCarried });
                k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::ChangesFaces))
            },
        },
        Row {
            reason: "TrimDividesNothing",
            run: |k| {
                with_block(k);
                k.block(3, 10.0, Point3 { x: 50.0, y: 0.0, z: 0.0 });
                let wall = k.face(3, Vec3 { x: -1.0, y: 0.0, z: 0.0 }, Point3 { x: 50.0, y: 5.0, z: 5.0 });
                k.apply(Ask::on(
                    Lands { body: 4, from: 3 },
                    Work::CopyFaces(FaceSet { faces: vec![wall] }),
                    Intent::ChangesFaces,
                ))?;
                let work = Work::Trim(TrimAsk { tool: BodyKey::from_bits(4), keep: Point3 { x: 2.0, y: 5.0, z: 5.0 } });
                k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::ChangesFaces))
            },
        },
        Row {
            reason: "OffsetPastRadius",
            run: |k| {
                k.cylinder(2);
                let side =
                    k.faces(2).into_iter().find(|f| f.normal.get().z.abs() < 0.5).map(|f| f.name).expect("a side");
                let work = Work::OffsetFaces(OffsetAsk { faces: vec![side], distance: Length::mm(-6.0) });
                k.apply(Ask::on(Lands { body: OUT, from: 2 }, work, Intent::ChangesFaces))
            },
        },
        Row {
            reason: "StitchNothingJoined",
            run: |k| {
                with_block(k);
                let top = k.face(BLOCK, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 5.0, y: 5.0, z: 10.0 });
                let bottom = k.face(BLOCK, Vec3 { x: 0.0, y: 0.0, z: -1.0 }, Point3 { x: 5.0, y: 5.0, z: 0.0 });
                k.apply(Ask::on(
                    Lands { body: 3, from: BLOCK },
                    Work::CopyFaces(FaceSet { faces: vec![top] }),
                    Intent::ChangesFaces,
                ))?;
                k.apply(Ask::on(
                    Lands { body: 4, from: BLOCK },
                    Work::CopyFaces(FaceSet { faces: vec![bottom] }),
                    Intent::ChangesFaces,
                ))?;
                let sheets = vec![BodyKey::from_bits(3), BodyKey::from_bits(4)];
                let work = Work::Stitch(StitchAsk { sheets, gap: Length::mm(1e-3) });
                k.apply(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(OUT, work) })
            },
        },
        Row {
            reason: "PatchBoundaryOpen",
            run: |k| {
                with_block(k);
                let edges = vec![k.edge(BLOCK, Point3 { x: 10.0, y: 5.0, z: 10.0 })];
                let work = Work::Patch(PatchAsk { edges, continuity: Continuity::Position });
                k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::ChangesFaces))
            },
        },
        Row {
            reason: "HelixProfilePastAxis",
            run: |k| {
                k.cylinder(2);
                k.apply(Ask::on(
                    Lands { body: OUT, from: 2 },
                    groove(1, GrooveSize { depth: 6.0, length: 6.0 }),
                    Intent::RemovesVolumeInside,
                ))
            },
        },
        Row {
            reason: "TooManyStarts",
            run: |k| {
                k.cylinder(2);
                k.apply(Ask::on(
                    Lands { body: OUT, from: 2 },
                    groove(100_000, GrooveSize { depth: 0.5, length: 6.0 }),
                    Intent::RemovesVolumeInside,
                ))
            },
        },
        Row {
            reason: "RecessNotWider",
            run: |k| {
                with_block(k);
                let work = Work::Hole(HoleAsk {
                    tool: HoleTool {
                        diameter: Length::mm(2.0),
                        depth: HoleDepth::ThroughAll,
                        recess: Recess::Counterbore { diameter: Length::mm(1.0), depth: Length::mm(1.0) },
                    },
                    sites: vec![HoleSite {
                        frame: Frame3 { origin: Point3 { x: 5.0, y: 5.0, z: 10.0 }, x: Unit3::X, y: Unit3::Y },
                        name: SiteName::OnFace,
                    }],
                });
                k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::RemovesVolumeInside))
            },
        },
        Row {
            reason: "TorusThroughItself",
            run: |k| {
                let shape = PrimitiveShape::Torus { ring: Length::mm(3.0), tube: Length::mm(5.0) };
                let work =
                    Work::Primitive(PrimitiveAsk { shape, placement: Placement::IDENTITY, combine: Combine::NewBody });
                k.apply(Ask::new_body(OUT, work))
            },
        },
        Row {
            reason: "NoProfile",
            run: |k| {
                let reach = PrismReach::Span(ToolSpan {
                    start: Length::mm(0.0),
                    length: Length::mm(1.0),
                    ends: ToolEnds::Kept,
                });
                let profiles = qymcad_kernel_port::Profiles { plane: Frame3::WORLD, regions: vec![] };
                k.apply(Ask::new_body(OUT, Work::Prism(PrismAsk { profiles, reach, combine: Combine::NewBody })))
            },
        },
        Row {
            reason: "ProfileNotClosed",
            run: |k| {
                let reach = PrismReach::Span(ToolSpan {
                    start: Length::mm(0.0),
                    length: Length::mm(1.0),
                    ends: ToolEnds::Kept,
                });
                let open = encode_curves(&[
                    Curve::Line(Segment2 { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 10.0, y: 0.0 } }),
                    Curve::Line(Segment2 { from: Point2 { x: 10.0, y: 0.0 }, to: Point2 { x: 10.0, y: 10.0 } }),
                ]);
                k.apply(Ask::new_body(
                    OUT,
                    Work::Prism(PrismAsk { profiles: on_table(open), reach, combine: Combine::NewBody }),
                ))
            },
        },
        Row {
            reason: "ProfileCrossesAxis",
            run: |k| {
                let axis = AxisLine { origin: Point3 { x: 0.0, y: 0.0, z: 0.0 }, direction: Unit3::Y };
                k.apply(Ask::new_body(
                    OUT,
                    revolve(
                        rectangle(Span2 { min: Point2 { x: -1.0, y: 0.0 }, max: Point2 { x: 1.0, y: 10.0 } }),
                        axis,
                    ),
                ))
            },
        },
        Row {
            reason: "AxisAcrossProfilePlane",
            run: |k| {
                let axis = AxisLine { origin: Point3 { x: 0.0, y: 0.0, z: 0.0 }, direction: Unit3::Z };
                k.apply(Ask::new_body(
                    OUT,
                    revolve(rectangle(Span2 { min: Point2 { x: 2.0, y: 0.0 }, max: Point2 { x: 4.0, y: 10.0 } }), axis),
                ))
            },
        },
        Row {
            reason: "LoftNeedsTwoSections",
            run: |k| {
                let sections = vec![PlacedWire {
                    plane: Frame3::WORLD,
                    wire: rectangle(Span2 { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: 1.0, y: 1.0 } }),
                }];
                let result = LoftResult::Solid { combine: Combine::NewBody };
                k.apply(Ask::new_body(OUT, Work::Loft(LoftAsk { sections, walls: LoftWalls::Ruled, result })))
            },
        },
        Row {
            reason: "SectionNotClosed",
            run: |k| {
                let high = Frame3 { origin: Point3 { x: 0.0, y: 0.0, z: 10.0 }, x: Unit3::X, y: Unit3::Y };
                let open = encode_curves(&[
                    Curve::Line(Segment2 { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 1.0, y: 0.0 } }),
                    Curve::Line(Segment2 { from: Point2 { x: 1.0, y: 0.0 }, to: Point2 { x: 1.0, y: 1.0 } }),
                ]);
                let sections = vec![
                    PlacedWire {
                        plane: Frame3::WORLD,
                        wire: rectangle(Span2 { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: 1.0, y: 1.0 } }),
                    },
                    PlacedWire { plane: high, wire: open },
                ];
                let result = LoftResult::Solid { combine: Combine::NewBody };
                k.apply(Ask::new_body(OUT, Work::Loft(LoftAsk { sections, walls: LoftWalls::Ruled, result })))
            },
        },
        Row {
            reason: "PathBroken",
            run: |k| {
                let side = Frame3 { origin: Point3 { x: 0.0, y: 0.0, z: 0.0 }, x: Unit3::X, y: Unit3::Z };
                let broken = encode_curves(&[
                    Curve::Line(Segment2 { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 0.0, y: 5.0 } }),
                    Curve::Line(Segment2 { from: Point2 { x: 3.0, y: 7.0 }, to: Point2 { x: 3.0, y: 10.0 } }),
                ]);
                let path = SweepPath::Sketch { path: PlacedWire { plane: side, wire: broken } };
                let profiles =
                    on_table(rectangle(Span2 { min: Point2 { x: -1.0, y: -1.0 }, max: Point2 { x: 1.0, y: 1.0 } }));
                k.apply(Ask::new_body(OUT, Work::Sweep(SweepAsk { profiles, path, combine: Combine::NewBody })))
            },
        },
        Row {
            reason: "FaceNotAhead",
            run: |k| {
                with_block(k);
                let bottom = k.face(BLOCK, Vec3 { x: 0.0, y: 0.0, z: -1.0 }, Point3 { x: 5.0, y: 5.0, z: 0.0 });
                let face = FaceOn { body: BodyKey::from_bits(BLOCK), face: bottom };
                // the face on the start plane itself: the tool has no length to run on either side
                let reach = PrismReach::UpToFace {
                    start: Length::mm(0.0),
                    face,
                    way: qymcad_kernel_port::UpToWay::Forward,
                    crossing: qymcad_kernel_port::Crossing::First,
                };
                let profiles =
                    on_table(rectangle(Span2 { min: Point2 { x: 2.0, y: 2.0 }, max: Point2 { x: 4.0, y: 4.0 } }));
                k.apply(Ask::on(
                    Lands { body: OUT, from: BLOCK },
                    Work::Prism(PrismAsk { profiles, reach, combine: Combine::Add }),
                    Intent::AddsVolume,
                ))
            },
        },
        Row {
            reason: "NothingRemoved",
            run: |k| {
                with_block(k);
                k.block(3, 10.0, Point3 { x: 50.0, y: 0.0, z: 0.0 });
                let work = Work::Boolean(BooleanAsk { tool: BodyKey::from_bits(3), joining: Joining::Cut });
                k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::RemovesVolumeInside))
            },
        },
        Row {
            reason: "NothingAdded",
            run: |k| {
                with_block(k);
                k.block(3, 2.0, Point3 { x: 4.0, y: 4.0, z: 4.0 });
                let work = Work::Boolean(BooleanAsk { tool: BodyKey::from_bits(3), joining: Joining::Add });
                k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::AddsVolume))
            },
        },
        Row {
            reason: "NothingInCommon",
            run: |k| {
                with_block(k);
                k.block(3, 10.0, Point3 { x: 50.0, y: 0.0, z: 0.0 });
                let work = Work::Boolean(BooleanAsk { tool: BodyKey::from_bits(3), joining: Joining::Intersect });
                k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::KeepsVolumeInside))
            },
        },
        Row {
            reason: "EmptyResult",
            run: |k| {
                with_block(k);
                k.block(3, 30.0, Point3 { x: -10.0, y: -10.0, z: -10.0 });
                let work = Work::Boolean(BooleanAsk { tool: BodyKey::from_bits(3), joining: Joining::Cut });
                k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::RemovesVolumeInside))
            },
        },
        Row {
            reason: "MeshNotRecognised",
            run: |k| {
                let work = Work::Recognise(RecogniseAsk {
                    mesh: Arc::new(Mesh::default()),
                    tolerance: Relative::of(1.0),
                    sharp: Angle::degrees(30.0),
                    within: Length::mm(0.0),
                });
                k.apply(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(OUT, work) })
            },
        },
        Row {
            reason: "ShapeBytesUnreadable",
            run: |k| {
                let shape = ShapeBytes::new(b"not a blob".to_vec());
                let work = Work::LandImport(ImportAsk { shape, scale: Relative::of(1.0) });
                k.apply(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(OUT, work) })
            },
        },
        Row {
            reason: "Stopped",
            run: |k| {
                with_block(k);
                let op = k.operation(Ask::on(
                    Lands { body: OUT, from: BLOCK },
                    fillet(EdgeChoice::Every, 1.0),
                    Intent::ChangesFaces,
                ));
                k.session().apply(&op, &Asked)
            },
        },
    ]
}

/// The reasons no minimal input reaches on a sound kernel, and why each is still in the port.
const NOT_REACHED: &[&str] = &[
    // a sound solid always has edges; an empty shape is refused by the door before a blend sees it
    "BodyHasNoEdges",
    // no input is known on which every edge takes the radius alone and the group refuses it in plain OCCT
    "FilletEdgesOneByOne",
    // OCCT faults the bridge guards against; no minimal input of plain OCCT is known to raise them
    "BlendSeamStuck",
    "BlendPastBody",
    "BlendVolumeWrong",
    "ShellOfMultiShellBody",
    "ShellNotBuilt",
    "ThickenNotBuilt",
    "PlateNotJoined",
    "DraftFailed",
    "DraftFaceCannotTilt",
    "PushCurvedFace",
    "PushNotBuilt",
    // OCCT 7.9.3 hands the body back unchanged where it cannot close it, said as `RemovedNoFace`: the top of a block
    // and the side of a cylinder both came back so
    "RemoveFacesNotClosed",
    "TrimKeepsNothing",
    "MirrorOfHollowBody",
    "SurfaceDoesNotClose",
    "PatchNotBuilt",
    "HelixNotBuilt",
    // a run above zero always spans a stretch with its overrun; a run too short to cut is refused by the intent as
    // removing nothing (measured: 1e-6 mm), and a length of no size as not above zero
    "HelixTooShort",
    "LoftNotBuilt",
    "SweepNotBuilt",
    "SweepProfileLost",
    "BrokenSolid",
    "MeshNotSewn",
    "NotTessellated",
    // a typed request carries the one wire version the kernel reads
    "WireVersion",
    // told by the rebuild's translator from the face or rim as last built, before the kernel is asked
    "HoleWiderThanFace",
    "AugerOuterNotAboveShaft",
    "ThreadNotOfFace",
    "ThreadTooDeep",
    "ThreadLongerThanFace",
    // the kernel failing inside: an exception, a success with nothing returned
    "KernelFault",
    // a pattern of features whose body before and after the feature the kernel sees apart: met only on a body of
    // exact faces recognised from a mesh, a cut of a cube repeated on the recognised cylinder of the cross matrix
    "FeatureChangeNotFound",
    // a repair that leaves a tolerance past the ceiling of a result and past what it was handed: the repairs of the
    // matrix leave 1e-7 to 1e-4, the bodies read from files hold their own already
    "ToleranceOverCeiling",
];

#[test]
fn every_refusal_reason_is_reached_by_its_minimal_input() {
    let mut faults = Vec::new();
    for row in rows() {
        let mut k = Kernel::new();
        match (row.run)(&mut k) {
            Err(refusal) if tag(&refusal.reason) == row.reason => {}
            other => faults.push(format!("{}: {other:?}", row.reason)),
        }
    }
    assert!(faults.is_empty(), "reasons not reached by their input:\n{}", faults.join("\n"));
}

#[test]
fn every_refusal_reason_has_a_row_or_a_word_why_not() {
    let rows: BTreeSet<&str> = rows().iter().map(|r| r.reason).collect();
    let not_reached: BTreeSet<&str> = NOT_REACHED.iter().copied().collect();
    let all: BTreeSet<&str> = ALL.iter().copied().collect();
    let both: Vec<_> = rows.intersection(&not_reached).collect();
    assert!(both.is_empty(), "reasons both reached and said not reached: {both:?}");
    let covered: BTreeSet<&str> = rows.union(&not_reached).copied().collect();
    let missing: Vec<_> = all.difference(&covered).collect();
    assert!(missing.is_empty(), "reasons with no row and no word: {missing:?}");
    assert_eq!(ALL.len(), all.len(), "a tag is listed twice");
}

#[test]
fn a_body_not_held_is_refused_by_every_door_that_reads_one() {
    let mut k = Kernel::new();
    let ghost = BodyKey::from_bits(404);
    let not_held = |refusal: &KernelRefusal| tag(&refusal.reason) == "BodyNotHeld";
    let session = k.session();
    assert!(session.mesh(ghost).as_ref().is_err_and(not_held), "the mesh of a body not held");
    assert!(session.save_bodies(&[ghost]).as_ref().is_err_and(not_held), "the save of a body not held");
    let asked = session.ask(&qymcad_kernel_port::Question::Volume { body: ghost });
    assert!(asked.as_ref().is_err_and(not_held), "a question of a body not held");
}
