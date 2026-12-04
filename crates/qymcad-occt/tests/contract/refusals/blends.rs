//! The rows of the table of refusals that a blend reaches: a rounding past what its faces hold, a corner set back
//! nearer than its radius, a bevel too big, two radii or two sizes along one chain, a chord across faces meeting
//! smoothly, a chord turned past its faces, a mitre not built, a reference face apart, an angle past the faces, a
//! blend not built.

use super::*;
use crate::contract::body::a_rounding_of_two_legs_lays_its_first_leg_on_the_face_asked as two_legs;

/// Two edges going on tangent from one another: the top front line of a block of 10 and the arc of the rounding R3 of
/// its upright edge beside it.
struct Chain {
    line: NameId,
    arc: NameId,
}

/// The block of 10 with its upright edge at (10, 0) rounded R3 as body [`OBTUSE`], and the [`Chain`] of its top.
fn tangent_chain(k: &mut Kernel) -> Chain {
    k.block(BLOCK, 10.0, Point3::ORIGIN);
    let upright = k.edge(BLOCK, Point3 { x: 10.0, y: 0.0, z: 5.0 });
    let round = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: vec![upright] },
        radius: FilletRadius::Constant { radius: Length::mm(3.0) },
        chain: qymcad_kernel_port::ChainReach::Asked,
        corner: qymcad_kernel_port::FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    });
    k.apply(Ask::on(Lands { body: OBTUSE, from: BLOCK }, round, Intent::ChangesFaces)).expect("the upright rounded");
    let half = std::f64::consts::FRAC_1_SQRT_2;
    Chain {
        line: k.edge(OBTUSE, Point3 { x: 3.5, y: 0.0, z: 10.0 }),
        arc: k.edge(OBTUSE, Point3 { x: 7.0 + 3.0 * half, y: 3.0 - 3.0 * half, z: 10.0 }),
    }
}

/// The slot of the table of a blend stopping inside a tangent chain, as body [`OBTUSE`], its top cut off by a plane
/// leaning 10 deg about X through z = 7 over y = 0: the top rim is a tangent chain whose faces meet at 100 deg along
/// the low line y = -5, 80 deg along the high one and between along the arcs. The low line is given back.
fn leaning_slot(k: &mut Kernel) -> NameId {
    use crate::contract::body::a_blend_stopping_inside_a_tangent_chain_is_cut_square_or_refused_in_words::slot;
    k.apply(Ask::new_body(BLOCK, slot())).expect("the slot");
    let lean = Angle::degrees(10.0);
    let turn = Placement::about_line(AxisLine { origin: Point3::ORIGIN, direction: Unit3::X }, lean);
    let above = Placement {
        rotation: turn.rotation,
        shift: Vec3 { x: -20.0, y: -20.0 * lean.cos(), z: 7.0 - 20.0 * lean.sin() },
    };
    let size = qymcad_kernel_port::BlockSize { x: Length::mm(60.0), y: Length::mm(40.0), z: Length::mm(20.0) };
    let cut = Work::Primitive(PrimitiveAsk {
        shape: PrimitiveShape::Block { size },
        placement: above,
        combine: Combine::Cut,
    });
    k.apply(Ask::on(Lands { body: OBTUSE, from: BLOCK }, cut, Intent::RemovesVolumeInside))
        .expect("the top cut leaning");
    k.edge(OBTUSE, Point3 { x: 10.0, y: -5.0, z: 7.0 - 5.0 * lean.sin() / lean.cos() })
}

/// The rows of the blends.
pub(super) fn rows() -> Vec<Row> {
    let mut rows = roundings();
    rows.extend(full_rounds());
    rows.extend(chords());
    rows.extend(bevels());
    rows
}

