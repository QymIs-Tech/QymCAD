//! A ROUNDING PAST ITS FACE ROLLS ON ITS FAR EDGE OR CARRIES ITS BALL PAST IT: a rounding r of a straight edge between
//! two planes touches each face r / tan(angle / 2) off the edge, so a face w wide across it holds w tan(angle / 2) on
//! its surface, and two parallel edges asked on one face share its width. Kept on its edge (and left to itself, which
//! tries the edge first) a rounding wider than its face rolls on the far edge of the face, the face eaten whole: one
//! edge of the top of a wall 2 thick R2.02 keeps 382.490747 of its 400, an edge of a block of 10 R12, past both far
//! edges, 721.832174. Kept on its surface the wall's edge is cut by the back face beyond its top (382.486787 kept) and
//! the block's, past both its faces, by its bottom and its back (693.204930 kept). The upright edge at the 60 deg
//! corner of a prism on a parallelogram, its short side 2, a hair past 2 tan(30 deg) lands on any way: rolled on its
//! far edge (337.098652 kept) and, on its surface, the ball carried past the far edge (337.095255 kept); three times
//! past, 322.639474 and 287.998458. At the largest itself the rounding lands, and a hair past it lands, stepped back on
//! its surface and rolled kept on its edge. The top front edge of the upper of two steps is not bounded by the corner
//! of the step its front face goes on past. A concave edge holds as a convex one does: one edge of the bottom of a
//! slot 4 wide and 3 deep R4.01 kept on its surface grows the top over the slot (1914.075798 kept); kept on its edge
//! it rolls from the air on the top of the wall (1910.197446 kept). Both edges of the bottom past 2 meet in a ridge
//! (1897.340256), and both edges of the top of a wall 2 thick R1.01 likewise (391.243393), on any way.

use std::f64::consts::PI;

use qymcad_curve2::wire::encode_curves;
use qymcad_curve2::{Curve, Segment2};
use qymcad_kernel_port::{
    BlendOverflow, BodyKey, BooleanAsk, Combine, EdgeChoice, EdgeTakes, Intent, Joining, NameId, PrismAsk,
    RefusalReason, Work,
};
use qymcad_math::{Point2, Point3, Vec3};

use crate::contract::cross_shapes::fillet;
use crate::contract::fixture::{Ask, Kernel, Lands, block_at, on_table};
use crate::contract::merges::up;

/// The body blended.
const BODY: u64 = 1;
/// The blend.
const OUT: u64 = 2;
/// The two blocks of the step.
const STEP_LOWER: u64 = 3;
const STEP_UPPER: u64 = 4;

/// The body a row rounds.
#[derive(Clone, Copy, Debug)]
enum Body {
    /// A wall 20 long along X, 2 thick, 10 high, from the origin.
    Wall,
    /// A block of 10 from the origin.
    Block,
    /// A prism 10 high on a parallelogram of sides 2 along X and 20 at 60 deg to it, its acute corner at the origin.
    Leaning,
    /// A block 10 x 10 x 5 with a block 5 x 10 x 5 standing on its left half: a step, its front face an L.
    Step,
    /// A block 20 x 10 x 10 with a slot 4 wide and 3 deep cut along Y across its top, x 8 to 12: the two edges of its
    /// bottom are concave.
    Slot,
}

/// What a row must come to.
#[derive(Clone, Copy, Debug)]
enum Comes {
    /// Lands.
    Lands,
    /// Lands sound, keeping this volume of the body, mm^3.
    LandsKeeping(f64),
    /// Is not refused as taking up to this radius or less, whatever else it comes to.
    NeverSaysUnder(f64),
}

/// One rounding of the table.
struct Row {
    name: &'static str,
    body: Body,
    /// The middles of the edges rounded.
    at: &'static [Point3],
    radius: f64,
    /// How the rounding runs off a face.
    overflow: BlendOverflow,
    comes: Comes,
}

