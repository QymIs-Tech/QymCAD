//! EVERY REFUSAL OF THE KERNEL IS SAID IN ITS OWN WORDS AND THE DOCUMENT STAYS WHOLE: the requests a person makes and
//! the kernel cannot grant, each answered with its own typed reason, the same in a trial and in the build, with the
//! place it was refused at noted for the developer; nothing lands, no body held changes a byte, a body landed before a
//! refused rebuild stays as it was; a stale name is counted against the names the body holds; an edge the body lacks
//! is left out and said while the rest are blended; a refusal is never carried into the next operation.
//!
//! The words of every reason (`kernel-*` keys, tones, typed numbers) are held by `tests/refusal_table.rs`, and every
//! reason reached by a minimal input by `qymcad-occt/tests/contract/refusals.rs`; this file holds what a refusal does
//! to the document and what it carries beside its reason.

use std::f64::consts::PI;

use qymcad_curve2::wire::{ProfileWire, encode_curves};
use qymcad_curve2::{Curve, Segment2};
use qymcad_kernel_port::{
    BodyKey, BooleanAsk, ChamferAsk, ChamferSize, Combine, Continuity, DraftAsk, EdgeChoice, FaceSet, FilletAsk,
    FilletRadius, Hand, HelicalAsk, HelixKind, HelixPitch, HelixRun, HoleAsk, HoleDepth, HoleSite, HoleTool, Intent,
    Joining, KernelRefusal, LandingNote, LoftAsk, LoftResult, LoftWalls, NameId, NeverStop, OpKind, PatchAsk,
    PiecesTaken, PlacedWire, PlateJoin, PrimitiveAsk, PrimitiveShape, PrismAsk, PrismReach, Profiles, PushAsk,
    Question, Recess, RefusalReason, ShellAsk, ShellSide, SiteName, SolidIndex, SplitFacesAsk, SweepAsk, SweepPath,
    TakeSolidAsk, ThickenAsk, ToolEnds, ToolSpan, Work,
};
use qymcad_math::{Angle, AxisLine, Frame3, Length, Placement, Point2, Point3, Span2, Unit3, Vec3};

use crate::contract::fixture::block_at;
use crate::contract::fixture::{Ask, Kernel, Lands, block_work, level, rectangle};
use crate::contract::invariant::Held;
use crate::contract::kit::{self, Rod, landed_nothing};

/// The body a row works on.
const BLOCK: u64 = 1;
/// A second body a row reads.
const OTHER: u64 = 2;
/// The body a row lands as.
const OUT: u64 = 10;

/// A name no body carries: what a node above that was edited leaves behind.
fn stale() -> NameId {
    NameId::from_bits(0x5eed_5eed_5eed_5eed)
}

/// A second name no body carries.
fn stale_too() -> NameId {
    NameId::from_bits(0x0dd0_0dd0_0dd0_0dd0)
}

/// The block of the tool contracts: 40 x 30, 10 thick, its lower corner at the origin.
fn plate(k: &mut Kernel) {
    let size = Vec3 { x: 40.0, y: 30.0, z: 10.0 };
    k.apply(Ask::new_body(BLOCK, block_at(size, Point3::ORIGIN, Combine::NewBody))).expect("a plate");
}

/// A rod of radius 5 and height 20 on the origin.
fn rod(k: &mut Kernel) {
    kit::rod(k, BLOCK, Rod { radius: 5.0, height: 20.0 });
}

/// The top face of the plate.
fn plate_top(k: &Kernel) -> NameId {
    k.face(BLOCK, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 20.0, y: 15.0, z: 10.0 })
}

/// The top face of the rod.
fn rod_top(k: &Kernel) -> NameId {
    k.face(BLOCK, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 0.0, y: 0.0, z: 20.0 })
}

/// The top front edge of the plate, 40 long.
fn front_top(k: &Kernel) -> NameId {
    k.edge(BLOCK, Point3 { x: 20.0, y: 0.0, z: 10.0 })
}

/// `work` on the block, landing as `OUT`.
fn on_block(work: Work, intent: Intent) -> Ask {
    Ask::on(Lands { body: OUT, from: BLOCK }, work, intent)
}

/// A fillet of `edges` at `radius`.
fn fillet(edges: Vec<NameId>, radius: f64) -> Work {
    Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges },
        radius: FilletRadius::Constant { radius: Length::mm(radius) },
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    })
}

