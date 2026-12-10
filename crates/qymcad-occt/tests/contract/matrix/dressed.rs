//! The rows of the matrix for the work that dresses a body: fillets, chamfers, holes, a helical groove, a shell, a
//! thickening and a draft.

use super::*;

/// The row "a fillet of one edge of the block".
pub(super) fn a_fillet_of_one_edge_of_the_block() -> Row {
    Row {
        name: "a fillet of one edge of the block",
        kind: OpKind::Fillet,
        run: |k| {
            with_block(k);
            let edge = k.edge(BLOCK, Point3 { x: 10.0, y: 5.0, z: 10.0 });
            k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, fillet(vec![edge], 1.0), Intent::ChangesFaces))
        },
        body: OUT,
        expect: Expect::Volume { mm3: 1000.0 - 10.0 * (1.0 - PI / 4.0), within: 1e-6 },
    }
}

/// The row "a fillet of two legs 2 on the top and 4 down the side": the section a quarter of an ellipse of half-axes the
/// legs, the block losing what it leaves of their rectangle along the 10 of the edge.
pub(super) fn a_fillet_of_two_legs_2_on_the_top_and_4_down_the_side() -> Row {
    Row {
        name: "a fillet of two legs 2 on the top and 4 down the side",
        kind: OpKind::Fillet,
        run: |k| {
            with_block(k);
            let edge = k.edge(BLOCK, Point3 { x: 10.0, y: 5.0, z: 10.0 });
            let from = qymcad_kernel_port::ReferenceFace::Face { face: top(k) };
            let radius = FilletRadius::TwoLegs { first: Length::mm(2.0), second: Length::mm(4.0), from };
            let Work::Fillet(ask) = fillet(vec![edge], 1.0) else { unreachable!("a fillet") };
            let work = Work::Fillet(FilletAsk { radius, ..ask });
            k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::ChangesFaces))
        },
        body: OUT,
        // walked and approximated, not laid exact as the arc of one radius between planes is: 3.4e-6 mm^3 off
        expect: Expect::Volume { mm3: 1000.0 - 10.0 * 2.0 * 4.0 * (1.0 - PI / 4.0), within: 1e-4 },
    }
}

/// The row "two fillets meeting across the top at their limiting size".
pub(super) fn two_fillets_meeting_across_the_top_at_their_limiting_size() -> Row {
    Row {
        name: "two fillets meeting across the top at their limiting size",
        kind: OpKind::Fillet,
        run: |k| {
            with_block(k);
            let edges = vec![
                k.edge(BLOCK, Point3 { x: 0.0, y: 5.0, z: 10.0 }),
                k.edge(BLOCK, Point3 { x: 10.0, y: 5.0, z: 10.0 }),
            ];
            k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, fillet(edges, 5.0), Intent::ChangesFaces))
        },
        body: OUT,
        expect: Expect::Volume { mm3: 1000.0 - 2.0 * 10.0 * 25.0 * (1.0 - PI / 4.0), within: 1e-2 },
    }
}

/// The row "a fillet of the rim of a cylinder, across the seam of its side".
pub(super) fn a_fillet_of_the_rim_of_a_cylinder_across_the_seam_of_its_side() -> Row {
    Row {
        name: "a fillet of the rim of a cylinder, across the seam of its side",
        kind: OpKind::Fillet,
        run: |k| {
            k.cylinder(CYLINDER);
            let rim = k.edge(CYLINDER, Point3 { x: 5.0, y: 0.0, z: 10.0 });
            k.apply(Ask::on(Lands { body: OUT, from: CYLINDER }, fillet(vec![rim], 1.0), Intent::ChangesFaces))
        },
        body: OUT,
        expect: Expect::Volume {
            mm3: cylinder_volume() - TAU * (5.0 - (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI)) * (1.0 - PI / 4.0),
            within: 1e-2,
        },
    }
}

