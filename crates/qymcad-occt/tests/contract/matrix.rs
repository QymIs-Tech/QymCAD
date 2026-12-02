//! THE OPERATION MATRIX: every [`Work`] variant on the bodies it is asked of - a block, a cylinder, the seam face of a
//! round, a limiting size - lands a body of the volume a hand computation gives, or is refused with the reason the
//! door gives. The intent rows hold the faults where a body landed green having done nothing: a revolve cut beside the
//! body (#315), a hole off its face (#314), a hole wider than its face (#302), a plate grown into the body (#301).

use std::collections::BTreeSet;
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

use qymcad_curve2::wire::encode_curves;
use qymcad_curve2::{Curve, Segment2};
use qymcad_kernel_port::{
    Answer, BodyKey, BodyKind, BooleanAsk, ChamferAsk, ChamferSize, Combine, Continuity, DraftAsk, EdgeChoice, FaceSet,
    FeatureCopy, FeaturePatternAsk, FilletAsk, FilletRadius, Hand, HelicalAsk, HelixKind, HelixPitch, HelixRun,
    HoleAsk, HoleDepth, HoleSite, HoleTool, ImportAsk, Intent, Joining, KernelRefusal, Landed, LoftAsk, LoftResult,
    LoftWalls, MeshAsk, MirrorAsk, MirrorKeeps, MirrorOf, MoveAsk, OffsetAsk, OpKind, PatchAsk, PatternAsk, PieceCount,
    PiecesTaken, PlacedWire, PlateJoin, PrimitiveAsk, PrimitiveShape, PrismAsk, PrismReach, PushAsk, Question, Recess,
    RecogniseAsk, ReplaceAsk, RevolveAsk, RevolveTurn, ShellAsk, ShellSide, SiteName, SolidIndex, SplitAsk,
    SplitFacesAsk, StitchAsk, SurfaceKind, SweepAsk, SweepPath, TakeSolidAsk, ThickenAsk, ToolEnds, ToolSpan, TrimAsk,
    Way, Work,
};
use qymcad_math::{Angle, AxisLine, Frame3, Length, Placement, Plane, Point2, Point3, Relative, Span2, Unit3, Vec3};

use super::bodies::box_mesh;
use super::fixture::{Ask, Kernel, Lands, Within, block_at, block_work, level, near, on_table, rectangle};
use super::reasons::tag;

mod bodies;
mod dressed;
use bodies::*;
use dressed::*;

/// What a row lands.
pub(crate) enum Expect {
    /// A solid of this volume, mm^3, within a tolerance.
    Volume {
        /// The volume.
        mm3: f64,
        /// How near.
        within: f64,
    },
    /// A solid of a volume between two bounds.
    Between {
        /// The least.
        least: f64,
        /// The most.
        most: f64,
    },
    /// A sheet.
    Sheet,
    /// The refusal of this reason.
    Refused {
        /// The tag of the reason.
        reason: &'static str,
    },
}

/// One row: what it is, why it is there, the work it asks, the body it lands, what it lands.
pub(crate) struct Row {
    /// The name of the row.
    pub(crate) name: &'static str,
    /// The operation kind it checks.
    pub(crate) kind: OpKind,
    /// The work: prepares its bodies and applies the operation.
    pub(crate) run: fn(&mut Kernel) -> Result<Landed, KernelRefusal>,
    /// The body measured.
    pub(crate) body: u64,
    /// What it lands.
    pub(crate) expect: Expect,
}

/// The block of 10 at the origin is body 1, the cylinder of radius 5 and height 10 body 2.
const BLOCK: u64 = 1;
/// See [`BLOCK`].
const CYLINDER: u64 = 2;
/// The body a row lands.
const OUT: u64 = 10;

/// The volume of the cylinder.
fn cylinder_volume() -> f64 {
    PI * 25.0 * 10.0
}

/// A block of 10 at the origin as body 1.
fn with_block(k: &mut Kernel) {
    k.block(BLOCK, 10.0, Point3 { x: 0.0, y: 0.0, z: 0.0 });
}

/// The top face of the block.
fn top(k: &Kernel) -> qymcad_kernel_port::NameId {
    k.face(BLOCK, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 5.0, y: 5.0, z: 10.0 })
}