/// A chamfer of `edges` with legs of `leg`.
fn chamfer(edges: Vec<NameId>, leg: f64) -> Work {
    Work::Chamfer(ChamferAsk {
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges },
        size: ChamferSize::Equal { leg: Length::mm(leg) },
        sets: Vec::new(),
        turned: Vec::new(),
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::ChamferCorner::Flat,
        partial: qymcad_kernel_port::FilletPartial::Whole,
        spans: Vec::new(),
    })
}

/// A shell of `thickness` inward, opening `open`.
fn shell(thickness: f64, open: Vec<NameId>) -> Work {
    Work::Shell(ShellAsk {
        reach: qymcad_kernel_port::ChainReach::Asked,
        thickness: Length::mm(thickness),
        side: ShellSide::Inward,
        open,
    })
}

/// A V groove 0.5 deep and 0.8 wide in a rod of radius 5, of `lead`, its axial section `profile`.
fn groove(lead: f64, profile: ProfileWire) -> Work {
    Work::Helical(HelicalAsk {
        axis: AxisLine { origin: Point3::ORIGIN, direction: Unit3::Z },
        radius: Length::mm(5.0),
        profile,
        pitch: HelixPitch { lead: Length::mm(lead), starts: 1, hand: Hand::Right },
        run: HelixRun { length: Length::mm(10.0), lead_in: Length::mm(0.0), lead_out: Length::mm(0.0) },
        kind: HelixKind::Groove,
        crest_relief: Length::mm(0.0),
    })
}

/// The V section of a groove: 0.8 wide at its root, 0.5 deep, its tip 0.2 out.
fn v_section() -> ProfileWire {
    let left = Point2 { x: -0.4, y: -0.5 };
    let right = Point2 { x: 0.4, y: -0.5 };
    let tip = Point2 { x: 0.0, y: 0.2 };
    encode_curves(&[
        Curve::Line(Segment2 { from: left, to: right }),
        Curve::Line(Segment2 { from: right, to: tip }),
        Curve::Line(Segment2 { from: tip, to: left }),
    ])
}

/// A square of side 2 about the origin of its plane.
fn small_square() -> ProfileWire {
    rectangle(Span2 { min: Point2 { x: -1.0, y: -1.0 }, max: Point2 { x: 1.0, y: 1.0 } })
}

/// One request a person makes and the kernel cannot grant.
struct Row {
    /// What the person asked, as they would say it.
    what: &'static str,
    /// The bodies it stands on, built, and the operation asked.
    set_up: fn(&mut Kernel) -> Ask,
    /// The catalogue keys of the reasons it may be refused with: one where the kernel decides it before OCCT is
    /// asked, more where OCCT's own algorithm refuses and the step of its refusal is the algorithm's.
    said: &'static [&'static str],
}

