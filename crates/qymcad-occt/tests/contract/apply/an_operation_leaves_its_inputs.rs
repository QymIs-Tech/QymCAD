//! AN OPERATION LEAVES THE BODIES IT WAS HANDED AS THEY WERE, to the byte of their saved shape: a held body shares its
//! edges and vertices with the bodies before it, and the nodes of one wave build on threads of their own, so an
//! operation of OCCT that writes into the body it is given - its tolerances, the curves on its faces - writes into
//! bodies another thread may be reading. Measured in the release on the case of its examples: a chamfer of 3 took the
//! sum of the tolerances of its body from 0.0720624 to 0.0744600, and a chamfer beside it came out broken in 3 of 40
//! rebuilds.
//!
//! The cross matrix of the contract (`qymcad-occt` tests `contract/cross.rs`, `run_row`) holds this for every work on a
//! body of each family, through `apply`. These rows add a body built on another (a chamfer of 3 on a block), so the
//! bodies handed share sub-shapes with the bodies before them and every one of those is checked, and the trial door,
//! which a preview and a field ask on the same bodies.

use qymcad_kernel_port::{
    BodyKey, BooleanAsk, ChamferAsk, ChamferSize, DraftAsk, EdgeChoice, FaceSet, FilletAsk, FilletRadius, HoleAsk,
    HoleDepth, HoleSite, HoleTool, Intent, Joining, MirrorAsk, MirrorKeeps, MirrorOf, MoveAsk, NameId, OffsetAsk,
    PatternAsk, PieceCount, PlateJoin, PushAsk, Recess, ShellAsk, ShellSide, SiteName, SplitAsk, ThickenAsk, Work,
};
use qymcad_math::{Angle, Frame3, Length, Placement, Plane, Point3, Unit3, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands};
use crate::contract::invariant::Held;

/// The block of 20 at the origin.
const BLOCK: u64 = 1;
/// The block with every edge bevelled 3: built on the block, sharing its untouched sub-shapes.
const BEVELLED: u64 = 2;
/// A block of 10 at (15, 15, 15), the tool of a boolean.
const TOOL: u64 = 3;
/// The body a row lands.
const OUT: u64 = 10;

/// The bodies every row was handed or stands on.
const HANDED: [u64; 3] = [BLOCK, BEVELLED, TOOL];

/// The top of the bevelled block.
fn top(k: &Kernel) -> NameId {
    k.face(BEVELLED, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 10.0, y: 10.0, z: 20.0 })
}

/// The side x = 20 of the bevelled block.
fn side(k: &Kernel) -> NameId {
    k.face(BEVELLED, Vec3 { x: 1.0, y: 0.0, z: 0.0 }, Point3 { x: 20.0, y: 10.0, z: 10.0 })
}

/// One operation on the held bodies.
struct Row {
    /// The name a fault is told under.
    name: &'static str,
    /// The body it reads.
    source: u64,
    /// The work, located on the bodies as built.
    work: fn(&Kernel) -> Work,
    /// What it means to do.
    intent: Intent,
}

/// Every row.
fn rows() -> Vec<Row> {
    let mut all = rows_that_change_faces();
    all.extend(rows_that_change_bodies());
    all
}

