//! A WALL THAT SWALLOWS ROUNDINGS AND BEVELS: an outline rounded and bevelled walled thicker than its roundings, a
//! block whose bevels the wall swallows, a varying rounding thicker than the wall along part of it - each built sound,
//! the cavity as a pro-CAD shell leaves it.

use std::f64::consts::PI;

use qymcad_kernel_port::{Answer, BodyKey, Intent, Question, ShellAsk, ShellSide, Work};
use qymcad_math::{Point3, Vec3};

use super::fixture::{Ask, Kernel, Lands};

/// The wall a row lands.
const WALL: u64 = 2;

/// The corners of the outline of [`a_wall_thicker_than_the_roundings_of_a_rounded_and_bevelled_outline_is_built`],
/// in turn: six convex, and two concave at (30, 10) and (15, 15).
const OUTLINE: [qymcad_math::Point2; 8] = [
    qymcad_math::Point2 { x: 0.0, y: 0.0 },
    qymcad_math::Point2 { x: 40.0, y: 0.0 },
    qymcad_math::Point2 { x: 40.0, y: 10.0 },
    qymcad_math::Point2 { x: 30.0, y: 10.0 },
    qymcad_math::Point2 { x: 30.0, y: 25.0 },
    qymcad_math::Point2 { x: 15.0, y: 25.0 },
    qymcad_math::Point2 { x: 15.0, y: 15.0 },
    qymcad_math::Point2 { x: 0.0, y: 15.0 },
];
/// The concave corners of [`OUTLINE`].
const CONCAVE: [qymcad_math::Point2; 2] = [OUTLINE[3], OUTLINE[6]];
/// The height of the outline, mm.
const OUTLINE_HIGH: f64 = 12.0;

/// How the foot of the outline is blended, once its upright edges are rounded.
#[derive(Clone, Copy, Debug)]
enum Foot {
    /// Its chain of bottom edges rounded R2.
    Rounded,
    /// Its chain of bottom edges bevelled 1.
    Bevelled,
}

/// The outline 12 high, its convex upright edges rounded R1 and its concave ones R3, its foot blended as `foot`; the
/// body it landed as.
fn blended_outline(k: &mut Kernel, foot: Foot) -> u64 {
    let n = OUTLINE.len();
    let sides: Vec<qymcad_curve2::Curve> = (0..n)
        .map(|i| qymcad_curve2::Curve::Line(qymcad_curve2::Segment2 { from: OUTLINE[i], to: OUTLINE[(i + 1) % n] }))
        .collect();
    let prism = Work::Prism(qymcad_kernel_port::PrismAsk {
        profiles: super::fixture::on_table(qymcad_curve2::wire::encode_curves(&sides)),
        reach: super::merges::up(OUTLINE_HIGH),
        combine: qymcad_kernel_port::Combine::NewBody,
    });
    k.apply(Ask::new_body(1, prism)).expect("the outline");
    let upright = |k: &Kernel, body: u64, corner: qymcad_math::Point2| {
        k.edge(body, Point3 { x: corner.x, y: corner.y, z: 0.5 * OUTLINE_HIGH })
    };
    let convex: Vec<_> = OUTLINE.iter().filter(|c| !CONCAVE.contains(c)).map(|c| upright(k, 1, *c)).collect();
    let rounded = super::cross_shapes::fillet(qymcad_kernel_port::EdgeChoice::Named { edges: convex }, 1.0);
    k.apply(Ask::on(Lands { body: 2, from: 1 }, rounded, Intent::ChangesFaces)).expect("the convex corners");
    let concave: Vec<_> = CONCAVE.iter().map(|c| upright(k, 2, *c)).collect();
    let rounded = super::cross_shapes::fillet(qymcad_kernel_port::EdgeChoice::Named { edges: concave }, 3.0);
    k.apply(Ask::on(Lands { body: 3, from: 2 }, rounded, Intent::ChangesFaces)).expect("the concave corners");
    // one bottom edge; the blend runs along its tangent chain round the whole foot
    let bottom = qymcad_kernel_port::EdgeChoice::Named { edges: vec![k.edge(3, Point3 { x: 20.0, y: 0.0, z: 0.0 })] };
    let work = match foot {
        Foot::Rounded => super::cross_shapes::fillet(bottom, 2.0),
        Foot::Bevelled => super::cross_shapes::chamfer(bottom, 1.0),
    };
    k.apply(Ask::on(Lands { body: 4, from: 3 }, work, Intent::ChangesFaces)).expect("the foot");
    4
}