/// Every request a person meets, chosen by what people run into rather than by walking the code.
#[expect(clippy::too_many_lines, reason = "one row per request: the table is one list")]
fn rows() -> Vec<Row> {
    vec![
        // the tool contracts: the block of 40 x 30 x 10 and the value the field takes and the kernel cannot build
        Row {
            what: "a fillet R70 kept on its surface on the top front edge of a block 30 deep and 10 thick",
            set_up: |k| {
                plate(k);
                on_block(
                    // kept on its surface past both faces each side is cut by the face beyond its far edge; at R70 the
                    // cylinder, its axis at (y 70, z -60), passes 2.1 outside the block's nearest edge and leaves
                    // nothing of it
                    crate::contract::cross_shapes::on_surface(fillet(vec![front_top(k)], 70.0)),
                    Intent::ChangesFaces,
                )
            },
            said: &["kernel-fillet-radius-too-big", "kernel-blend-not-built"],
        },
        Row {
            what: "a chamfer of leg 12 on the top front edge of a block 10 thick",
            set_up: |k| {
                plate(k);
                on_block(chamfer(vec![front_top(k)], 12.0), Intent::ChangesFaces)
            },
            said: &["kernel-chamfer-too-big", "kernel-blend-not-built"],
        },
        Row {
            what: "a hole 60 across through the middle of a face 40 x 30",
            set_up: |k| {
                plate(k);
                let tool = HoleTool { diameter: Length::mm(60.0), depth: HoleDepth::ThroughAll, recess: Recess::Plain };
                let frame = Frame3 { origin: Point3 { x: 20.0, y: 15.0, z: 10.0 }, x: Unit3::X, y: Unit3::Y };
                let sites = vec![HoleSite { frame, name: SiteName::OnFace }];
                on_block(Work::Hole(HoleAsk { tool, sites }), Intent::RemovesVolumeInside)
            },
            said: &["kernel-empty-result", "kernel-hole-wider-than-face"],
        },
        Row {
            what: "a shell 10.5 thick in a block 10 thick, open at its top",
            set_up: |k| {
                plate(k);
                on_block(shell(10.5, vec![plate_top(k)]), Intent::RemovesVolumeInside)
            },
            said: &["kernel-shell-not-built", "kernel-empty-result", "kernel-broken-solid"],
        },
        Row {
            what: "the top of a block 10 thick pushed 10 down",
            set_up: |k| {
                plate(k);
                let work = Work::PushFace(PushAsk { face: plate_top(k), distance: Length::mm(-10.0) });
                on_block(work, Intent::ChangesFaces)
            },
            said: &["kernel-push-not-built", "kernel-empty-result"],
        },
        Row {
            what: "a torus of ring 3 about a tube of 4",
            set_up: |_| {
                let shape = PrimitiveShape::Torus { ring: Length::mm(3.0), tube: Length::mm(4.0) };
                let work =
                    Work::Primitive(PrimitiveAsk { shape, placement: Placement::IDENTITY, combine: Combine::NewBody });
                Ask::new_body(OUT, work)
            },
            said: &["kernel-torus-through-itself"],
        },
        // the survey of what people meet
        Row {
            what: "a shell thicker than the body",
            set_up: |k| {
                rod(k);
                on_block(shell(50.0, vec![rod_top(k)]), Intent::RemovesVolumeInside)
            },
            // the rod is round of radius 5: the wall of 50 is past it, and said so by its two sizes
            said: &[
                "kernel-shell-thickness-over-round",
                "kernel-shell-not-built",
                "kernel-empty-result",
                "kernel-broken-solid",
            ],
        },
        Row {
            what: "a shell with no face to open",
            set_up: |k| {
                rod(k);
                on_block(shell(1.0, vec![]), Intent::RemovesVolumeInside)
            },
            said: &["kernel-nothing-named"],
        },
        Row {
            what: "a shell of a face the body lacks",
            set_up: |k| {
                rod(k);
                on_block(shell(1.0, vec![stale()]), Intent::RemovesVolumeInside)
            },
            said: &["kernel-faces-not-found"],
        },
        Row {
            what: "a fillet of an edge the body lacks",
            set_up: |k| {
                rod(k);
                on_block(fillet(vec![stale()], 1.0), Intent::ChangesFaces)
            },
            said: &["kernel-edges-not-found"],
        },
        Row {
            what: "a chamfer of an edge the body lacks",
            set_up: |k| {
                rod(k);
                on_block(chamfer(vec![stale()], 1.0), Intent::ChangesFaces)
            },
            said: &["kernel-edges-not-found"],
        },
        Row {
            what: "a draft with no face named",
            set_up: |k| {
                rod(k);
                let work = Work::Draft(DraftAsk {
                    faces: vec![],
                    angle: Angle::degrees(5.0),
                    pull: Unit3::Z,
                    neutral: level(0.0),
                });
                on_block(work, Intent::ChangesFaces)
            },
            said: &["kernel-nothing-named"],
        },
        Row {
            what: "a face removed that the body lacks",
            set_up: |k| {
                rod(k);
                on_block(Work::RemoveFaces(FaceSet { faces: vec![stale()] }), Intent::ChangesFaces)
            },
            said: &["kernel-faces-not-found"],
        },
        Row {
            what: "a face pushed that the body lacks",
            set_up: |k| {
                rod(k);
                on_block(Work::PushFace(PushAsk { face: stale(), distance: Length::mm(1.0) }), Intent::ChangesFaces)
            },
            said: &["kernel-faces-not-found"],
        },
        Row {
            what: "a face thickened that the body lacks",
            set_up: |k| {
                rod(k);
                let work =
                    Work::Thicken(ThickenAsk { face: stale(), thickness: Length::mm(1.0), join: PlateJoin::Apart });
                on_block(work, Intent::AddsVolume)
            },
            said: &["kernel-faces-not-found"],
        },
        Row {
            what: "faces split by a plane that misses the body",
            set_up: |k| {
                rod(k);
                on_block(Work::SplitFaces(SplitFacesAsk { plane: level(500.0) }), Intent::ChangesFaces)
            },
            said: &["kernel-plane-crosses-no-face"],
        },
        Row {
            what: "a patch bounded by one edge the body lacks",
            set_up: |k| {
                rod(k);
                let work = Work::Patch(PatchAsk { edges: vec![stale()], continuity: Continuity::Position });
                on_block(work, Intent::ChangesFaces)
            },
            said: &["kernel-patch-boundary-open", "kernel-edges-not-found"],
        },
        Row {
            what: "a thread of no pitch",
            set_up: |k| {
                rod(k);
                on_block(groove(0.0, v_section()), Intent::RemovesVolumeInside)
            },
            said: &["kernel-not-above-zero"],
        },
        Row {
            what: "a helix of no profile at all",
            set_up: |k| {
                rod(k);
                on_block(groove(1.0, encode_curves(&[])), Intent::RemovesVolumeInside)
            },
            said: &["kernel-no-profile", "kernel-profile-not-closed"],
        },
        Row {
            what: "a sweep with no path",
            set_up: |k| {
                plate(k);
                let path = SweepPath::Edges { body: BodyKey::from_bits(BLOCK), edges: vec![] };
                let profiles = Profiles { plane: Frame3::WORLD, regions: vec![small_square()] };
                Ask::new_body(OUT, Work::Sweep(SweepAsk { profiles, path, combine: Combine::NewBody }))
            },
            said: &["kernel-nothing-named"],
        },
        Row {
            what: "a loft through one section",
            set_up: |_| {
                let sections = vec![PlacedWire { plane: Frame3::WORLD, wire: small_square() }];
                let result = LoftResult::Solid { combine: Combine::NewBody };
                Ask::new_body(OUT, Work::Loft(LoftAsk { sections, walls: LoftWalls::Smooth, result, path: None }))
            },
            said: &["kernel-loft-needs-two-sections"],
        },
        Row {
            what: "an extrude of two points",
            set_up: |_| {
                let two_points =
                    encode_curves(&[Curve::Line(Segment2 { from: Point2::ORIGIN, to: Point2 { x: 1.0, y: 1.0 } })]);
                let profiles = Profiles { plane: Frame3::WORLD, regions: vec![two_points] };
                let span = ToolSpan { start: Length::mm(0.0), length: Length::mm(5.0), ends: ToolEnds::Kept };
                let reach = PrismReach::Span(span);
                Ask::new_body(OUT, Work::Prism(PrismAsk { profiles, reach, combine: Combine::NewBody }))
            },
            said: &["kernel-profile-not-closed"],
        },
        Row {
            what: "the common part of two bodies that do not touch",
            set_up: |k| {
                rod(k);
                k.block(OTHER, 10.0, Point3 { x: 500.0, y: 0.0, z: 0.0 });
                let work = Work::Boolean(BooleanAsk {
                    tool: BodyKey::from_bits(OTHER),
                    joining: Joining::Intersect,
                    carry: Placement::IDENTITY,
                });
                on_block(work, Intent::KeepsVolumeInside)
            },
            said: &["kernel-nothing-in-common"],
        },
    ]
}