/// The rows a full round reaches.
fn full_rounds() -> Vec<Row> {
    vec![Row {
        reason: "FullRoundNotFound",
        run: |k| {
            // the top of a cylinder has no two flat sides running its way
            let rod = crate::contract::fixture::rod_at(
                crate::contract::fixture::Rod { radius: 5.0, height: 10.0 },
                Point3::ORIGIN,
                Combine::NewBody,
            );
            k.apply(Ask::new_body(BLOCK, rod))?;
            let rim = k.edge(BLOCK, Point3 { x: -5.0, y: 0.0, z: 10.0 });
            k.apply(Ask::on(
                Lands { body: OUT, from: BLOCK },
                Work::Fillet(FilletAsk {
                    spans: Vec::new(),
                    partial: qymcad_kernel_port::FilletPartial::Whole,
                    overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                    edges: EdgeChoice::Named { edges: vec![rim] },
                    radius: FilletRadius::FullRound,
                    chain: qymcad_kernel_port::ChainReach::Asked,
                    corner: qymcad_kernel_port::FilletCorner::Ball,
                    section: qymcad_kernel_port::FilletSection::Circular,
                    turned: Vec::new(),
                }),
                Intent::ChangesFaces,
            ))
        },
    }]
}

/// The rows a rounding reaches.
fn roundings() -> Vec<Row> {
    vec![
        Row {
            reason: "FilletRadiusTooBig",
            run: |k| {
                with_block(k);
                let edge = k.edge(BLOCK, Point3 { x: 10.0, y: 5.0, z: 10.0 });
                k.apply(Ask::on(
                    Lands { body: OUT, from: BLOCK },
                    // kept on its surface at R50 the cylinder, its axis at (x -40, z -40), passes 6.6 outside the
                    // cube's nearest edge and leaves nothing of it; kept on its edge it rolls on the far edges
                    crate::contract::cross_shapes::on_surface(fillet(EdgeChoice::Named { edges: vec![edge] }, 50.0)),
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
                    spans: Vec::new(),
                    partial: qymcad_kernel_port::FilletPartial::Whole,
                    overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                    edges: EdgeChoice::Named { edges },
                    radius: FilletRadius::Constant { radius: Length::mm(3.0) },
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::FilletCorner::Setback { distance: Length::mm(2.0) },
                    section: qymcad_kernel_port::FilletSection::Circular,
                    turned: Vec::new(),
                });
                k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::ChangesFaces))
            },
        },
        Row {
            reason: "FilletRadiiAlongOneChain",
            run: |k| {
                // given R1 and R2 the line and the arc are one contour of two radii
                let Chain { line, arc } = tangent_chain(k);
                let work = Work::Fillet(FilletAsk {
                    spans: Vec::new(),
                    partial: qymcad_kernel_port::FilletPartial::Whole,
                    overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                    edges: EdgeChoice::Named { edges: vec![line, arc] },
                    radius: FilletRadius::PerEdge {
                        default: Length::mm(1.0),
                        sets: vec![
                            qymcad_kernel_port::EdgeRadius { edges: vec![line], radius: Length::mm(1.0) },
                            qymcad_kernel_port::EdgeRadius { edges: vec![arc], radius: Length::mm(2.0) },
                        ],
                    },
                    chain: qymcad_kernel_port::ChainReach::Asked,
                    corner: qymcad_kernel_port::FilletCorner::Ball,
                    section: qymcad_kernel_port::FilletSection::Circular,
                    turned: Vec::new(),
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
    ]
}

/// The rows of a rounding by a chord: across faces meeting smoothly, turned past its faces.
fn chords() -> Vec<Row> {
    vec![
        Row {
            reason: "ChordFacesTangent",
            run: |k| {
                // where two cylinders of one radius cross, their faces meet tangent at the ends of each edge
                let at =
                    crate::contract::fixture::tee(k, crate::contract::fixture::TeeAt { upright: BLOCK, tee: OBTUSE });
                let edge = k.edge(OBTUSE, at);
                let work = Work::Fillet(FilletAsk {
                    spans: Vec::new(),
                    partial: qymcad_kernel_port::FilletPartial::Whole,
                    overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                    edges: EdgeChoice::Named { edges: vec![edge] },
                    radius: FilletRadius::Chord { width: Length::mm(2.0) },
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::FilletCorner::Ball,
                    section: qymcad_kernel_port::FilletSection::Circular,
                    turned: Vec::new(),
                });
                k.apply(Ask::on(Lands { body: OUT, from: OBTUSE }, work, Intent::ChangesFaces))
            },
        },
        Row {
            reason: "ChordTiltPastFaces",
            run: |k| {
                // a chord across the right angle of the top front edge turned 50 deg from its middle: the front
                // would take 4 sin(45 deg - 50 deg) < 0, no leg on it
                k.block(BLOCK, 10.0, Point3::ORIGIN);
                let edge = k.edge(BLOCK, Point3 { x: 5.0, y: 0.0, z: 10.0 });
                let work = two_legs::rounding(edge, two_legs::tilted(50.0), Vec::new());
                k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::ChangesFaces))
            },
        },
    ]
}