/// The two edges of the top of the wall.
const WALL_FRONT: Point3 = Point3 { x: 10.0, y: 0.0, z: 10.0 };
const WALL_BACK: Point3 = Point3 { x: 10.0, y: 2.0, z: 10.0 };
/// The top front edge of the block.
const BLOCK_TOP_FRONT: Point3 = Point3 { x: 5.0, y: 0.0, z: 10.0 };
/// The top front edge of the upper step: its front face runs 10 down beside it, past the corner of the step 5 down.
const STEP_TOP_FRONT: Point3 = Point3 { x: 2.5, y: 0.0, z: 10.0 };
/// The two edges of the bottom of the slot.
const SLOT_LEFT: Point3 = Point3 { x: 8.0, y: 5.0, z: 7.0 };
const SLOT_RIGHT: Point3 = Point3 { x: 12.0, y: 5.0, z: 7.0 };
/// The block of the slot cut out.
const SLOT_TOOL: u64 = 5;
/// The upright edge at the acute corner of the leaning prism.
const ACUTE: Point3 = Point3 { x: 0.0, y: 0.0, z: 5.0 };

/// The leaning prism rounded a hair past its short side rolled on the short side's far edge, mm^3.
const LEANING_PAST_ROLLED: f64 = 337.098_652;
/// The leaning prism rounded a hair past its short side kept on the short side's surface carried on past its far
/// edge, the ball rolled sound: 3.4e-3 mm^3 less than rolled on the edge, mm^3.
const LEANING_PAST_CUT: f64 = 337.095_255;

/// The leaning prism rounded three times past its short side rolled on the short side's far edge, mm^3.
const LEANING_THRICE_ROLLED: f64 = 322.639_474;
/// The leaning prism rounded three times past its short side kept on the short side's surface, mm^3.
const LEANING_THRICE_CUT: f64 = 287.998_458;

/// The largest rounding the short side of the leaning prism holds at its 60 deg corner: 2 tan(30 deg).
fn leaning_largest() -> f64 {
    2.0 * (PI / 6.0).tan()
}

fn rows() -> Vec<Row> {
    let mut rows = Vec::new();
    for overflow in [BlendOverflow::KeepEdge, BlendOverflow::Auto, BlendOverflow::KeepSurface] {
        let surface = overflow == BlendOverflow::KeepSurface;
        // past its face: rolled on the far edge, or on its surface the ball carried on past it
        // past one face, or past both of a convex edge: rolled on the far edge kept on its edge, cut by the face
        // beyond each far edge kept on its surface
        let past_one = |rolled: f64, cut: f64| Comes::LandsKeeping(if surface { cut } else { rolled });
        rows.extend([
            Row {
                name: "one edge of the wall R2.02",
                body: Body::Wall,
                at: &[WALL_FRONT],
                radius: 2.02,
                overflow,
                comes: past_one(WALL_R2_02_KEPT, WALL_R2_02_CUT),
            },
            Row {
                name: "both edges of the wall R1.01",
                body: Body::Wall,
                at: &[WALL_FRONT, WALL_BACK],
                radius: 1.01,
                overflow,
                // the two meet in a ridge along the middle of the top, a hair under it, on any way
                comes: Comes::LandsKeeping(WALL_BOTH_R1_01_RIDGE),
            },
            Row {
                name: "an edge of the block R12, past both far edges",
                body: Body::Block,
                at: &[BLOCK_TOP_FRONT],
                radius: 12.0,
                overflow,
                comes: past_one(BLOCK_R12_KEPT, BLOCK_R12_CUT),
            },
            Row {
                name: "the acute upright of the leaning prism past its short side",
                body: Body::Leaning,
                at: &[ACUTE],
                radius: 1.01 * leaning_largest(),
                overflow,
                comes: Comes::LandsKeeping(if surface { LEANING_PAST_CUT } else { LEANING_PAST_ROLLED }),
            },
            Row {
                name: "the acute upright of the leaning prism three times past its short side",
                body: Body::Leaning,
                at: &[ACUTE],
                radius: 3.0 * leaning_largest(),
                overflow,
                comes: Comes::LandsKeeping(if surface { LEANING_THRICE_CUT } else { LEANING_THRICE_ROLLED }),
            },
            Row {
                name: "one edge of the wall R2",
                body: Body::Wall,
                at: &[WALL_FRONT],
                radius: 2.0,
                overflow,
                comes: Comes::Lands,
            },
            Row {
                name: "one edge of the wall a hair past R2",
                body: Body::Wall,
                at: &[WALL_FRONT],
                radius: 2.0 * (1.0 + 5e-7),
                overflow,
                comes: Comes::Lands,
            },
            Row {
                name: "the top front edge of the step R6, its face not bounded by the corner of the step",
                body: Body::Step,
                at: &[STEP_TOP_FRONT],
                radius: 6.0,
                overflow,
                comes: Comes::NeverSaysUnder(5.0 + 1e-6),
            },
            // a concave edge holds a rounding as a convex one does on its surface: the bottom of the slot, 4 wide,
            // holds 4 for one edge of it and 2 for each of both; kept on its edge one bottom edge rolls from the
            // air on the top of the wall, and both meet in a ridge over the bottom they both eat
            Row {
                name: "both edges of the bottom of the slot R2.01",
                body: Body::Slot,
                at: &[SLOT_LEFT, SLOT_RIGHT],
                radius: 2.01,
                overflow,
                // the two meet in a ridge inside both their faces, on any way
                comes: Comes::LandsKeeping(SLOT_BOTH_R2_01_KEPT),
            },
            Row {
                name: "one edge of the bottom of the slot R4.01",
                body: Body::Slot,
                at: &[SLOT_LEFT],
                radius: 4.01,
                overflow,
                // on its surface the ball stays tangent to the plane of the wall above the top, which grows over the
                // slot, and the bottom beyond the corner is cut by the opposite wall
                comes: past_one(SLOT_ONE_R4_01_KEPT, SLOT_ONE_R4_01_GROWN),
            },
            Row {
                name: "both edges of the wall R1",
                body: Body::Wall,
                at: &[WALL_FRONT, WALL_BACK],
                radius: 1.0,
                overflow,
                comes: Comes::Lands,
            },
        ]);
    }
    rows
}