/// A fillet of `edges` of `body` at `radius`.
pub(crate) fn fillet(edges: Vec<qymcad_kernel_port::NameId>, radius: f64) -> Work {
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

/// A hole of `diameter` through all at `at` on the top face.
fn hole(diameter: f64, at: Point3) -> Work {
    Work::Hole(HoleAsk {
        tool: HoleTool { diameter: Length::mm(diameter), depth: HoleDepth::ThroughAll, recess: Recess::Plain },
        sites: vec![HoleSite { frame: Frame3 { origin: at, x: Unit3::X, y: Unit3::Y }, name: SiteName::OnFace }],
    })
}

/// A ring of the rectangle `span` turned a whole turn about the world Y axis shifted to `x`.
fn ring(span: Span2, x: f64) -> Work {
    Work::Revolve(RevolveAsk {
        profiles: on_table(rectangle(span)),
        axis: AxisLine { origin: Point3 { x, y: 0.0, z: 0.0 }, direction: Unit3::Y },
        turn: RevolveTurn { angle: Angle::radians(TAU), way: Way::Forward },
        combine: Combine::NewBody,
    })
}

/// A copy of the top face of the block as body `body`.
fn top_copy(k: &mut Kernel, body: u64) {
    let faces = vec![top(k)];
    k.apply(Ask::on(Lands { body, from: BLOCK }, Work::CopyFaces(FaceSet { faces }), Intent::ChangesFaces))
        .expect("a copy");
}

/// Every row.
pub(crate) fn rows() -> Vec<Row> {
    vec![
        a_prism_of_a_10_square_is_a_block(),
        a_prism_cut_takes_its_square_out_of_the_block(),
        a_prism_added_on_the_cap_of_a_cylinder(),
        a_revolve_of_a_rectangle_is_a_tube(),
        a_revolve_cut_beside_the_body_removes_nothing_and_is_refused(),
        a_sweep_of_a_2_square_along_10_mm(),
        a_ruled_loft_between_two_squares_is_a_block(),
        a_sphere_primitive(),
        a_fillet_of_one_edge_of_the_block(),
        a_fillet_of_two_legs_2_on_the_top_and_4_down_the_side(),
        two_fillets_meeting_across_the_top_at_their_limiting_size(),
        a_fillet_of_the_rim_of_a_cylinder_across_the_seam_of_its_side(),
        a_chamfer_of_one_edge_of_the_block(),
        a_chamfer_of_the_rim_of_a_cylinder(),
        a_hole_through_the_block(),
        a_hole_shifted_off_its_face_cuts_nothing_and_is_refused(),
        a_hole_wider_than_its_20_mm_face_takes_the_whole_block_and_is_refused(),
        a_helical_groove_in_a_cylinder_takes_material_out(),
        a_shell_of_the_block_open_at_the_top(),
        the_top_of_the_block_thickened_by_2_into_the_block_itself(),
        a_plate_grown_into_the_body_adds_nothing_and_is_refused(),
        a_side_of_the_block_drafted_by_5_deg(),
        the_top_of_the_block_pushed_up_by_2(),
        the_round_of_a_fillet_removed_gives_the_block_back(),
        the_faces_of_the_block_split_at_half_height(),
        the_block_split_in_two_at_half_height(),
        a_split_asked_in_three_that_falls_in_two_is_refused(),
        the_lower_half_of_a_split_taken_as_a_body(),
        two_copies_of_the_block_apart(),
        a_hole_of_2_by_a_corner_repeated_twice_3_apart(),
        a_hole_of_2_by_a_corner_mirrored_to_the_other(),
        a_boss_of_2_on_the_top_mirrored(),
        a_boss_of_2_on_the_top_repeated_once_4_apart(),
        a_boss_on_a_hole_of_the_copy_before_laid_copy_by_copy(),
        the_block_mirrored_kept_with_its_image(),
        the_block_moved(),
        a_copy_of_the_top_face_trimmed_by_a_block_across_its_middle_the_near_half_kept(),
        the_top_face_copied_into_a_sheet(),
        the_top_face_offset_into_a_sheet(),
        a_patch_spanned_over_the_rim_of_the_top_face(),
        the_top_face_replaced_by_a_copy_of_itself(),
        two_copied_faces_of_the_block_stitched_along_their_common_edge(),
        two_overlapping_blocks_united(),
        a_block_cut_by_a_block_apart_carried_5_into_it(),
        the_common_part_of_two_blocks_apart_is_refused(),
        a_cube_mesh_made_a_body(),
        a_cube_mesh_recognised_into_planes(),
        a_saved_block_landed_as_an_import_at_twice_its_size(),
        a_block_primitive_made_from_a_source_is_refused_as_malformed(),
    ]
}

/// The row "a prism of a 10 square is a block".
fn a_prism_of_a_10_square_is_a_block() -> Row {
    Row {
        name: "a prism of a 10 square is a block",
        kind: OpKind::Prism,
        run: |k| {
            let reach =
                PrismReach::Span(ToolSpan { start: Length::mm(0.0), length: Length::mm(10.0), ends: ToolEnds::Kept });
            let profiles =
                on_table(rectangle(Span2 { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: 10.0, y: 10.0 } }));
            k.apply(Ask::new_body(OUT, Work::Prism(PrismAsk { profiles, reach, combine: Combine::NewBody })))
        },
        body: OUT,
        expect: Expect::Volume { mm3: 1000.0, within: 1e-6 },
    }
}