/// The rows that work the faces of the block: blends, a shell, a push, a hole, a draft, a plate.
fn rows_that_change_faces() -> Vec<Row> {
    vec![
        Row {
            name: "every edge of the block bevelled 3",
            source: BLOCK,
            work: |_| {
                Work::Chamfer(ChamferAsk {
                    overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                    edges: EdgeChoice::Every,
                    size: ChamferSize::Equal { leg: Length::mm(3.0) },
                    sets: Vec::new(),
                    turned: Vec::new(),
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::ChamferCorner::Flat,
                    partial: qymcad_kernel_port::FilletPartial::Whole,
                    spans: Vec::new(),
                })
            },
            intent: Intent::ChangesFaces,
        },
        Row {
            name: "every edge of the bevelled block rounded 0.5",
            source: BEVELLED,
            work: |_| {
                Work::Fillet(FilletAsk {
                    spans: Vec::new(),
                    partial: qymcad_kernel_port::FilletPartial::Whole,
                    overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                    edges: EdgeChoice::Every,
                    radius: FilletRadius::Constant { radius: Length::mm(0.5) },
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::FilletCorner::Ball,
                    section: qymcad_kernel_port::FilletSection::Circular,
                    turned: Vec::new(),
                })
            },
            intent: Intent::ChangesFaces,
        },
        Row {
            name: "the bevelled block shelled 2 inward, open at the top",
            source: BEVELLED,
            work: |k| {
                Work::Shell(ShellAsk {
                    reach: qymcad_kernel_port::ChainReach::Asked,
                    thickness: Length::mm(2.0),
                    side: ShellSide::Inward,
                    open: vec![top(k)],
                })
            },
            intent: Intent::RemovesVolumeInside,
        },
        Row {
            name: "the top pushed up 2",
            source: BEVELLED,
            work: |k| Work::PushFace(PushAsk { face: top(k), distance: Length::mm(2.0) }),
            intent: Intent::AddsVolume,
        },
        Row {
            name: "a hole of 4, 5 deep, in the middle of the top",
            source: BEVELLED,
            work: |_| {
                let frame = Frame3 { origin: Point3 { x: 10.0, y: 10.0, z: 20.0 }, x: Unit3::X, y: Unit3::Y };
                Work::Hole(HoleAsk {
                    tool: HoleTool {
                        diameter: Length::mm(4.0),
                        depth: HoleDepth::Blind { depth: Length::mm(5.0) },
                        recess: Recess::Plain,
                    },
                    sites: vec![HoleSite { frame, name: SiteName::OnFace }],
                })
            },
            intent: Intent::RemovesVolumeInside,
        },
        Row {
            name: "the side drafted 5 deg about the base",
            source: BEVELLED,
            work: |k| {
                Work::Draft(DraftAsk {
                    faces: vec![side(k)],
                    angle: Angle::degrees(5.0),
                    pull: Unit3::Z,
                    neutral: Plane { origin: Point3::ORIGIN, normal: Unit3::Z },
                })
            },
            intent: Intent::ChangesFaces,
        },
        Row {
            name: "the top made a plate of 2 apart",
            source: BEVELLED,
            work: |k| Work::Thicken(ThickenAsk { face: top(k), thickness: Length::mm(2.0), join: PlateJoin::Apart }),
            intent: Intent::ChangesFaces,
        },
    ]
}

/// The rows that copy faces out, split, mirror, place or combine the bodies.
fn rows_that_change_bodies() -> Vec<Row> {
    vec![
        Row {
            name: "the top copied into a sheet",
            source: BEVELLED,
            work: |k| Work::CopyFaces(FaceSet { faces: vec![top(k)] }),
            intent: Intent::ChangesFaces,
        },
        Row {
            name: "the top offset 1 into a sheet",
            source: BEVELLED,
            work: |k| Work::OffsetFaces(OffsetAsk { faces: vec![top(k)], distance: Length::mm(1.0) }),
            intent: Intent::ChangesFaces,
        },
        Row {
            name: "the bevelled block split at half its height",
            source: BEVELLED,
            work: |_| {
                let half = Point3 { x: 0.0, y: 0.0, z: 10.0 };
                Work::SplitBody(SplitAsk { plane: Plane { origin: half, normal: Unit3::Z } })
            },
            intent: Intent::SplitsInto { pieces: PieceCount::of(2) },
        },
        Row {
            name: "the bevelled block mirrored about x = 0, both kept",
            source: BEVELLED,
            work: |_| {
                Work::Mirror(MirrorAsk {
                    plane: Plane { origin: Point3::ORIGIN, normal: Unit3::X },
                    of: MirrorOf::Body { keeps: MirrorKeeps::Both },
                    with: Vec::new(),
                })
            },
            intent: Intent::Places,
        },
        Row {
            name: "the bevelled block and a copy 10 along X united",
            source: BEVELLED,
            work: |_| {
                Work::Pattern(PatternAsk {
                    joins: qymcad_kernel_port::PatternJoins::United,
                    copies: vec![Placement::IDENTITY, Placement::shift(Vec3 { x: 10.0, y: 0.0, z: 0.0 })],
                })
            },
            intent: Intent::AddsVolume,
        },
        Row {
            name: "the bevelled block moved 5 along X",
            source: BEVELLED,
            work: |_| {
                Work::Move(MoveAsk {
                    by: Placement::shift(Vec3 { x: 5.0, y: 0.0, z: 0.0 }),
                    names: qymcad_kernel_port::MovedNames::Kept,
                    with: Vec::new(),
                })
            },
            intent: Intent::Places,
        },
        Row {
            name: "the tool cut out of the corner of the bevelled block",
            source: BEVELLED,
            work: |_| with_tool(Joining::Cut),
            intent: Intent::RemovesVolumeInside,
        },
        Row {
            name: "the tool united with the bevelled block",
            source: BEVELLED,
            work: |_| with_tool(Joining::Add),
            intent: Intent::AddsVolume,
        },
        Row {
            name: "a bevel of the bevelled block removed",
            source: BEVELLED,
            work: |k| {
                let bevel = k
                    .faces(BEVELLED)
                    .into_iter()
                    .filter(|f| f.normal.get().z.abs() < 1e-9 && f.normal.get().x > 0.1 && f.normal.get().y > 0.1)
                    .min_by(|a, b| a.at.z.total_cmp(&b.at.z))
                    .map_or_else(|| top(k), |f| f.name);
                Work::RemoveFaces(FaceSet { faces: vec![bevel] })
            },
            intent: Intent::ChangesFaces,
        },
        Row {
            name: "the faces of the bevelled block split at z = 10",
            source: BEVELLED,
            work: |_| {
                Work::SplitFaces(qymcad_kernel_port::SplitFacesAsk {
                    plane: Plane { origin: Point3 { x: 0.0, y: 0.0, z: 10.0 }, normal: Unit3::Z },
                })
            },
            intent: Intent::ChangesFaces,
        },
    ]
}