/// What a wall 20 x 2 x 10 keeps of its 400 with its top front edge rolled R2.02 on the far edge of its top: the
/// section A = (R + w) s / 2 - R^2 acos((R - w) / R) / 2, s^2 = R^2 - (R - w)^2, w = 2, taken 20 long.
const WALL_R2_02_KEPT: f64 = 382.490_747;
/// What the wall keeps with the same edge R2.02 kept on its surface: the ball tangent to the front and to the plane of
/// the top, cut by the back face beyond the top it eats: the segment of the ball's circle the back plane cuts off.
const WALL_R2_02_CUT: f64 = 382.486_787;
/// What a block of 10 keeps of its 1000 with its top front edge rounded R12 through both far edges: the segment of the
/// circle of R12 through the two far edges, 10 sqrt 2 apart, taken off the square half, 10 long.
const BLOCK_R12_KEPT: f64 = 721.832_174;
/// What the block keeps with the same edge R12 kept on its surface: the block inside the cylinder tangent to its front
/// and its top, cut by its bottom and its back - the common of the block and that cylinder, 693.204929892.
const BLOCK_R12_CUT: f64 = 693.204_930;
/// What the block 20 x 10 x 10 with its slot 4 wide and 3 deep keeps with a bottom edge rounded R4.01 kept on its edge:
/// tangent to the bottom, the arc rolls on the top of the wall, (200 - 12) 10 + 10 A of the convex closed form.
const SLOT_ONE_R4_01_KEPT: f64 = 1_910.197_446;
/// What it keeps with the same edge R4.01 kept on its surface: the ball tangent to the bottom and to the plane of the
/// wall, the top grown over the slot to where the cylinder crosses its plane and the opposite wall cut below the top -
/// the closed form of the fill, 2000 - 10 w h + 10 A (A the section between the corner, the faces and the arc).
const SLOT_ONE_R4_01_GROWN: f64 = 1_914.075_798;
/// What it keeps with both bottom edges rounded R2.01: the two fillets meet in a ridge 2.5e-5 over the bottom.
const SLOT_BOTH_R2_01_KEPT: f64 = 1_897.340_256;
/// What the wall 20 x 2 x 10 keeps with both edges of its top rounded R1.01: the two meet in a ridge along the middle
/// of the top, 20 (2 (10 - R) + 2 the integral of sqrt(R^2 - u^2) from 0.01 to R), 391.243393.
const WALL_BOTH_R1_01_RIDGE: f64 = 391.243_393;
/// How near a volume kept stands to the closed form, mm^3.
const KEPT_WITHIN: f64 = 1e-5;

/// How far a radius said may stand from the one worked out, mm.
const SAID_WITHIN: f64 = 1e-6;

