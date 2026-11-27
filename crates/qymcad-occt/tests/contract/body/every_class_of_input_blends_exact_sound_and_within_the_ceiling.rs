//! EVERY CLASS OF INPUT BLENDS EXACT, SOUND AND WITHIN THE CEILING, and blends the same twice: a table of the classes a
//! blend meets that the other probes leave out - a corner of three roundings and of three bevels, an edge of a body
//! made by a union across the seam of its blocks, a concave edge a union laid, the rim of a cylinder on its seam, a
//! size of a hundredth, a rounding as thick as its wall and two meeting at its middle - each against the volume worked
//! out, the body sound, its tolerance under the ceiling, and the same blend asked again landing the same volume to the
//! bit.

use std::f64::consts::PI;

use qymcad_curve2::{Curve, Segment2};
use qymcad_kernel_port::{
    Answer, BodyKey, Combine, EdgeChoice, EdgeRadius, FaceInfo, FilletRadius, Intent, NameId, Question, SurfaceKind,
    Validity, Work,
};
use qymcad_math::{Length, Point2, Point3, Vec3, tol};

use crate::contract::body::a_blend_stopping_inside_a_tangent_chain_is_cut_square_or_refused_in_words::slot;
use crate::contract::cross_shapes::{chamfer, fillet, on_surface};
use crate::contract::fixture::{Ask, Kernel, Lands, Rod, block_at, block_work, rod_at};
use crate::contract::kit::{prism, wire};

/// The body blended.
const BODY: u64 = 1;
/// The blend, and its second asking.
const OUT: u64 = 2;
const AGAIN: u64 = 3;
/// The bodies a union is made of.
const LOWER: u64 = 4;

/// How far the volume of a blend may stand off the volume worked out, as a share of it.
const SHARE_OFF: f64 = 1e-7;

/// A body of the table.
#[derive(Clone, Copy, Debug)]
enum Body {
    /// A block of 10 on the origin.
    Block,
    /// Two blocks of 10 stacked by a union: a body 10 x 10 x 20 whose upright edges cross the seam of the two.
    Stacked,
    /// A plate 20 x 20 x 10 on the origin with a block of 10 united on its top at (5, 5, 10).
    Bossed,
    /// A cylinder of radius 5 and height 10 on the origin.
    Cylinder,
    /// A plate 20 x 20 x 10 on the origin with a pocket 10 x 10 x 5 sunk into its top at (5, 5): its concave corners.
    Pocketed,
    /// A wall 20 x 20 x 2 on the origin, as thin as a rounding of its edge.
    Wall,
    /// A tube of radii 10 and 8, 10 high, on the origin.
    Tube,
    /// A block of 10 with its upright edge at (10, 10) bevelled 0.5: the top edge of the bevel, 0.707 long, between
    /// the back and the right top edges, meeting each at 135 deg.
    Bevelled,
    /// A fin 0.5 x 10 x 10 on the origin: its top front edge 0.5 long.
    Fin,
    /// The slot of the tangent-chain probe: lines y = +-5 from x 0 to 20, half circles R5, 10 high.
    Slot,
    /// A ledge 20 long: a plate 9 thick with a lip 2 deep and 1 high along its top, a prism of an L along +Z.
    Ledge,
    /// A cylinder R10 10 high on the origin with a frustum R10 to R5, 10 high, united on its top: the circle of their
    /// joint at z = 10, its faces meeting at 180 deg less the half angle of the cone, atan(1/2).
    Coned,
}