/// The rows whose work copies no body it is handed: the builders of the removal and the split, and the booleans, run
/// non-destructively.
const COPY_NOTHING: [&str; 3] = [
    "a bevel of the bevelled block removed",
    "the faces of the bevelled block split at z = 10",
    "the tool united with the bevelled block",
];

/// The block, the block bevelled 3 on every edge, and the tool, landed.
fn held_bodies(k: &mut Kernel) {
    k.block(BLOCK, 20.0, Point3::ORIGIN);
    let bevel = Work::Chamfer(ChamferAsk {
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Every,
        size: ChamferSize::Equal { leg: Length::mm(3.0) },
        sets: Vec::new(),
        turned: Vec::new(),
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::ChamferCorner::Flat,
        partial: qymcad_kernel_port::FilletPartial::Whole,
        spans: Vec::new(),
    });
    k.apply(Ask::on(Lands { body: BEVELLED, from: BLOCK }, bevel, Intent::ChangesFaces)).expect("setup: the bevel");
    k.block(TOOL, 10.0, Point3 { x: 15.0, y: 15.0, z: 15.0 });
}

#[test]
fn every_operation_and_its_trial_leave_the_bodies_they_were_handed_and_those_before_them_as_they_were() {
    let mut faults = Vec::new();
    for row in rows() {
        let mut k = Kernel::new();
        held_bodies(&mut k);
        let work = (row.work)(&k);
        let held = Held::read(&mut k, &HANDED);
        let ask = || Ask::on(Lands { body: OUT, from: row.source }, work.clone(), row.intent);
        let tried = k.trial(ask()).map(|_| ());
        if let Some(changed) = held.changed(&mut k) {
            faults.push(format!("{}, tried ({tried:?}): {changed}", row.name));
        }
        let landed = k.apply(ask()).map(|_| ());
        if let Some(changed) = held.changed(&mut k) {
            faults.push(format!("{}, applied ({landed:?}): {changed}", row.name));
        }
    }
    assert!(
        faults.is_empty(),
        "an operation wrote into the bodies it was handed ({}):\n{}",
        faults.len(),
        faults.join("\n")
    );
}

/// AN OPERATION COPIES NO BODY IT IS HANDED where its work writes into none: the removal of faces, the split of faces
/// along a plane and a union - counted by the bridge where it copies a body whole ([`WorkKind::BodyCopied`]). The
/// removal and the split each copied the body once, the split's feature splitter writing into it otherwise.
#[test]
fn an_operation_copies_no_body_it_is_handed() {
    let mut faults = Vec::new();
    for row in rows().into_iter().filter(|row| COPY_NOTHING.contains(&row.name)) {
        let mut k = Kernel::new();
        held_bodies(&mut k);
        let work = (row.work)(&k);
        let ask = Ask::on(Lands { body: OUT, from: row.source }, work, row.intent);
        let counted = qymcad_math::work::counted(|| k.apply(ask).map(|_| ()));
        let copies = counted.work.of(qymcad_math::work::WorkKind::BodyCopied);
        if copies != 0 || counted.answer.is_err() {
            faults.push(format!("{}: {copies} copies, {:?}", row.name, counted.answer));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The tool body of the part met by `joining`.
fn with_tool(joining: Joining) -> Work {
    Work::Boolean(BooleanAsk { tool: BodyKey::from_bits(TOOL), joining, carry: Placement::IDENTITY })
}