/// The body of `body` landed as `BODY`.
fn made(k: &mut Kernel, body: Body) {
    let work = match body {
        Body::Wall => block_at(Vec3 { x: 20.0, y: 2.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody),
        Body::Block => block_at(Vec3 { x: 10.0, y: 10.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody),
        Body::Leaning => {
            let c = (PI / 3.0).cos();
            let s = (PI / 3.0).sin();
            let corners = [
                Point2 { x: 0.0, y: 0.0 },
                Point2 { x: 2.0, y: 0.0 },
                Point2 { x: 2.0 + 20.0 * c, y: 20.0 * s },
                Point2 { x: 20.0 * c, y: 20.0 * s },
            ];
            let sides: Vec<Curve> =
                (0..4).map(|i| Curve::Line(Segment2 { from: corners[i], to: corners[(i + 1) % 4] })).collect();
            Work::Prism(PrismAsk {
                profiles: on_table(encode_curves(&sides)),
                reach: up(10.0),
                combine: Combine::NewBody,
            })
        }
        Body::Step => {
            let lower = block_at(Vec3 { x: 10.0, y: 10.0, z: 5.0 }, Point3::ORIGIN, Combine::NewBody);
            k.apply(Ask::new_body(STEP_LOWER, lower)).expect("the lower step");
            let upper = block_at(Vec3 { x: 5.0, y: 10.0, z: 5.0 }, Point3 { x: 0.0, y: 0.0, z: 5.0 }, Combine::NewBody);
            k.apply(Ask::new_body(STEP_UPPER, upper)).expect("the upper step");
            let joined = Work::Boolean(BooleanAsk {
                tool: BodyKey::from_bits(STEP_UPPER),
                joining: Joining::Add,
                carry: qymcad_math::Placement::IDENTITY,
            });
            k.apply(Ask::on(Lands { body: BODY, from: STEP_LOWER }, joined, Intent::AddsVolume)).expect("the step");
            return;
        }
        Body::Slot => {
            let block = block_at(Vec3 { x: 20.0, y: 10.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody);
            k.apply(Ask::new_body(STEP_LOWER, block)).expect("the block");
            let tool = block_at(Vec3 { x: 4.0, y: 12.0, z: 4.0 }, Point3 { x: 8.0, y: -1.0, z: 7.0 }, Combine::NewBody);
            k.apply(Ask::new_body(SLOT_TOOL, tool)).expect("the tool of the slot");
            let cut = Work::Boolean(BooleanAsk {
                tool: BodyKey::from_bits(SLOT_TOOL),
                joining: Joining::Cut,
                carry: qymcad_math::Placement::IDENTITY,
            });
            k.apply(Ask::on(Lands { body: BODY, from: STEP_LOWER }, cut, Intent::RemovesVolumeInside))
                .expect("the slot");
            return;
        }
    };
    k.apply(Ask::new_body(BODY, work)).expect("the body");
}

#[test]
fn a_rounding_past_its_face_rolls_on_its_far_edge_or_carries_its_ball_past_it() {
    let mut faults = Vec::new();
    for row in rows() {
        let mut k = Kernel::new();
        made(&mut k, row.body);
        let edges = EdgeChoice::Named { edges: row.at.iter().map(|at| k.edge(BODY, *at)).collect() };
        let mut work = fillet(edges, row.radius);
        if let Work::Fillet(ask) = &mut work {
            ask.overflow = row.overflow;
        }
        let landed = k.apply(Ask::on(Lands { body: OUT, from: BODY }, work, Intent::ChangesFaces));
        let name = format!("{} ({:?})", row.name, row.overflow);
        match row.comes {
            Comes::Lands => {
                if let Err(refused) = landed {
                    faults.push(format!("{name}: refused {:?}", refused.reason));
                }
            }
            Comes::LandsKeeping(kept) => match landed {
                Ok(_) => {
                    let now = k.volume(OUT);
                    if (now - kept).abs() > KEPT_WITHIN {
                        faults.push(format!("{name}: keeps {now:.6}, not {kept:.6}"));
                    }
                }
                Err(refused) => faults.push(format!("{name}: refused {:?}", refused.reason)),
            },
            Comes::NeverSaysUnder(least) => {
                if let Err(refused) = &landed
                    && let RefusalReason::FilletRadiusTooBig { issues, .. } = &refused.reason
                    && issues.iter().any(|i| matches!(i.takes, EdgeTakes::UpTo { radius } if radius.mm < least))
                {
                    faults.push(format!("{name}: said {issues:?}, under {least}"));
                }
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// How near the largest a blend of an edge its faces are not measured on is said: the halving of the size asked, its
/// one 128th (under 1 %).
const HALVED: f64 = 1.0 / 128.0;

/// A boss of R5 and `height` on a plate 5 thick landed as [`BODY`], and the middle of its rim.
fn boss(k: &mut Kernel, height: f64) -> Point3 {
    let plate = block_at(Vec3 { x: 20.0, y: 20.0, z: 5.0 }, Point3 { x: -10.0, y: -10.0, z: -5.0 }, Combine::NewBody);
    k.apply(Ask::new_body(STEP_LOWER, plate)).expect("the plate");
    let boss = crate::contract::fixture::rod_at(
        crate::contract::fixture::Rod { radius: 5.0, height },
        Point3::ORIGIN,
        Combine::Add,
    );
    k.apply(Ask::on(Lands { body: BODY, from: STEP_LOWER }, boss, Intent::AddsVolume)).expect("the boss");
    Point3 { x: -5.0, y: 0.0, z: height }
}

/// A blend of the halving table: the body, the edge, the size asked and the largest that builds.
#[derive(Clone, Copy, Debug)]
struct Halved {
    name: &'static str,
    body: HalvedOn,
    asked: f64,
    largest: f64,
}

/// The body of a row of the halving table.
#[derive(Clone, Copy, Debug)]
enum HalvedOn {
    /// The rim of a boss of this height.
    Rim { height: f64 },
    /// The top front edge of a block of 10.
    Block,
}

/// The edge of `on` landed, its body made.
fn halved_edge(k: &mut Kernel, on: HalvedOn) -> NameId {
    match on {
        HalvedOn::Rim { height } => {
            let at = boss(k, height);
            k.edge(BODY, at)
        }
        HalvedOn::Block => {
            made(k, Body::Block);
            k.edge(BODY, Point3 { x: 5.0, y: 0.0, z: 10.0 })
        }
    }
}

/// A ROUNDING OF A ROUND EDGE PAST ITS FACE SAYS THE LARGEST IT TAKES AS MEASURED: the rim of a boss of R5 on a plate,
/// rounded R8, says its height, 3, where it is 3 high, and the radius of the boss, 5, where it is 8 high, within
/// [`SAID_WITHIN`] - the width of each face beside the rim along the way into it over tan 45 deg, the top's across the
/// disc halved, the rounding meeting itself - and names the face too narrow, a face of the body. Reported behaviour:
/// a round edge was measured by no width and halving said 2.9375 for 3.
#[test]
fn a_rounding_of_a_rim_past_its_side_says_the_largest_it_takes_as_measured() {
    let rows = [
        Halved { name: "rim 3 high", body: HalvedOn::Rim { height: 3.0 }, asked: 8.0, largest: 3.0 },
        Halved { name: "rim 8 high", body: HalvedOn::Rim { height: 8.0 }, asked: 8.0, largest: 5.0 },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut k = Kernel::new();
        let edge = halved_edge(&mut k, row.body);
        let work = fillet(EdgeChoice::Named { edges: vec![edge] }, row.asked);
        let Err(refused) = k.apply(Ask::on(Lands { body: OUT, from: BODY }, work, Intent::ChangesFaces)) else {
            faults.push(format!("{}: landed", row.name));
            continue;
        };
        let RefusalReason::FilletRadiusTooBig { issues, .. } = &refused.reason else {
            faults.push(format!("{}: refused {:?}", row.name, refused.reason));
            continue;
        };
        let said: Vec<EdgeTakes> = issues.iter().map(|i| i.takes).collect();
        let right = matches!(said.as_slice(), [EdgeTakes::UpTo { radius }]
            if (radius.mm - row.largest).abs() <= SAID_WITHIN);
        if !right {
            faults.push(format!("{}: said {said:?}, not {} as measured", row.name, row.largest));
        }
        // the face too narrow is named, the one the window lights at the refusal: the top of the boss where its radius
        // bounds the rounding, its side - the face standing 5 off the axis - where its height does
        let HalvedOn::Rim { height } = row.body else { continue };
        let top = k.face(BODY, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 0.0, y: 0.0, z: height });
        let side = k.faces(BODY).into_iter().find(|f| (f.at.x.hypot(f.at.y) - 5.0).abs() < 1e-6).map(|f| f.name);
        let named = |face: NameId| if height > row.largest { face == top } else { Some(face) == side };
        if issues.iter().any(|i| !i.narrow.is_some_and(named)) {
            faults.push(format!(
                "{}: the narrow faces said {:?}",
                row.name,
                issues.iter().map(|i| i.narrow).collect::<Vec<_>>()
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A BEVEL PAST ITS FACE SAYS THE LARGEST LEG THAT BUILDS, found by halving: the top front edge of a block of 10
/// bevelled 12 builds up to the side of 10, the rim of a boss 3 high bevelled 8 up to its height.
#[test]
fn a_bevel_past_its_face_says_the_largest_leg_that_builds() {
    let rows = [
        Halved { name: "block of 10", body: HalvedOn::Block, asked: 12.0, largest: 10.0 },
        Halved { name: "rim 3 high", body: HalvedOn::Rim { height: 3.0 }, asked: 8.0, largest: 3.0 },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut k = Kernel::new();
        let edge = halved_edge(&mut k, row.body);
        let work = crate::contract::cross_shapes::chamfer(EdgeChoice::Named { edges: vec![edge] }, row.asked);
        let Err(refused) = k.apply(Ask::on(Lands { body: OUT, from: BODY }, work, Intent::ChangesFaces)) else {
            faults.push(format!("{}: landed", row.name));
            continue;
        };
        let RefusalReason::ChamferTooBig { largest, .. } = refused.reason else {
            faults.push(format!("{}: refused {:?}", row.name, refused.reason));
            continue;
        };
        if !largest.is_some_and(|l| l.mm <= row.largest && l.mm >= row.largest - row.asked * HALVED) {
            faults.push(format!("{}: said the largest leg {largest:?}, not {}", row.name, row.largest));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A BLEND NOT BUILT SAYS THE LARGEST SHARE OF ITS SIZE THAT BUILDS, found by halving the whole blend: the top front
/// edge of a block of 10 bevelled 12 by 6 builds up to 10 by 5, five sixths; every edge of a cylinder 5 x 10 rounded
/// R12, its faces not measured, at a share said. (Every edge of the block rounded R6 says the largest its faces hold.)
#[test]
fn a_blend_not_built_says_the_largest_share_of_its_size_that_builds() {
    use qymcad_kernel_port::{ChamferSize, ReferenceFace};
    use qymcad_math::Length;
    /// The body a blend of the row is asked on.
    #[derive(Clone, Copy)]
    enum On {
        Block,
        Cylinder,
    }
    /// A blend of the row: its name, its work and its body.
    struct Asked {
        name: &'static str,
        work: Work,
        on: On,
    }
    let mut faults = Vec::new();
    let mut k = Kernel::new();
    made(&mut k, Body::Block);
    let edge = k.edge(BODY, Point3 { x: 5.0, y: 0.0, z: 10.0 });
    let bevel = Work::Chamfer(qymcad_kernel_port::ChamferAsk {
        overflow: BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: vec![edge] },
        size: ChamferSize::TwoLegs { first: Length::mm(12.0), second: Length::mm(6.0), from: ReferenceFace::FirstSide },
        sets: Vec::new(),
        turned: Vec::new(),
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::ChamferCorner::Flat,
        partial: qymcad_kernel_port::FilletPartial::Whole,
        spans: Vec::new(),
    });
    let mut round = Kernel::new();
    round.cylinder(BODY);
    let rounding = fillet(EdgeChoice::Every, 12.0);
    for Asked { name, work, on } in [
        Asked { name: "the bevel 12 x 6", work: bevel, on: On::Block },
        Asked { name: "every edge of the cylinder R12", work: rounding, on: On::Cylinder },
    ] {
        let kernel = match on {
            On::Block => &mut k,
            On::Cylinder => &mut round,
        };
        let Err(refused) = kernel.apply(Ask::on(Lands { body: OUT, from: BODY }, work, Intent::ChangesFaces)) else {
            faults.push(format!("{name}: landed"));
            continue;
        };
        let RefusalReason::BlendNotBuilt { builds_at, .. } = refused.reason else {
            faults.push(format!("{name}: refused {:?}", refused.reason));
            continue;
        };
        let right = match on {
            On::Block => {
                let wanted = 5.0 / 6.0;
                builds_at.is_some_and(|share| share.share <= wanted && share.share >= wanted - HALVED)
            }
            On::Cylinder => builds_at.is_some_and(|share| share.share > 0.0 && share.share < 1.0),
        };
        if !right {
            faults.push(format!("{name}: builds at {builds_at:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
