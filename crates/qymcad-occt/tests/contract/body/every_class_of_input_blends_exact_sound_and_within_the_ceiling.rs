//! EVERY CLASS OF INPUT BLENDS EXACT, SOUND AND WITHIN THE CEILING, and blends the same twice: a table of the classes
//! a blend meets that the other probes leave out - a corner of three roundings and of three bevels, an edge of a body
//! made by a union across the seam of its blocks, a concave edge a union laid, the rim of a cylinder on its seam, a
//! size of a hundredth - each against the volume worked out, the body sound, its tolerance under the ceiling, and the
//! same blend asked again landing the same volume to the bit.

use std::f64::consts::PI;

use qymcad_kernel_port::{Answer, BodyKey, Combine, EdgeChoice, Intent, NameId, Question, Validity, Work};
use qymcad_math::{Point3, Vec3, tol};

use crate::contract::cross_shapes::{chamfer, fillet};
use crate::contract::fixture::{Ask, Kernel, Lands, Rod, block_at, block_work, rod_at};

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
}

/// The blend of a row.
#[derive(Clone, Copy, Debug)]
enum Blend {
    /// Rounded at this radius.
    Round(f64),
    /// Bevelled at this leg.
    Bevel(f64),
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

/// The rows.
fn rows() -> Vec<Row> {
    let r3 = 3.0_f64;
    vec![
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
        Body::Cylinder => {
            let rod = rod_at(Rod { radius: 5.0, height: 10.0 }, Point3::ORIGIN, Combine::NewBody);
            k.apply(Ask::new_body(BODY, rod)).expect("the cylinder");
        }
    }
}

/// The work of `blend` on `edges`.
fn work_of(blend: Blend, edges: Vec<NameId>) -> Work {
    let edges = EdgeChoice::Named { edges };
    match blend {
        Blend::Round(radius) => fillet(edges, radius),
        Blend::Bevel(leg) => chamfer(edges, leg),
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