/// The row "a prism cut takes its square out of the block".
fn a_prism_cut_takes_its_square_out_of_the_block() -> Row {
    Row {
        name: "a prism cut takes its square out of the block",
        kind: OpKind::Prism,
        run: |k| {
            with_block(k);
            let reach = PrismReach::Span(ToolSpan {
                start: Length::mm(0.0),
                length: Length::mm(10.0),
                ends: ToolEnds::OneSidedCut,
            });
            let profiles =
                on_table(rectangle(Span2 { min: Point2 { x: 4.0, y: 4.0 }, max: Point2 { x: 6.0, y: 6.0 } }));
            let work = Work::Prism(PrismAsk { profiles, reach, combine: Combine::Cut });
            k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::RemovesVolumeInside))
        },
        body: OUT,
        expect: Expect::Volume { mm3: 960.0, within: 1e-6 },
    }
}

/// The row "a prism added on the cap of a cylinder".
fn a_prism_added_on_the_cap_of_a_cylinder() -> Row {
    Row {
        name: "a prism added on the cap of a cylinder",
        kind: OpKind::Prism,
        run: |k| {
            k.cylinder(CYLINDER);
            let reach =
                PrismReach::Span(ToolSpan { start: Length::mm(10.0), length: Length::mm(5.0), ends: ToolEnds::Kept });
            let profiles =
                on_table(rectangle(Span2 { min: Point2 { x: -1.0, y: -1.0 }, max: Point2 { x: 1.0, y: 1.0 } }));
            let work = Work::Prism(PrismAsk { profiles, reach, combine: Combine::Add });
            k.apply(Ask::on(Lands { body: OUT, from: CYLINDER }, work, Intent::AddsVolume))
        },
        body: OUT,
        expect: Expect::Volume { mm3: cylinder_volume() + 20.0, within: 1e-6 },
    }
}

/// The row "a revolve of a rectangle is a tube".
fn a_revolve_of_a_rectangle_is_a_tube() -> Row {
    Row {
        name: "a revolve of a rectangle is a tube",
        kind: OpKind::Revolve,
        run: |k| {
            k.apply(Ask::new_body(
                OUT,
                ring(Span2 { min: Point2 { x: 2.0, y: 0.0 }, max: Point2 { x: 4.0, y: 10.0 } }, 0.0),
            ))
        },
        body: OUT,
        expect: Expect::Volume { mm3: PI * 12.0 * 10.0, within: 1e-6 },
    }
}

/// The row "#315 a revolve cut beside the body removes nothing and is refused".
fn a_revolve_cut_beside_the_body_removes_nothing_and_is_refused() -> Row {
    Row {
        name: "#315 a revolve cut beside the body removes nothing and is refused",
        kind: OpKind::Revolve,
        run: |k| {
            with_block(k);
            let Work::Revolve(mut ask) =
                ring(Span2 { min: Point2 { x: 30.0, y: 0.0 }, max: Point2 { x: 32.0, y: 10.0 } }, 50.0)
            else {
                unreachable!("a ring is a revolve")
            };
            ask.combine = Combine::Cut;
            k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, Work::Revolve(ask), Intent::RemovesVolumeInside))
        },
        body: OUT,
        expect: Expect::Refused { reason: "NothingRemoved" },
    }
}

/// The row "a sweep of a 2 square along 10 mm".
fn a_sweep_of_a_2_square_along_10_mm() -> Row {
    Row {
        name: "a sweep of a 2 square along 10 mm",
        kind: OpKind::Sweep,
        run: |k| {
            let side = Frame3 { origin: Point3 { x: 0.0, y: 0.0, z: 0.0 }, x: Unit3::X, y: Unit3::Z };
            let line = Curve::Line(Segment2 { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 0.0, y: 10.0 } });
            let path = PlacedWire { plane: side, wire: encode_curves(&[line]) };
            let profiles =
                on_table(rectangle(Span2 { min: Point2 { x: -1.0, y: -1.0 }, max: Point2 { x: 1.0, y: 1.0 } }));
            let work = Work::Sweep(SweepAsk { profiles, path: SweepPath::Sketch { path }, combine: Combine::NewBody });
            k.apply(Ask::new_body(OUT, work))
        },
        body: OUT,
        expect: Expect::Volume { mm3: 40.0, within: 1e-6 },
    }
}