/// The rows a bevel reaches.
fn bevels() -> Vec<Row> {
    vec![
        Row {
            reason: "ChamferTooBig",
            run: |k| {
                with_block(k);
                let edge = k.edge(BLOCK, Point3 { x: 10.0, y: 5.0, z: 10.0 });
                let work = Work::Chamfer(ChamferAsk {
                    overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                    edges: EdgeChoice::Named { edges: vec![edge] },
                    size: ChamferSize::Equal { leg: Length::mm(20.0) },
                    sets: Vec::new(),
                    turned: Vec::new(),
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::ChamferCorner::Flat,
                });
                k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::ChangesFaces))
            },
        },
        mitre_not_built(),
        Row {
            reason: "ChamferSizesAlongOneChain",
            run: |k| {
                // given legs of 1 and 2 the line and the arc are one chain of two sizes
                let Chain { line, arc } = tangent_chain(k);
                let leg = |d: f64| ChamferSize::Equal { leg: Length::mm(d) };
                let work = Work::Chamfer(ChamferAsk {
                    overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                    edges: EdgeChoice::Named { edges: vec![line, arc] },
                    size: leg(1.0),
                    sets: vec![qymcad_kernel_port::EdgeChamfer { edges: vec![arc], size: leg(2.0) }],
                    turned: Vec::new(),
                    chain: qymcad_kernel_port::ChainReach::Asked,
                    corner: qymcad_kernel_port::ChamferCorner::Flat,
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
                    overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                    edges: EdgeChoice::Named { edges: vec![edge] },
                    size: ChamferSize::TwoLegs {
                        first: Length::mm(1.0),
                        second: Length::mm(3.0),
                        from: ReferenceFace::Face { face: bottom },
                    },
                    sets: Vec::new(),
                    turned: Vec::new(),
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
                    overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                    edges: EdgeChoice::Named { edges: vec![edge] },
                    size: ChamferSize::Equal { leg: Length::mm(3.0) },
                    sets: Vec::new(),
                    turned: Vec::new(),
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::ChamferCorner::Flat,
                });
                k.apply(Ask::on(Lands { body: OBTUSE, from: BLOCK }, first, Intent::ChangesFaces))
                    .expect("the first bevel");
                let obtuse = k.edge(OBTUSE, Point3 { x: 5.0, y: 3.0, z: 10.0 });
                let work = Work::Chamfer(ChamferAsk {
                    overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                    edges: EdgeChoice::Named { edges: vec![obtuse] },
                    size: ChamferSize::LegAndAngle {
                        leg: Length::mm(1.0),
                        angle: Angle::degrees(50.0),
                        from: ReferenceFace::FirstSide,
                    },
                    sets: Vec::new(),
                    turned: Vec::new(),
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::ChamferCorner::Flat,
                });
                k.apply(Ask::on(Lands { body: OUT, from: OBTUSE }, work, Intent::ChangesFaces))
            },
        },
    ]
}