/// The catalogue key a refusal is said under.
fn said_as(refusal: &KernelRefusal) -> &'static str {
    refusal.reason.key().as_str()
}

/// The bodies a row's set-up landed: the block and the second body are the only ones a set-up lands.
fn held_bodies(k: &mut Kernel) -> Vec<u64> {
    let held = |k: &mut Kernel, body: u64| k.session().ask(&Question::Kind { body: BodyKey::from_bits(body) }).is_ok();
    [BLOCK, OTHER].into_iter().filter(|b| held(k, *b)).collect()
}

/// What went wrong with one row, or `None` when it was refused as it should be.
fn fault_of(row: &Row) -> Option<String> {
    let mut k = Kernel::new();
    let ask = (row.set_up)(&mut k);
    let kind = ask.work.kind();
    let held = held_bodies(&mut k);
    let before = Held::read(&mut k, &held);
    let op = k.operation(ask);
    let tried = k.session().trial(&op, &NeverStop);
    let applied = k.session().apply(&op, &NeverStop);
    let mut wrong: Vec<String> = Vec::new();
    match (&tried, &applied) {
        (Err(t), Err(a)) => {
            if t != a {
                wrong.push(format!("the trial said {:?}, the build {:?}", t.reason, a.reason));
            }
            if !row.said.contains(&said_as(a)) {
                wrong.push(format!("refused as {} ({:?}), not as one of {:?}", said_as(a), a.reason, row.said));
            }
            if a.op != kind {
                wrong.push(format!("told under {:?}, not under {kind:?}", a.op));
            }
        }
        _ => wrong.push(format!("not refused: the trial gave {:?}, the build {:?}", tried.is_ok(), applied.is_ok())),
    }
    if let Some(changed) = before.changed(&mut k) {
        wrong.push(format!("a body held changed under the refusal: {changed}"));
    }
    if let Some(landed) = landed_nothing(&mut k, OUT) {
        wrong.push(format!("the refused body landed: {landed}"));
    }
    let notes = k.notes();
    if !notes.iter().any(|n| n.op == kind && !n.step.is_empty()) {
        wrong.push(format!("no place of the refusal was noted under {kind:?}: {notes:?}"));
    }
    (!wrong.is_empty()).then(|| format!("{}: {}", row.what, wrong.join("; ")))
}