/// The row "a chamfer of one edge of the block".
pub(super) fn a_chamfer_of_one_edge_of_the_block() -> Row {
    Row {
        name: "a chamfer of one edge of the block",
        kind: OpKind::Chamfer,
        run: |k| {
            with_block(k);
            let edge = k.edge(BLOCK, Point3 { x: 10.0, y: 5.0, z: 10.0 });
            let work = Work::Chamfer(ChamferAsk {
                overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                edges: EdgeChoice::Named { edges: vec![edge] },
                size: ChamferSize::Equal { leg: Length::mm(1.0) },
                sets: Vec::new(),
                turned: Vec::new(),
                chain: qymcad_kernel_port::ChainReach::Tangent,
                corner: qymcad_kernel_port::ChamferCorner::Flat,
                partial: qymcad_kernel_port::FilletPartial::Whole,
                spans: Vec::new(),
            });
            k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::ChangesFaces))
        },
        body: OUT,
        expect: Expect::Volume { mm3: 995.0, within: 1e-6 },
    }
}

/// The row "a chamfer of the rim of a cylinder".
pub(super) fn a_chamfer_of_the_rim_of_a_cylinder() -> Row {
    Row {
        name: "a chamfer of the rim of a cylinder",
        kind: OpKind::Chamfer,
        run: |k| {
            k.cylinder(CYLINDER);
            let rim = k.edge(CYLINDER, Point3 { x: 5.0, y: 0.0, z: 10.0 });
            let work = Work::Chamfer(ChamferAsk {
                overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                edges: EdgeChoice::Named { edges: vec![rim] },
                size: ChamferSize::Equal { leg: Length::mm(1.0) },
                sets: Vec::new(),
                turned: Vec::new(),
                chain: qymcad_kernel_port::ChainReach::Tangent,
                corner: qymcad_kernel_port::ChamferCorner::Flat,
                partial: qymcad_kernel_port::FilletPartial::Whole,
                spans: Vec::new(),
            });
            k.apply(Ask::on(Lands { body: OUT, from: CYLINDER }, work, Intent::ChangesFaces))
        },
        body: OUT,
        expect: Expect::Volume { mm3: cylinder_volume() - TAU * (5.0 - 1.0 / 3.0) * 0.5, within: 1e-3 },
    }
}

/// The row "a hole through the block".
pub(super) fn a_hole_through_the_block() -> Row {
    Row {
        name: "a hole through the block",
        kind: OpKind::Hole,
        run: |k| {
            with_block(k);
            k.apply(Ask::on(
                Lands { body: OUT, from: BLOCK },
                hole(2.0, Point3 { x: 5.0, y: 5.0, z: 10.0 }),
                Intent::RemovesVolumeInside,
            ))
        },
        body: OUT,
        expect: Expect::Volume { mm3: 1000.0 - PI * 10.0, within: 1e-6 },
    }
}

/// The row "#314 a hole shifted off its face cuts nothing and is refused".
pub(super) fn a_hole_shifted_off_its_face_cuts_nothing_and_is_refused() -> Row {
    Row {
        name: "#314 a hole shifted off its face cuts nothing and is refused",
        kind: OpKind::Hole,
        run: |k| {
            with_block(k);
            k.apply(Ask::on(
                Lands { body: OUT, from: BLOCK },
                hole(2.0, Point3 { x: 50.0, y: 50.0, z: 10.0 }),
                Intent::RemovesVolumeInside,
            ))
        },
        body: OUT,
        expect: Expect::Refused { reason: "NothingRemoved" },
    }
}

/// The row "#302 a hole wider than its 20 mm face takes the whole block and is refused".
pub(super) fn a_hole_wider_than_its_20_mm_face_takes_the_whole_block_and_is_refused() -> Row {
    Row {
        name: "#302 a hole wider than its 20 mm face takes the whole block and is refused",
        kind: OpKind::Hole,
        run: |k| {
            k.block(BLOCK, 20.0, Point3 { x: 0.0, y: 0.0, z: 0.0 });
            k.apply(Ask::on(
                Lands { body: OUT, from: BLOCK },
                hole(40.0, Point3 { x: 10.0, y: 10.0, z: 20.0 }),
                Intent::RemovesVolumeInside,
            ))
        },
        body: OUT,
        expect: Expect::Refused { reason: "EmptyResult" },
    }
}