/// The blend of a row.
#[derive(Clone, Copy, Debug)]
enum Blend {
    /// Rounded at this radius.
    Round(f64),
    /// Bevelled at this leg.
    Bevel(f64),
    /// Rounded at this radius, kept on the surface of its faces.
    RoundOnSurface(f64),
    /// Rounded at a radius of each edge, in the order of the edges of the row.
    Rounds(&'static [f64]),
}

/// One row: what it is, the body, the middles of the edges blended, the blend and the volume worked out.
#[derive(Clone, Copy, Debug)]
struct Row {
    name: &'static str,
    body: Body,
    at: &'static [Point3],
    blend: Blend,
    volume: f64,
}

/// The twelve edges of a block of 10.
const CUBE: &[Point3] = &[
    Point3 { x: 5.0, y: 0.0, z: 0.0 },
    Point3 { x: 5.0, y: 0.0, z: 10.0 },
    Point3 { x: 5.0, y: 10.0, z: 0.0 },
    Point3 { x: 5.0, y: 10.0, z: 10.0 },
    Point3 { x: 0.0, y: 5.0, z: 0.0 },
    Point3 { x: 0.0, y: 5.0, z: 10.0 },
    Point3 { x: 10.0, y: 5.0, z: 0.0 },
    Point3 { x: 10.0, y: 5.0, z: 10.0 },
    Point3 { x: 0.0, y: 0.0, z: 5.0 },
    Point3 { x: 0.0, y: 10.0, z: 5.0 },
    Point3 { x: 10.0, y: 0.0, z: 5.0 },
    Point3 { x: 10.0, y: 10.0, z: 5.0 },
];
/// The top front edge of the fin.
const FIN_TOP: &[Point3] = &[Point3 { x: 0.25, y: 0.0, z: 10.0 }];
/// The top edges of the bevelled corner: the back, the bevel's, the right.
const BEVELLED_TOP: &[Point3] =
    &[Point3 { x: 4.75, y: 10.0, z: 10.0 }, Point3 { x: 9.75, y: 9.75, z: 10.0 }, Point3 { x: 10.0, y: 4.75, z: 10.0 }];
/// The low line of the rim of the slot.
const SLOT_LOW: &[Point3] = &[Point3 { x: 10.0, y: -5.0, z: 10.0 }];
/// The top edge of the ledge, at the front of the lip.
const LEDGE_TOP: &[Point3] = &[Point3 { x: 0.0, y: 10.0, z: 10.0 }];

/// The radius of the cylinder of the coned body, and of the base of its frustum.
const CONED_RADIUS: f64 = 10.0;
/// The joint of the cylinder and the frustum of the coned body.
const CONED_JOINT: &[Point3] = &[Point3 { x: 0.0, y: CONED_RADIUS, z: 10.0 }];

/// THE CONED BODY WITH ITS JOINT ROUNDED `r`, by Pappus: the cylinder and the frustum (1000 pi + 1750 pi / 3) less the
/// section the rounding takes turned about the axis. In the section the two lines meet at the corner (10, 10) turning
/// phi = atan(1/2); the rounding takes the kite of the corner, the two tangent points and the centre (area
/// r^2 tan(phi/2)) less the sector of the centre between the tangent points (angle phi, the angles of the kite at the
/// tangent points right and at the corner pi - phi): area r^2 (tan(phi/2) - phi/2) - at a right angle 1 - pi/4 - its
/// centroid on the bisector of the corner, measured into the material from the corner.
fn coned_rounded(r: f64) -> f64 {
    let phi = 0.5_f64.atan();
    let centre = r / (phi / 2.0).cos();
    let tangent_point = r * (phi / 2.0).tan() * (phi / 2.0).sin();
    let kite = r * r * (phi / 2.0).tan();
    let kite_at = (centre + tangent_point) / 3.0;
    let sector_angle = phi;
    let sector = r * r * sector_angle / 2.0;
    let sector_at = centre - 4.0 * r * (sector_angle / 2.0).sin() / (3.0 * sector_angle);
    let taken = kite - sector;
    let taken_at = (kite * kite_at - sector * sector_at) / taken;
    // the bisector into the material: between the line down the cylinder (0, -1) and the line up the cone
    // (-sin, cos) of its half angle, its radial share
    let down = Vec3 { x: 0.0, y: -1.0, z: 0.0 };
    let up = Vec3 { x: -phi.sin(), y: phi.cos(), z: 0.0 };
    let bisector = (down + up).unit().map_or(0.0, |b| b.get().x);
    let radius_at = CONED_RADIUS + taken_at * bisector;
    let body = 1000.0 * PI + 1750.0 * PI / 3.0;
    body - 2.0 * PI * radius_at * taken
}

/// The share of the square of a radius a rounding of a right-angled edge takes across it.
const ROUND: f64 = 1.0 - PI / 4.0;

/// The three edges at the corner (10, 10, 10) of the block.
const CORNER: &[Point3] =
    &[Point3 { x: 5.0, y: 10.0, z: 10.0 }, Point3 { x: 10.0, y: 5.0, z: 10.0 }, Point3 { x: 10.0, y: 10.0, z: 5.0 }];
/// The upright edge at (10, 10) of the stacked blocks, 20 high across their seam.
const STACKED_UPRIGHT: &[Point3] = &[Point3 { x: 10.0, y: 10.0, z: 10.0 }];
/// The front edge where the block meets the top of the plate, 10 long.
const BOSS_ROOT: &[Point3] = &[Point3 { x: 10.0, y: 5.0, z: 10.0 }];
/// The top rim of the cylinder, its seam on it.
const RIM: &[Point3] = &[Point3 { x: -5.0, y: 0.0, z: 10.0 }];
/// The top front edge of the block.
const TOP_FRONT: &[Point3] = &[Point3 { x: 5.0, y: 0.0, z: 10.0 }];
/// The eight concave edges of the pocket: the four of its floor and its four uprights, meeting in concave corners.
const POCKET: &[Point3] = &[
    Point3 { x: 10.0, y: 5.0, z: 5.0 },
    Point3 { x: 15.0, y: 10.0, z: 5.0 },
    Point3 { x: 10.0, y: 15.0, z: 5.0 },
    Point3 { x: 5.0, y: 10.0, z: 5.0 },
    Point3 { x: 5.0, y: 5.0, z: 7.5 },
    Point3 { x: 15.0, y: 5.0, z: 7.5 },
    Point3 { x: 15.0, y: 15.0, z: 7.5 },
    Point3 { x: 5.0, y: 15.0, z: 7.5 },
];

/// The top front edge of the wall, and its bottom front edge.
const WALL_TOP: &[Point3] = &[Point3 { x: 10.0, y: 0.0, z: 2.0 }];
const WALL_BOTH: &[Point3] = &[Point3 { x: 10.0, y: 0.0, z: 2.0 }, Point3 { x: 10.0, y: 0.0, z: 0.0 }];

/// The rows of a wall as thin as its roundings.
fn walls() -> Vec<Row> {
    vec![
        Row {
            name: "the top front edge of a wall 2 thick rounded R2, as thick as the wall",
            body: Body::Wall,
            at: WALL_TOP,
            blend: Blend::Round(2.0),
            // the front face eaten whole: the rounding runs from the top down to the bottom edge
            volume: 800.0 - 20.0 * ROUND * 4.0,
        },
        Row {
            name: "both front edges of a wall 2 thick rounded R1, meeting at its middle",
            body: Body::Wall,
            at: WALL_BOTH,
            blend: Blend::Round(1.0),
            volume: 800.0 - 2.0 * 20.0 * ROUND,
        },
        Row {
            name: "both front edges of a wall 2 thick bevelled 1, meeting at its middle",
            body: Body::Wall,
            at: WALL_BOTH,
            blend: Blend::Bevel(1.0),
            volume: 800.0 - 2.0 * 20.0 * 0.5,
        },
    ]
}

/// The rows.
fn rows() -> Vec<Row> {
    let mut rows = class_rows();
    rows.extend(catalogue_rows());
    rows
}

/// THE CLASSES OF THE CATALOGUE: every edge of a block at a radius under and at half its side, a corner of three radii,
/// an edge shorter than its radius, a bevelled corner whose bevel is longer and shorter than the mitres need, the rim
/// of a slot through its smooth junctions, a lip kept on its surface and rolled along its back edge.
fn catalogue_rows() -> Vec<Row> {
    // the depth into each face of the centre of mass of a rounding's section, as a share of its radius
    let x = (10.0 - 3.0 * PI) / (3.0 * (4.0 - PI));
    let slot = 2000.0 + 250.0 * PI;
    let primitive = |u: f64| 0.5 * u * (9.0 - u * u).sqrt() + 4.5 * (u / 3.0).asin();
    let lip_arc = primitive(3.0) - primitive(1.0);
    let rounded = |r: f64| {
        let flat = 10.0 - 2.0 * r;
        flat.powi(3) + 6.0 * flat * flat * r + 3.0 * PI * r * r * flat + 4.0 / 3.0 * PI * r.powi(3)
    };
    let short = 0.5 * std::f64::consts::SQRT_2;
    vec![
        Row {
            name: "every edge of a block of 10 rounded R4",
            body: Body::Block,
            at: CUBE,
            blend: Blend::Round(4.0),
            volume: rounded(4.0),
        },
        Row {
            name: "every edge of a block of 10 rounded R5, half its side: a ball",
            body: Body::Block,
            at: CUBE,
            blend: Blend::Round(5.0),
            volume: rounded(5.0),
        },
        // measured on the stand of the class matrix: the patch of three radii has no closed form; the same in every
        // order of the edges
        Row {
            name: "a corner of roundings R1, R2 and R3 of a block of 10",
            body: Body::Block,
            at: CORNER,
            blend: Blend::Rounds(&[1.0, 2.0, 3.0]),
            volume: 971.071_844_178,
        },
        Row {
            name: "the top edge of a fin 0.5 thick rounded R2, shorter than its radius",
            body: Body::Fin,
            at: FIN_TOP,
            blend: Blend::Round(2.0),
            volume: 50.0 - 0.5 * ROUND * 4.0,
        },
        // the section along the path of its centre of mass, x r in from each face, mitred at the two corners of 135 deg
        Row {
            name: "the top edges of a bevelled corner rounded R0.5, the bevel's edge longer than the mitres need",
            body: Body::Bevelled,
            at: BEVELLED_TOP,
            blend: Blend::Round(0.5),
            volume: 998.75 - ROUND * 0.25 * (19.0 + short - 4.0 * x * 0.5 * (PI / 8.0).tan()),
        },
        // past R0 = 0.5 / (2 - sqrt 2) the body is cut still by the rounded half-spaces of all three edges: the back
        // and right roundings meet at x = y over the line where the three creases meet, the bevel's rounding stays a
        // patch of three sides; the Common of the back with the bevel's rounding and of the bevel's with the right
        // (36 runs of the boolean to 3.5e-7), the closed form of the mitres below R0 to 1e-11
        Row {
            name: "the top edges of a bevelled corner rounded R2, the bevel's edge shorter than its radius",
            body: Body::Bevelled,
            at: BEVELLED_TOP,
            blend: Blend::Round(2.0),
            volume: 982.481_444_021,
        },
        Row {
            name: "the rim of a slot rounded R1 through its four smooth junctions",
            body: Body::Slot,
            at: SLOT_LOW,
            blend: Blend::Round(1.0),
            volume: slot - (40.0 + 2.0 * PI * (5.0 - x)) * ROUND,
        },
        Row {
            name: "the rim of a slot bevelled 1 through its four smooth junctions",
            body: Body::Slot,
            at: SLOT_LOW,
            blend: Blend::Bevel(1.0),
            volume: slot - (40.0 * 0.5 + 2.0 * PI * (5.0 - 1.0 / 3.0) * 0.5),
        },
        Row {
            name: "the top edge of a lip 2 deep rounded R3, kept on its surface and cut by the back of the lip",
            body: Body::Ledge,
            at: LEDGE_TOP,
            blend: Blend::RoundOnSurface(3.0),
            volume: 1840.0 - 20.0 * (6.0 - lip_arc),
        },
        Row {
            name: "the top edge of a lip 2 deep rounded R3, rolled along its back edge",
            body: Body::Ledge,
            at: LEDGE_TOP,
            blend: Blend::Round(3.0),
            volume: 1840.0 - 20.0 * (2.0 * 8.0_f64.sqrt() - lip_arc),
        },
    ]
}

/// The classes the other probes leave out.
fn class_rows() -> Vec<Row> {
    let r3 = 3.0_f64;
    let mut rows = vec![
        Row {
            name: "a corner of three roundings R3 of a block of 10",
            body: Body::Block,
            at: CORNER,
            blend: Blend::Round(r3),
            // three roundings along 10 - 3 each, the ball of the corner and its three quarter-rounds
            volume: 1000.0 - (3.0 * ROUND * r3 * r3 * 7.0 + r3.powi(3) * (1.0 - PI / 6.0)),
        },
        Row {
            name: "a flat corner of three bevels 3 of a block of 10",
            body: Body::Block,
            at: CORNER,
            blend: Blend::Bevel(r3),
            volume: 1000.0 - (1.5 * r3 * r3 * 10.0 - 2.0 / 3.0 * r3.powi(3)),
        },
        Row {
            name: "an upright of two blocks united, rounded R1 across their seam",
            body: Body::Stacked,
            at: STACKED_UPRIGHT,
            blend: Blend::Round(1.0),
            volume: 2000.0 - 20.0 * ROUND,
        },
        Row {
            name: "an upright of two blocks united, bevelled 1 across their seam",
            body: Body::Stacked,
            at: STACKED_UPRIGHT,
            blend: Blend::Bevel(1.0),
            volume: 2000.0 - 20.0 * 0.5,
        },
        Row {
            name: "the concave root of a boss united on a plate, rounded R1",
            body: Body::Bossed,
            at: BOSS_ROOT,
            blend: Blend::Round(1.0),
            volume: 5000.0 + 10.0 * ROUND,
        },
        Row {
            name: "the concave root of a boss united on a plate, bevelled 1",
            body: Body::Bossed,
            at: BOSS_ROOT,
            blend: Blend::Bevel(1.0),
            volume: 5000.0 + 10.0 * 0.5,
        },
        Row {
            name: "the rim of a cylinder on its seam, rounded R1",
            body: Body::Cylinder,
            at: RIM,
            blend: Blend::Round(1.0),
            volume: 778.957_433,
        },
        Row {
            name: "the rim of a cylinder on its seam, bevelled 1",
            body: Body::Cylinder,
            at: RIM,
            blend: Blend::Bevel(1.0),
            volume: 770.737_398,
        },
        Row {
            name: "the eight concave edges of a pocket 10 x 10 x 5 in a plate, rounded R1 into its concave corners",
            body: Body::Pocketed,
            at: POCKET,
            blend: Blend::Round(1.0),
            // the plate less the pocket, and what the roundings of its floor, its uprights and the four corners of
            // three fill back, measured on the stand of the class matrix
            volume: 3500.0 + 12.206_493,
        },
        Row {
            name: "an edge of a block rounded R0.01",
            body: Body::Block,
            at: TOP_FRONT,
            blend: Blend::Round(0.01),
            volume: 1000.0 - 10.0 * ROUND * 1e-4,
        },
        Row {
            name: "an edge of a block bevelled 0.01",
            body: Body::Block,
            at: TOP_FRONT,
            blend: Blend::Bevel(0.01),
            volume: 1000.0 - 10.0 * 0.5 * 1e-4,
        },
    ];
    rows.push(Row {
        name: "the joint of a cylinder R10 and a frustum on it rounded R1, a convex edge at 153.4 deg",
        body: Body::Coned,
        at: CONED_JOINT,
        blend: Blend::Round(1.0),
        volume: coned_rounded(1.0),
    });
    rows.extend(walls());
    rows.extend(tube_rows());
    rows
}

/// The outer rim of the top of the tube, by the point an edge is found at: the middle of a whole circle stands
/// opposite its seam (+X), so (-10, 0, 10); a point at the back of the rim lies nearer the middle of the inner rim.
const TUBE_RIM: &[Point3] = &[Point3 { x: -10.0, y: 0.0, z: 10.0 }];

/// The rim of a tube of radii 10 and 8, 10 high, blended outside: the section the blend takes swept round the axis at
/// the radius of its centroid (Pappus). A bevel of 2 takes the triangle 2 x 2 / 2 at 10 - 2/3; a rounding R1 takes
/// R^2 (1 - pi/4) at 10 - x, x = R (10 - 3 pi) / (3 (4 - pi)) its centroid in from the outer wall.
fn tube_rows() -> Vec<Row> {
    let tube = PI * (100.0 - 64.0) * 10.0;
    let x = (10.0 - 3.0 * PI) / (3.0 * (4.0 - PI));
    vec![
        Row {
            name: "the outer rim of a tube 10/8 bevelled 2",
            body: Body::Tube,
            at: TUBE_RIM,
            blend: Blend::Bevel(2.0),
            volume: tube - 2.0 * PI * (10.0 - 2.0 / 3.0) * 2.0,
        },
        Row {
            name: "the outer rim of a tube 10/8 rounded R1",
            body: Body::Tube,
            at: TUBE_RIM,
            blend: Blend::Round(1.0),
            volume: tube - 2.0 * PI * (10.0 - x) * ROUND,
        },
    ]
}

/// The body of `body` landed as [`BODY`].
fn land(k: &mut Kernel, body: Body) {
    match body {
        Body::Block => k.block(BODY, 10.0, Point3::ORIGIN),
        Body::Stacked => {
            k.block(LOWER, 10.0, Point3::ORIGIN);
            let upper = block_work(10.0, Point3 { x: 0.0, y: 0.0, z: 10.0 }, Combine::Add);
            k.apply(Ask::on(Lands { body: BODY, from: LOWER }, upper, Intent::AddsVolume)).expect("the union");
        }
        Body::Bossed => {
            let plate = block_at(Vec3 { x: 20.0, y: 20.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody);
            k.apply(Ask::new_body(LOWER, plate)).expect("the plate");
            let boss = block_work(10.0, Point3 { x: 5.0, y: 5.0, z: 10.0 }, Combine::Add);
            k.apply(Ask::on(Lands { body: BODY, from: LOWER }, boss, Intent::AddsVolume)).expect("the boss");
        }
        Body::Wall => {
            let wall = block_at(Vec3 { x: 20.0, y: 20.0, z: 2.0 }, Point3::ORIGIN, Combine::NewBody);
            k.apply(Ask::new_body(BODY, wall)).expect("the wall");
        }
        Body::Cylinder => {
            let rod = rod_at(Rod { radius: 5.0, height: 10.0 }, Point3::ORIGIN, Combine::NewBody);
            k.apply(Ask::new_body(BODY, rod)).expect("the cylinder");
        }
        Body::Tube => {
            let outer = rod_at(Rod { radius: 10.0, height: 10.0 }, Point3::ORIGIN, Combine::NewBody);
            k.apply(Ask::new_body(LOWER, outer)).expect("the outer cylinder");
            let bore = rod_at(Rod { radius: 8.0, height: 10.0 }, Point3::ORIGIN, Combine::Cut);
            k.apply(Ask::on(Lands { body: BODY, from: LOWER }, bore, Intent::RemovesVolumeInside)).expect("the bore");
        }
        Body::Fin => {
            let fin = block_at(Vec3 { x: 0.5, y: 10.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody);
            k.apply(Ask::new_body(BODY, fin)).expect("the fin");
        }
        Body::Bevelled => {
            k.block(LOWER, 10.0, Point3::ORIGIN);
            let upright = k.edge(LOWER, Point3 { x: 10.0, y: 10.0, z: 5.0 });
            let bevel = chamfer(EdgeChoice::Named { edges: vec![upright] }, 0.5);
            k.apply(Ask::on(Lands { body: BODY, from: LOWER }, bevel, Intent::ChangesFaces)).expect("the bevel");
        }
        Body::Slot => {
            k.apply(Ask::new_body(BODY, slot())).expect("the slot");
        }
        Body::Coned => {
            let rod = rod_at(Rod { radius: CONED_RADIUS, height: 10.0 }, Point3::ORIGIN, Combine::NewBody);
            k.apply(Ask::new_body(LOWER, rod)).expect("the cylinder");
            let frustum = Work::Primitive(qymcad_kernel_port::PrimitiveAsk {
                shape: qymcad_kernel_port::PrimitiveShape::Cone {
                    bottom: Length::mm(CONED_RADIUS),
                    top: Length::mm(CONED_RADIUS / 2.0),
                    height: Length::mm(10.0),
                },
                placement: qymcad_math::Placement::shift(Vec3 { x: 0.0, y: 0.0, z: 10.0 }),
                combine: Combine::Add,
            });
            k.apply(Ask::on(Lands { body: BODY, from: LOWER }, frustum, Intent::AddsVolume)).expect("the frustum");
        }
        Body::Ledge => {
            let p = |x: f64, y: f64| Point2 { x, y };
            let line = |from: Point2, to: Point2| Curve::Line(Segment2 { from, to });
            let outline = [
                line(p(0.0, 0.0), p(10.0, 0.0)),
                line(p(10.0, 0.0), p(10.0, 9.0)),
                line(p(10.0, 9.0), p(2.0, 9.0)),
                line(p(2.0, 9.0), p(2.0, 10.0)),
                line(p(2.0, 10.0), p(0.0, 10.0)),
                line(p(0.0, 10.0), p(0.0, 0.0)),
            ];
            k.apply(Ask::new_body(BODY, prism(wire(&outline, &[]), 20.0, Combine::NewBody))).expect("the ledge");
        }
        Body::Pocketed => {
            let plate = block_at(Vec3 { x: 20.0, y: 20.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody);
            k.apply(Ask::new_body(LOWER, plate)).expect("the plate");
            let pocket = block_at(Vec3 { x: 10.0, y: 10.0, z: 5.0 }, Point3 { x: 5.0, y: 5.0, z: 5.0 }, Combine::Cut);
            k.apply(Ask::on(Lands { body: BODY, from: LOWER }, pocket, Intent::RemovesVolumeInside))
                .expect("the pocket");
        }
    }
}

/// The work of `blend` on `edges`.
fn work_of(blend: Blend, edges: Vec<NameId>) -> Work {
    match blend {
        Blend::Round(radius) => fillet(EdgeChoice::Named { edges }, radius),
        Blend::RoundOnSurface(radius) => on_surface(fillet(EdgeChoice::Named { edges }, radius)),
        Blend::Bevel(leg) => chamfer(EdgeChoice::Named { edges }, leg),
        Blend::Rounds(radii) => {
            let first = radii.first().copied().unwrap_or(1.0);
            let sets: Vec<EdgeRadius> = (0..edges.len().min(radii.len()))
                .filter_map(|at| Some(EdgeRadius { edges: vec![*edges.get(at)?], radius: Length::mm(*radii.get(at)?) }))
                .collect();
            let mut work = fillet(EdgeChoice::Named { edges }, first);
            if let Work::Fillet(ask) = &mut work {
                ask.radius = FilletRadius::PerEdge { default: Length::mm(first), sets };
            }
            work
        }
    }
}

#[test]
fn every_class_of_input_blends_exact_sound_within_the_ceiling_and_the_same_twice() {
    let mut faults = Vec::new();
    for row in rows() {
        let mut k = Kernel::new();
        land(&mut k, row.body);
        let edges: Vec<NameId> = row.at.iter().map(|at| k.edge(BODY, *at)).collect();
        if let Err(refused) =
            k.apply(Ask::on(Lands { body: OUT, from: BODY }, work_of(row.blend, edges.clone()), Intent::ChangesFaces))
        {
            faults.push(format!("{}: refused {:?}", row.name, refused.reason));
            continue;
        }
        let volume = k.volume(OUT);
        if (volume - row.volume).abs() > SHARE_OFF * row.volume {
            faults.push(format!("{}: {volume} mm^3, not {}", row.name, row.volume));
        }
        let sound = k.ask(&Question::Validity { body: BodyKey::from_bits(OUT) });
        if !matches!(sound, Answer::Validity(Validity::Sound)) {
            faults.push(format!("{}: {sound:?}", row.name));
        }
        // closed and whole: no edge bounds one face only, and V - (E - D) + F - (W - F) = 2 (S - H): a genus-0 body 2,
        // the tube a ring of one handle 0, whatever edges of no length a pole leaves and inner loops a face has
        if let Answer::Topology(t) = k.ask(&Question::Topology { body: BodyKey::from_bits(OUT) }) {
            let handles = match row.body {
                Body::Tube => 1,
                Body::Block
                | Body::Stacked
                | Body::Bossed
                | Body::Cylinder
                | Body::Pocketed
                | Body::Wall
                | Body::Bevelled
                | Body::Fin
                | Body::Slot
                | Body::Ledge
                | Body::Coned => 0,
            };
            if t.free_edges != 0 || t.characteristic() != 2 * (i64::from(t.shells) - handles) {
                faults.push(format!("{}: topology {t:?}", row.name));
            }
        } else {
            faults.push(format!("{}: no topology answered", row.name));
        }
        // the faces the blend does not reach keep their names: a flat face of the body whose plane holds the middle of
        // no edge asked stands in the blend under the name it had, on the same plane
        let after = k.faces(OUT);
        let reached = |f: &FaceInfo| {
            f.kind != SurfaceKind::Plane || row.at.iter().any(|at| (*at - f.at).dot(f.normal.get()).abs() < 1e-6)
        };
        for face in k.faces(BODY).iter().filter(|f| !reached(f)) {
            let kept = after.iter().any(|g| {
                g.name == face.name
                    && (g.normal.get() - face.normal.get()).length() < 1e-9
                    && (g.at - face.at).dot(face.normal.get()).abs() < 1e-6
            });
            if !kept {
                faults.push(format!("{}: the face at {:?} lost its name {:?}", row.name, face.at, face.name));
            }
        }
        let tolerance = k.ask(&Question::Tolerance { body: BodyKey::from_bits(OUT) });
        if !matches!(tolerance, Answer::Tolerance(t) if t.mm <= tol::HELD.mm) {
            faults.push(format!("{}: tolerance {tolerance:?}", row.name));
        }
        let again = k
            .apply(Ask::on(Lands { body: AGAIN, from: BODY }, work_of(row.blend, edges), Intent::ChangesFaces))
            .map(|_| k.volume(AGAIN));
        if again.as_ref().map_or(true, |v| v.to_bits() != volume.to_bits()) {
            faults.push(format!("{}: asked again {again:?}, first {volume}", row.name));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