/// The row of a mitre not built: a corner where one edge is a piece of an ellipse.
fn mitre_not_built() -> Row {
    Row {
        reason: "ChamferMitreNotBuilt",
        run: |k| {
            // a block of 20 within a cylinder R25, cut by the plane x + z = 37: at the corner on its top where the
            // slope meets the round face, one of the three edges is a piece of an ellipse, neither straight nor an
            // arc round the axis of its faces
            let block = crate::contract::fixture::block_at(
                Vec3 { x: 20.0, y: 20.0, z: 20.0 },
                Point3::ORIGIN,
                Combine::NewBody,
            );
            k.apply(Ask::new_body(BLOCK, block)).expect("the block");
            let round = crate::contract::fixture::rod_at(
                crate::contract::fixture::Rod { radius: 25.0, height: 22.0 },
                Point3 { x: 0.0, y: 0.0, z: -1.0 },
                Combine::Intersect,
            );
            k.apply(Ask::on(Lands { body: OBTUSE, from: BLOCK }, round, Intent::KeepsVolumeInside))
                .expect("the block within the cylinder");
            let plane = qymcad_math::Plane {
                origin: Point3 { x: 17.0, y: 0.0, z: 20.0 },
                normal: Vec3 { x: 1.0, y: 0.0, z: 1.0 }.unit().expect("the normal"),
            };
            let split = Work::SplitBody(SplitAsk { plane });
            let pieces = Intent::SplitsInto { pieces: PieceCount::of(2) };
            k.apply(Ask::on(Lands { body: 4, from: OBTUSE }, split, pieces)).expect("the split");
            let lower =
                Work::TakeSolid(TakeSolidAsk { solid: SolidIndex { index: 0 }, pieces: PiecesTaken::AsCarried });
            k.apply(Ask::on(Lands { body: 5, from: 4 }, lower, Intent::ChangesFaces)).expect("the slope");
            let corner = [
                Point3 { x: 17.0, y: 9.17, z: 20.0 },
                Point3 { x: 16.008, y: 19.203, z: 20.0 },
                Point3 { x: 18.58, y: 16.73, z: 18.42 },
            ];
            let work = Work::Chamfer(ChamferAsk {
                overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                edges: EdgeChoice::Named { edges: corner.iter().map(|at| k.edge(5, *at)).collect() },
                size: ChamferSize::Equal { leg: Length::mm(1.0) },
                sets: Vec::new(),
                turned: Vec::new(),
                chain: qymcad_kernel_port::ChainReach::Tangent,
                corner: qymcad_kernel_port::ChamferCorner::Mitre,
            });
            k.apply(Ask::on(Lands { body: OUT, from: 5 }, work, Intent::ChangesFaces))
        },
    }
}

/// THE STOP OF A LEANING SLOT IS CUT FLAT ACROSS THE LINE WHATEVER WAY THE ROUNDING RUNS OFF: the low line rounded
/// alone stops inside the chain of the rim, whose angle runs 80 to 100 deg - rolled along an edge, kept to the surface
/// or left to choose, R0.5 to R2.5 (within what the slot's faces hold), it lands sound with both its ends cut by planes
/// across the line (normals along X), as a blend stopped inside its chain is in a pro-CAD; the angle varying along the
/// chain is no reason to refuse it.
#[test]
fn the_stop_of_a_leaning_slot_is_cut_flat_across_the_line_whatever_way_the_rounding_runs_off() {
    use qymcad_kernel_port::{BlendOverflow, SurfaceKind, Validity};
    let mut off = Vec::new();
    for overflow in [BlendOverflow::KeepEdge, BlendOverflow::KeepSurface, BlendOverflow::Auto] {
        for radius in [0.5, 1.0, 2.5] {
            let mut k = Kernel::new();
            let low = leaning_slot(&mut k);
            let before: Vec<_> = k.faces(OBTUSE).into_iter().map(|f| f.name).collect();
            let got = k.apply(Ask::on(
                Lands { body: OUT, from: OBTUSE },
                Work::Fillet(FilletAsk {
                    spans: Vec::new(),
                    partial: qymcad_kernel_port::FilletPartial::Whole,
                    overflow,
                    edges: EdgeChoice::Named { edges: vec![low] },
                    radius: FilletRadius::Constant { radius: Length::mm(radius) },
                    chain: qymcad_kernel_port::ChainReach::Asked,
                    corner: qymcad_kernel_port::FilletCorner::Ball,
                    section: qymcad_kernel_port::FilletSection::Circular,
                    turned: Vec::new(),
                }),
                Intent::ChangesFaces,
            ));
            if let Err(refused) = &got {
                off.push(format!("{overflow:?} R{radius}: refused {:?}", refused.reason));
                continue;
            }
            let sound = k.ask(&qymcad_kernel_port::Question::Validity { body: BodyKey::from_bits(OUT) });
            if !matches!(sound, qymcad_kernel_port::Answer::Validity(Validity::Sound)) {
                off.push(format!("{overflow:?} R{radius}: {sound:?}"));
            }
            // the ends: new plane faces across the line
            let ends = k
                .faces(OUT)
                .into_iter()
                .filter(|f| {
                    !before.contains(&f.name) && f.kind == SurfaceKind::Plane && f.normal.get().x.abs() > 1.0 - 1e-9
                })
                .count();
            if ends != 2 {
                off.push(format!("{overflow:?} R{radius}: {ends} flat ends across the line, not 2"));
            }
        }
    }
    assert!(off.is_empty(), "{off:#?}");
}