/// The row "a helical groove in a cylinder takes material out".
pub(super) fn a_helical_groove_in_a_cylinder_takes_material_out() -> Row {
    Row {
        name: "a helical groove in a cylinder takes material out",
        kind: OpKind::Helical,
        run: |k| {
            k.cylinder(CYLINDER);
            let side = |from: Point2, to: Point2| Curve::Line(Segment2 { from, to });
            let (a, b, c) = (Point2 { x: -0.4, y: -0.5 }, Point2 { x: 0.4, y: -0.5 }, Point2 { x: 0.0, y: 0.2 });
            let work = Work::Helical(HelicalAsk {
                axis: AxisLine { origin: Point3 { x: 0.0, y: 0.0, z: 0.0 }, direction: Unit3::Z },
                radius: Length::mm(5.0),
                profile: encode_curves(&[side(a, b), side(b, c), side(c, a)]),
                pitch: HelixPitch { lead: Length::mm(2.0), starts: 1, hand: Hand::Right },
                run: HelixRun { length: Length::mm(6.0), lead_in: Length::mm(0.0), lead_out: Length::mm(0.0) },
                kind: HelixKind::Groove,
                crest_relief: Length::mm(0.0),
            });
            k.apply(Ask::on(Lands { body: OUT, from: CYLINDER }, work, Intent::RemovesVolumeInside))
        },
        body: OUT,
        expect: Expect::Between { least: cylinder_volume() - 100.0, most: cylinder_volume() - 1e-3 },
    }
}

/// The row "a shell of the block open at the top".
pub(super) fn a_shell_of_the_block_open_at_the_top() -> Row {
    Row {
        name: "a shell of the block open at the top",
        kind: OpKind::Shell,
        run: |k| {
            with_block(k);
            let open = vec![top(k)];
            let work = Work::Shell(ShellAsk {
                reach: qymcad_kernel_port::ChainReach::Asked,
                thickness: Length::mm(1.0),
                side: ShellSide::Inward,
                open,
            });
            k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::RemovesVolumeInside))
        },
        body: OUT,
        expect: Expect::Volume { mm3: 1000.0 - 8.0 * 8.0 * 9.0, within: 1e-6 },
    }
}

/// The row "the top of the block thickened by 2 into the block itself".
pub(super) fn the_top_of_the_block_thickened_by_2_into_the_block_itself() -> Row {
    Row {
        name: "the top of the block thickened by 2 into the block itself",
        kind: OpKind::Thicken,
        run: |k| {
            with_block(k);
            let face = top(k);
            let join = PlateJoin::Into { body: BodyKey::from_bits(BLOCK) };
            let work = Work::Thicken(ThickenAsk { face, thickness: Length::mm(2.0), join });
            k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::AddsVolume))
        },
        body: OUT,
        expect: Expect::Volume { mm3: 1200.0, within: 1e-6 },
    }
}

/// The row "#301 a plate grown into the body adds nothing and is refused".
pub(super) fn a_plate_grown_into_the_body_adds_nothing_and_is_refused() -> Row {
    Row {
        name: "#301 a plate grown into the body adds nothing and is refused",
        kind: OpKind::Thicken,
        run: |k| {
            with_block(k);
            let face = top(k);
            let join = PlateJoin::Into { body: BodyKey::from_bits(BLOCK) };
            let work = Work::Thicken(ThickenAsk { face, thickness: Length::mm(-2.0), join });
            k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::AddsVolume))
        },
        body: OUT,
        expect: Expect::Refused { reason: "NothingAdded" },
    }
}

/// The row "a side of the block drafted by 5 deg".
pub(super) fn a_side_of_the_block_drafted_by_5_deg() -> Row {
    Row {
        name: "a side of the block drafted by 5 deg",
        kind: OpKind::Draft,
        run: |k| {
            with_block(k);
            let side = k.face(BLOCK, Vec3 { x: 1.0, y: 0.0, z: 0.0 }, Point3 { x: 10.0, y: 5.0, z: 5.0 });
            let work = Work::Draft(DraftAsk {
                faces: vec![side],
                angle: Angle::degrees(5.0),
                pull: Unit3::Z,
                neutral: level(0.0),
            });
            k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::ChangesFaces))
        },
        body: OUT,
        expect: Expect::Between { least: 900.0, most: 1100.0 },
    }
}