/// A WALL THICKER THAN THE ROUNDINGS OF A ROUNDED AND BEVELLED OUTLINE IS BUILT: an outline of six convex corners and
/// two concave ones, 12 high, its upright edges rounded R1 (convex) and R3 (concave), its foot rounded R2 or bevelled
/// 1, opened at its top and walled 1.5, 2 and 2.5 inward - each built sound and holding less than the body; never
/// refused as a wall thicker than a rounding, which a pro-CAD shell builds with sharp inner corners. Reported
/// behaviour: refused "thicker than the rounding" where roundings and bevels meet at the corners, or stuck in the
/// check for minutes.
#[test]
fn a_wall_thicker_than_the_roundings_of_a_rounded_and_bevelled_outline_is_built() {
    let mut faults = Vec::new();
    for foot in [Foot::Rounded, Foot::Bevelled] {
        for thickness in [1.5, 2.0, 2.5] {
            let mut k = Kernel::new();
            let from = blended_outline(&mut k, foot);
            let top = k.face(from, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 5.0, y: 5.0, z: OUTLINE_HIGH });
            let work = Work::Shell(ShellAsk {
                reach: qymcad_kernel_port::ChainReach::Asked,
                thickness: qymcad_math::Length::mm(thickness),
                side: ShellSide::Inward,
                open: vec![top],
            });
            let came = k.apply(Ask::on(Lands { body: WALL + 10, from }, work, Intent::ChangesFaces));
            let validity =
                came.as_ref().ok().map(|_| k.ask(&Question::Validity { body: BodyKey::from_bits(WALL + 10) }));
            let sound = matches!(validity, Some(Answer::Validity(qymcad_kernel_port::Validity::Sound)));
            if !sound || k.volume(WALL + 10) >= k.volume(from) {
                faults.push(format!(
                    "foot {foot:?}, wall {thickness}: {:?}, sound {sound}",
                    came.err().map(|r| r.reason)
                ));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A WALL OVER A BEVEL IT SWALLOWS LEAVES THE SQUARE CAVITY: a block of 10, its four upright edges bevelled, opened at
/// its top and walled 2 inward. A bevel of leg 1 is 1.414 wide, and the offset of its two sides, 45 deg each, meet
/// 2 (tan 22.5 deg) 2 = 1.657 in: the wall swallows it, and the cavity is the square 6 x 6 x 8 = 288 with sharp
/// corners. A bevel of leg 3 (4.243 wide) stays, 1.657 narrower: the cavity keeps bevels of leg 1.828,
/// 288 - 4 x 8 x 1.828^2 / 2 = 234.53. A body not flat - the bevels of leg 1 and a boss R3 3 high under the middle of
/// the block - hollows the boss too: an inner cylinder R1 from its bottom wall up to the floor of the cavity, 3 high,
/// 288 + 3 pi. Each sound.
/// Whether a boss stands under the block of [`a_wall_over_a_bevel_it_swallows_leaves_the_square_cavity`].
#[derive(Clone, Copy, Debug)]
enum Boss {
    Without,
    /// R3, 3 high, under the middle of the block.
    Under,
}

/// One row of [`a_wall_over_a_bevel_it_swallows_leaves_the_square_cavity`]: the leg of the bevels and the boss.
struct BevelRow {
    leg: f64,
    boss: Boss,
}

#[test]
fn a_wall_over_a_bevel_it_swallows_leaves_the_square_cavity() {
    let corner_leg = |leg: f64| leg - (2.0 * 2.0 * (PI / 8.0).tan()) / 2f64.sqrt();
    let rows = [
        BevelRow { leg: 1.0, boss: Boss::Without },
        BevelRow { leg: 3.0, boss: Boss::Without },
        BevelRow { leg: 1.0, boss: Boss::Under },
    ];
    let mut faults = Vec::new();
    for BevelRow { leg, boss } in rows {
        let mut k = Kernel::new();
        k.block(1, 10.0, Point3::ORIGIN);
        if let Boss::Under = boss {
            let rod = super::fixture::Rod { radius: 3.0, height: 3.0 };
            let under =
                super::fixture::rod_at(rod, Point3 { x: 5.0, y: 5.0, z: -3.0 }, qymcad_kernel_port::Combine::Add);
            k.apply(Ask::on(Lands { body: 2, from: 1 }, under, Intent::AddsVolume)).expect("the boss");
        }
        let from = match boss {
            Boss::Without => 1,
            Boss::Under => 2,
        };
        let uprights = [
            Point3 { x: 0.0, y: 0.0, z: 5.0 },
            Point3 { x: 10.0, y: 0.0, z: 5.0 },
            Point3 { x: 10.0, y: 10.0, z: 5.0 },
            Point3 { x: 0.0, y: 10.0, z: 5.0 },
        ]
        .map(|at| k.edge(from, at))
        .to_vec();
        let bevel = super::cross_shapes::chamfer(qymcad_kernel_port::EdgeChoice::Named { edges: uprights }, leg);
        k.apply(Ask::on(Lands { body: 3, from }, bevel, Intent::ChangesFaces)).expect("the bevels");
        let top = k.face(3, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 5.0, y: 5.0, z: 10.0 });
        let work = Work::Shell(ShellAsk {
            reach: qymcad_kernel_port::ChainReach::Asked,
            thickness: qymcad_math::Length::mm(2.0),
            side: ShellSide::Inward,
            open: vec![top],
        });
        let came = k.apply(Ask::on(Lands { body: WALL + 20, from: 3 }, work, Intent::ChangesFaces));
        let left = if leg < 1.5 { 0.0 } else { corner_leg(leg) };
        let hollowed = match boss {
            Boss::Without => 0.0,
            Boss::Under => 3.0 * PI,
        };
        let cavity = 288.0 - 4.0 * 8.0 * left * left / 2.0 + hollowed;
        let validity = came.as_ref().ok().map(|_| k.ask(&Question::Validity { body: BodyKey::from_bits(WALL + 20) }));
        let sound = matches!(validity, Some(Answer::Validity(qymcad_kernel_port::Validity::Sound)));
        let held = k.volume(3) - k.volume(WALL + 20);
        if !sound || (held - cavity).abs() > 1e-3 {
            faults
                .push(format!("leg {leg}, {boss:?}: cavity {held:.4} of {cavity:.4}, sound {sound}, {:?}", came.err()));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// How the rounding of the upright edge of the test of a wall thinner than part of a varying rounding is laid, and the
/// cavity the wall leaves.
struct InnerRow {
    name: &'static str,
    radius: qymcad_kernel_port::FilletRadius,
    cavity: f64,
}

/// A WALL THINNER THAN PART OF A VARYING ROUNDING ROUNDS ITS INNER EDGE WHERE THE ROUNDING IS THICKER: a block of 20,
/// its upright edge at (20, 20) rounded R1 at the bottom to R3 at the top, opened at its top and walled 2 inward. Where
/// the rounding is thicker than the wall (z 10 .. 20) the inner edge is rounded by what is left, r - 2; below it is
/// sharp. The sharp cavity is 16 x 16 x 18 = 4608: straight, it keeps (1 - pi/4) 10 / 3 less, 4607.2847; smooth, the
/// kernel's law between the two radii is no cubic of z - the rounding takes 18.9526 off the block, the cubic would take
/// 19.2529 and the straight law 18.5988 (it takes 18.5989) - and the cavity is the one measured, 4607.1158. A constant
/// R3 (the thick solid's way) leaves R1 inside all along, 4604.137. Straight from R1 to a top radius of 2, 2.05, 2.1,
/// 2.5 and 4: the inner rounding vanishes where r = 2 and the edge below is sharp, as a pro-CAD's,
/// 4608 - (1 - pi/4) 20 / (top - 1) (top - 2)^3 / 3 - at a top of 2 the edge sharp all along. Each sound. Reported
/// behaviour: the whole inner edge sharp, 4608.
#[test]
fn a_wall_thinner_than_part_of_a_varying_rounding_rounds_its_inner_edge_where_the_rounding_is_thicker() {
    let varied_from = |bottom: f64, top: f64, transition| qymcad_kernel_port::FilletRadius::Varied {
        default: qymcad_math::Length::mm(2.0),
        at: vec![
            qymcad_kernel_port::RadiusAt {
                at: Point3 { x: 20.0, y: 20.0, z: 0.0 },
                radius: qymcad_math::Length::mm(bottom),
            },
            qymcad_kernel_port::RadiusAt {
                at: Point3 { x: 20.0, y: 20.0, z: 20.0 },
                radius: qymcad_math::Length::mm(top),
            },
        ],
        along: Vec::new(),
        transition,
    };
    let varied_to = |top: f64, transition| varied_from(1.0, top, transition);
    let varied = |transition| varied_to(3.0, transition);
    // straight from R1 at the bottom to `top`: r - 2 above z = 20 / (top - 1), the inner rounding vanishing there and
    // the inner edge sharp below, as a pro-CAD's
    let straight_to = |top: f64| {
        let left = if top > 2.0 { 20.0 / (top - 1.0) * (top - 2.0).powi(3) / 3.0 } else { 0.0 };
        InnerRow {
            name: "straight to a top radius",
            radius: varied_to(top, qymcad_kernel_port::RadiusTransition::Straight),
            cavity: 4608.0 - (1.0 - PI / 4.0) * left,
        }
    };
    let mut rows = vec![
        InnerRow {
            name: "straight",
            radius: varied(qymcad_kernel_port::RadiusTransition::Straight),
            cavity: 4608.0 - (1.0 - PI / 4.0) * 10.0 / 3.0,
        },
        InnerRow { name: "smooth", radius: varied(qymcad_kernel_port::RadiusTransition::Smooth), cavity: 4607.1158 },
        // the same law falling from the bottom: r - 2 = 1 - z / 10 below z = 10, and the inner edge rises from the
        // floor of the cavity at z = 2, so the inner rounding runs from the floor to z = 10: 10 / 3 * 0.8^3 of it
        InnerRow {
            name: "straight, falling",
            radius: varied_from(3.0, 1.0, qymcad_kernel_port::RadiusTransition::Straight),
            cavity: 4608.0 - (1.0 - PI / 4.0) * 10.0 / 3.0 * 0.8_f64.powi(3),
        },
        InnerRow {
            name: "constant R3",
            radius: qymcad_kernel_port::FilletRadius::Constant { radius: qymcad_math::Length::mm(3.0) },
            cavity: 4608.0 - (1.0 - PI / 4.0) * 18.0,
        },
    ];
    rows.extend([2.0, 2.05, 2.1, 2.5, 4.0].map(straight_to));
    let mut faults = Vec::new();
    for row in rows {
        let mut k = Kernel::new();
        k.block(1, 20.0, Point3::ORIGIN);
        let upright = k.edge(1, Point3 { x: 20.0, y: 20.0, z: 10.0 });
        let rounding = Work::Fillet(qymcad_kernel_port::FilletAsk {
            spans: Vec::new(),
            partial: qymcad_kernel_port::FilletPartial::Whole,
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: qymcad_kernel_port::EdgeChoice::Named { edges: vec![upright] },
            radius: row.radius,
            chain: qymcad_kernel_port::ChainReach::Tangent,
            corner: qymcad_kernel_port::FilletCorner::Ball,
            section: qymcad_kernel_port::FilletSection::Circular,
            turned: Vec::new(),
        });
        k.apply(Ask::on(Lands { body: 3, from: 1 }, rounding, Intent::ChangesFaces)).expect("the rounding");
        let top = k.face(3, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 10.0, y: 10.0, z: 20.0 });
        let work = Work::Shell(ShellAsk {
            reach: qymcad_kernel_port::ChainReach::Asked,
            thickness: qymcad_math::Length::mm(2.0),
            side: ShellSide::Inward,
            open: vec![top],
        });
        let came = k.apply(Ask::on(Lands { body: WALL + 30, from: 3 }, work, Intent::ChangesFaces));
        let validity = came.as_ref().ok().map(|_| k.ask(&Question::Validity { body: BodyKey::from_bits(WALL + 30) }));
        let sound = matches!(validity, Some(Answer::Validity(qymcad_kernel_port::Validity::Sound)));
        // an inner edge rounded says nothing; one left sharp is said beside the body
        let sharp = came.as_ref().is_ok_and(|landed| {
            landed.notes.iter().any(|note| matches!(note, qymcad_kernel_port::LandingNote::InnerRoundingSharp { .. }))
        });
        // a shell refused holds no body to measure: its refusal is the fault
        let cavity = if came.is_ok() { k.volume(3) - k.volume(WALL + 30) } else { f64::NAN };
        if !sound || sharp || (cavity - row.cavity).abs() > 1e-2 || cavity.is_nan() {
            faults.push(format!(
                "{}: cavity {cavity:.4} of {:.4}, sound {sound}, said sharp {sharp}, {:?}",
                row.name,
                row.cavity,
                came.err()
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