/// The row "a ruled loft between two squares is a block".
fn a_ruled_loft_between_two_squares_is_a_block() -> Row {
    Row {
        name: "a ruled loft between two squares is a block",
        kind: OpKind::Loft,
        run: |k| {
            let square = || rectangle(Span2 { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: 10.0, y: 10.0 } });
            let at = |z: f64| Frame3 { origin: Point3 { x: 0.0, y: 0.0, z }, x: Unit3::X, y: Unit3::Y };
            let sections =
                vec![PlacedWire { plane: at(0.0), wire: square() }, PlacedWire { plane: at(10.0), wire: square() }];
            let result = LoftResult::Solid { combine: Combine::NewBody };
            k.apply(Ask::new_body(OUT, Work::Loft(LoftAsk { sections, walls: LoftWalls::Ruled, result, path: None })))
        },
        body: OUT,
        expect: Expect::Volume { mm3: 1000.0, within: 1e-6 },
    }
}

/// The row "a sphere primitive".
fn a_sphere_primitive() -> Row {
    Row {
        name: "a sphere primitive",
        kind: OpKind::Primitive,
        run: |k| {
            let shape = PrimitiveShape::Sphere { radius: Length::mm(5.0) };
            let work =
                Work::Primitive(PrimitiveAsk { shape, placement: Placement::IDENTITY, combine: Combine::NewBody });
            k.apply(Ask::new_body(OUT, work))
        },
        body: OUT,
        expect: Expect::Volume { mm3: 4.0 / 3.0 * PI * 125.0, within: 1e-6 },
    }
}

/// The kind of what landed as `body`.
fn kind_of(k: &Kernel, body: u64) -> BodyKind {
    let answer = k.ask(&Question::Kind { body: BodyKey::from_bits(body) });
    if let Answer::Kind(kind) = answer { kind } else { panic!("a kind question answered {answer:?}") }
}

#[test]
fn every_work_variant_lands_its_volume_or_its_refusal() {
    let mut faults = Vec::new();
    for row in rows() {
        let mut k = Kernel::new();
        let outcome = (row.run)(&mut k);
        let fault = match (&row.expect, outcome) {
            (Expect::Refused { reason }, Err(refusal)) if tag(&refusal.reason) == *reason => None,
            (Expect::Refused { reason }, other) => Some(format!("expected {reason}, got {other:?}")),
            (_, Err(refusal)) => Some(format!("refused: {refusal:?}")),
            (Expect::Volume { mm3, within }, Ok(_)) => {
                let got = k.volume(row.body);
                (!near(got, Within { expected: *mm3, tolerance: *within }))
                    .then(|| format!("volume {got}, expected {mm3}"))
            }
            (Expect::Between { least, most }, Ok(_)) => {
                let got = k.volume(row.body);
                (got < *least || got > *most).then(|| format!("volume {got}, expected {least}..{most}"))
            }
            (Expect::Sheet, Ok(_)) => {
                let kind = kind_of(&k, row.body);
                (kind != BodyKind::Sheet).then(|| format!("a {kind:?}, expected a sheet"))
            }
        };
        if let Some(fault) = fault {
            faults.push(format!("{}: {fault}", row.name));
        }
    }
    assert!(faults.is_empty(), "rows that did not land as expected:\n{}", faults.join("\n"));
}

#[test]
fn every_work_variant_has_a_row_of_the_matrix() {
    let rows: BTreeSet<OpKind> = rows().iter().map(|r| r.kind).collect();
    let builds: BTreeSet<OpKind> = OpKind::BUILDS.iter().copied().collect();
    let missing: Vec<_> = builds.difference(&rows).collect();
    assert!(missing.is_empty(), "work variants with no row: {missing:?}");
}

#[test]
fn a_trial_answers_as_the_build_and_lands_nothing() {
    let mut k = Kernel::new();
    with_block(&mut k);
    let edge = k.edge(BLOCK, Point3 { x: 10.0, y: 5.0, z: 10.0 });
    let tried = k
        .trial(Ask::on(Lands { body: OUT, from: BLOCK }, fillet(vec![edge], 1.0), Intent::ChangesFaces))
        .expect("the trial");
    let landed = k
        .apply(Ask::on(Lands { body: OUT, from: BLOCK }, fillet(vec![edge], 1.0), Intent::ChangesFaces))
        .expect("the build");
    assert_eq!(tried.built, landed.built, "the trial and the build gave different meshes");
    let refused = k.trial(Ask::on(
        Lands { body: 12, from: BLOCK },
        hole(2.0, Point3 { x: 50.0, y: 50.0, z: 10.0 }),
        Intent::RemovesVolumeInside,
    ));
    assert!(refused.is_err(), "a trial of a hole off the face was not refused");
    let held = k.session().save_bodies(&[BodyKey::from_bits(12)]);
    assert!(held.is_err(), "a trial landed a body");
}