#[test]
fn every_refusal_a_person_meets_is_said_in_its_words_and_leaves_the_document_whole() {
    let faults: Vec<String> = rows().iter().filter_map(fault_of).collect();
    assert!(faults.is_empty(), "requests not refused as they should be:\n{}", faults.join("\n"));
}

/// A NAME GONE STALE IS COUNTED: asked for so many, the body holds so many of its own - what tells a stale name from a
/// body carrying no names at all. The plate holds 6 named faces and 12 named edges.
#[test]
fn a_name_gone_stale_is_counted_against_the_names_the_body_holds() {
    let mut k = Kernel::new();
    plate(&mut k);
    let mut wrong: Vec<String> = Vec::new();
    match k.apply(on_block(fillet(vec![stale(), stale_too()], 1.0), Intent::ChangesFaces)) {
        Err(KernelRefusal { op: OpKind::Fillet, reason: RefusalReason::EdgesNotFound { lost, held: 12 } })
            if lost == vec![stale(), stale_too()] => {}
        other => wrong.push(format!("a fillet of two stale edges: {other:?}")),
    }
    match k.apply(on_block(chamfer(vec![stale()], 1.0), Intent::ChangesFaces)) {
        Err(KernelRefusal { op: OpKind::Chamfer, reason: RefusalReason::EdgesNotFound { lost, held: 12 } })
            if lost == vec![stale()] => {}
        other => wrong.push(format!("a chamfer of a stale edge: {other:?}")),
    }
    match k.apply(on_block(shell(1.0, vec![stale()]), Intent::RemovesVolumeInside)) {
        Err(KernelRefusal { op: OpKind::Shell, reason: RefusalReason::FacesNotFound { lost, held: 6 } })
            if lost == vec![stale()] => {}
        other => wrong.push(format!("a shell of a stale face: {other:?}")),
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// AN EDGE THE BODY LACKS IS NEVER HANDED TO OCCT: beside an edge the body has, it is left out, the edge it has is
/// rounded and the one left out is said in yellow; the top front edge of the plate rounded R1 takes its quarter of a
/// square less the quarter disc along 40: 12000 - 40 x (1 - pi / 4) = 11991.4159 mm^3.
#[test]
fn an_edge_the_body_lacks_is_left_out_and_said_and_the_rest_are_blended() {
    let mut k = Kernel::new();
    plate(&mut k);
    let real = front_top(&k);
    let landed = k
        .apply(on_block(fillet(vec![real, stale()], 1.0), Intent::ChangesFaces))
        .expect("the edge the body has is rounded");
    let said = landed.notes.iter().find(|n| matches!(n, LandingNote::EdgesDropped { .. }));
    let Some(LandingNote::EdgesDropped { asked, dropped }) = said else {
        panic!("the edge left out is not said: {:?}", landed.notes)
    };
    assert_eq!(*asked, 2, "the edges asked");
    assert_eq!(*dropped, vec![stale()], "the edge left out");
    let want = 12000.0 - 40.0 * (1.0 - PI / 4.0);
    let got = k.volume(OUT);
    assert!((got - want).abs() < 1e-6 * want, "the rounded plate is {got} mm^3, not {want}");
}

/// A BODY LANDED BEFORE A REFUSED REBUILD STAYS AS IT WAS: the node rounded R1 and then edited to R70 kept on its
/// surface, past both faces, keeps the body of R1, byte for byte; the document is never left without the body of a
/// node that once built.
#[test]
fn a_body_landed_before_a_refused_rebuild_stays_as_it_was() {
    let mut k = Kernel::new();
    plate(&mut k);
    let edge = front_top(&k);
    k.apply(on_block(fillet(vec![edge], 1.0), Intent::ChangesFaces)).expect("the R1 rounding");
    let before = Held::read(&mut k, &[OUT]);
    // kept on its surface, a cylinder leaving nothing of the block is refused
    let refused =
        k.apply(on_block(crate::contract::cross_shapes::on_surface(fillet(vec![edge], 70.0)), Intent::ChangesFaces));
    assert!(refused.is_err(), "R70 on a block 30 deep and 10 thick was built: {:?}", refused.map(|l| l.notes));
    assert_eq!(before.changed(&mut k), None, "the body of the node changed under its refused rebuild");
}

/// A REFUSAL IS FORGOTTEN ONCE SAID: an operation after it that builds carries no note of it, and the next refusal is
/// told by its own reason. Reported behaviour: an offset of a round face past its radius was told "remove face:
/// nothing was removed", the words a removal had left behind.
#[test]
fn a_refusal_is_not_carried_into_the_next_operation() {
    let mut k = Kernel::new();
    plate(&mut k);
    let first =
        k.apply(on_block(shell(1.0, vec![]), Intent::RemovesVolumeInside)).expect_err("a shell opening nothing");
    assert_eq!(said_as(&first), "kernel-nothing-named", "{first:?}");
    let _first_notes = k.notes();
    let landed = k
        .apply(Ask::new_body(20, block_work(5.0, Point3 { x: 100.0, y: 0.0, z: 0.0 }, Combine::NewBody)))
        .expect("a block beside it");
    assert!(landed.notes.is_empty(), "a block built after a refusal carries notes: {:?}", landed.notes);
    let after = k.notes();
    assert!(!after.iter().any(|n| n.op == OpKind::Shell), "the refused shell was noted again: {after:?}");
    let second = k.apply(on_block(fillet(vec![stale()], 1.0), Intent::ChangesFaces)).expect_err("a stale fillet");
    assert_eq!(said_as(&second), "kernel-edges-not-found", "the next refusal took the old reason: {second:?}");
}

/// THE KERNEL'S OWN WORDS REACH THE DIAGNOSTICS, under the place it refused at: a solid asked of a body that has no
/// solid there is refused inside the bridge, which says why in its own words; a request turned away before OCCT is
/// asked (a shell naming no face) is noted in the same sink under its own place. The person reads the typed reason,
/// the developer the place and the words.
#[test]
fn the_words_of_the_kernel_reach_the_diagnostics_under_the_place_it_refused_at() {
    let mut k = Kernel::new();
    plate(&mut k);
    let _built = k.notes();
    let work = Work::TakeSolid(TakeSolidAsk { solid: SolidIndex { index: 5 }, pieces: PiecesTaken::AsCarried });
    let refused = k.apply(on_block(work, Intent::ChangesFaces)).expect_err("a sixth solid of a block of one");
    assert_eq!(said_as(&refused), "kernel-solid-missing", "{refused:?}");
    let notes = k.notes();
    let inside = notes.iter().find(|n| n.op == OpKind::TakeSolid);
    assert!(
        inside.is_some_and(|n| n.step.starts_with("take-solid") && !n.detail.trim().is_empty()),
        "the bridge's place and words are not noted: {notes:?}"
    );
    let guard =
        k.apply(on_block(shell(1.0, vec![]), Intent::RemovesVolumeInside)).expect_err("a shell opening nothing");
    assert_eq!(guard.op, OpKind::Shell, "{guard:?}");
    let notes = k.notes();
    assert!(
        notes.iter().any(|n| n.op == OpKind::Shell && !n.step.is_empty()),
        "a request turned away before OCCT is not noted in the same sink: {notes:?}"
    );
}
