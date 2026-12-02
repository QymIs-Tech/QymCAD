//! A BLEND OF A THIN WALL LANDS EXACT OR IS REFUSED, never a body no blend draws. A wall of an L 20 x 20 x 10, 2 thick:
//! its upright edges at the corner rounded R2 or bevelled 2, outside, inside or both, land the volumes worked out; the
//! two upper edges of its outer corner, R2 the thickness, land the L less both roundings, their mitre at the corner
//! taken off once (726.430669 mm^3, the face they ate taken out), bevelled 2 the prisms less their pyramid at the
//! corner; both uprights rounded or bevelled land the volume of the L, a round or a bevel more for each. A straight
//! wall 20 x 2 x 10: both edges of its top rounded R1 (half the thickness) make a half-round top, bevelled 1 a roof;
//! one edge rounded or bevelled 2 takes the whole top; both rounded 2 meet in a ridge along the middle of the top,
//! the wall with the upper half of the lens of the two circles; both bevelled 2 cross on the top and are refused; one
//! edge rounded past the thickness rolls on the far edge of the top.

use std::f64::consts::PI;

use qymcad_kernel_port::{Answer, BodyKey, BooleanAsk, Combine, EdgeChoice, Intent, Joining, Question, Validity, Work};
use qymcad_math::{Point3, Vec3};

use crate::contract::cross_shapes::{chamfer, fillet};
use crate::contract::fixture::{Ask, Kernel, Lands, block_at};

/// The first block of a body.
const FIRST: u64 = 1;
/// The second block of the L.
const SECOND: u64 = 2;
/// The body blended.
const BODY: u64 = 3;
/// The blend.
const OUT: u64 = 4;

/// The thickness of every wall, mm.
const T: f64 = 2.0;

/// The body a row blends.
#[derive(Clone, Copy, Debug)]
enum Body {
    /// An L of two walls 20 long, 2 thick, 10 high, its outer corner at the origin, its inner one at (2, 2).
    L,
    /// A wall 20 long along X, 2 thick, 10 high, from the origin.
    Wall,
}

/// What a row must come to.
#[derive(Clone, Copy, Debug)]
enum Comes {
    /// Lands sound, of this volume, mm^3.
    Exactly(f64),
    /// Is refused.
    Refused,
}

/// One blend of the table.
struct Row {
    name: &'static str,
    body: Body,
    /// The middles of the edges blended.
    at: &'static [Point3],
    work: fn(EdgeChoice) -> Work,
    comes: Comes,
    /// How many faces it lands with, where its volume alone does not tell it built.
    faces: Option<usize>,
}

/// The upright edges at the corner of the L: the outer and the inner one.
const OUTER_UPRIGHT: Point3 = Point3 { x: 0.0, y: 0.0, z: 5.0 };
const INNER_UPRIGHT: Point3 = Point3 { x: T, y: T, z: 5.0 };
/// The two upper edges of the outer corner of the L.
const OUTER_TOP_X: Point3 = Point3 { x: 10.0, y: 0.0, z: 10.0 };
const OUTER_TOP_Y: Point3 = Point3 { x: 0.0, y: 10.0, z: 10.0 };
/// The two edges of the top of the wall.
const WALL_FRONT: Point3 = Point3 { x: 10.0, y: 0.0, z: 10.0 };
const WALL_BACK: Point3 = Point3 { x: 10.0, y: T, z: 10.0 };

/// The volume of the L, mm^3: two walls of 20 x 2 x 10 sharing a corner of 2 x 2.
const L_VOLUME: f64 = (20.0 * T + 18.0 * T) * 10.0;
/// The volume of the wall, mm^3.
const WALL_VOLUME: f64 = 20.0 * T * 10.0;
/// What a rounding r takes across a right-angled edge: r^2 (1 - pi / 4); an inner one adds as much.
const fn quarter(r: f64) -> f64 {
    r * r * (1.0 - PI / 4.0)
}

/// What two roundings r of edges meeting square at a corner both take: their strips cross in a mitre, the integral of
/// (r - sqrt(r^2 - u^2))^2 over 0..r, r^3 (5/3 - pi/2).
const fn mitre(r: f64) -> f64 {
    r * r * r * (5.0 / 3.0 - PI / 2.0)
}

/// The blends of the L.
fn l_rows() -> Vec<Row> {
    vec![
        Row {
            name: "the outer upright of the L rounded R2",
            body: Body::L,
            at: &[OUTER_UPRIGHT],
            work: |e| fillet(e, T),
            comes: Comes::Exactly(L_VOLUME - quarter(T) * 10.0),
            faces: None,
        },
        Row {
            name: "the inner upright of the L rounded R2",
            body: Body::L,
            at: &[INNER_UPRIGHT],
            work: |e| fillet(e, T),
            comes: Comes::Exactly(L_VOLUME + quarter(T) * 10.0),
            faces: None,
        },
        Row {
            name: "both uprights of the L rounded R2",
            body: Body::L,
            at: &[OUTER_UPRIGHT, INNER_UPRIGHT],
            work: |e| fillet(e, T),
            comes: Comes::Exactly(L_VOLUME),
            faces: Some(10),
        },
        Row {
            name: "the outer upright of the L bevelled 2",
            body: Body::L,
            at: &[OUTER_UPRIGHT],
            work: |e| chamfer(e, T),
            comes: Comes::Exactly(L_VOLUME - T * T / 2.0 * 10.0),
            faces: None,
        },
        Row {
            name: "the inner upright of the L bevelled 2",
            body: Body::L,
            at: &[INNER_UPRIGHT],
            work: |e| chamfer(e, T),
            comes: Comes::Exactly(L_VOLUME + T * T / 2.0 * 10.0),
            faces: None,
        },
        Row {
            name: "both uprights of the L bevelled 2",
            body: Body::L,
            at: &[OUTER_UPRIGHT, INNER_UPRIGHT],
            work: |e| chamfer(e, T),
            comes: Comes::Exactly(L_VOLUME),
            faces: None,
        },
        Row {
            name: "the two upper edges of the outer corner of the L bevelled 2",
            body: Body::L,
            at: &[OUTER_TOP_X, OUTER_TOP_Y],
            work: |e| chamfer(e, T),
            comes: Comes::Exactly(L_VOLUME - 2.0 * T * T / 2.0 * 20.0 + T * T * T / 3.0),
            faces: None,
        },
        Row {
            name: "the two upper edges of the outer corner of the L rounded R2",
            body: Body::L,
            at: &[OUTER_TOP_X, OUTER_TOP_Y],
            work: |e| fillet(e, T),
            comes: Comes::Exactly(L_VOLUME - 2.0 * quarter(T) * 20.0 + mitre(T)),
            faces: None,
        },
    ]
}

/// The blends of the straight wall.
fn wall_rows() -> Vec<Row> {
    vec![
        Row {
            name: "both edges of the top of the wall rounded R1",
            body: Body::Wall,
            at: &[WALL_FRONT, WALL_BACK],
            work: |e| fillet(e, T / 2.0),
            comes: Comes::Exactly(WALL_VOLUME - 2.0 * quarter(T / 2.0) * 20.0),
            faces: None,
        },
        Row {
            name: "both edges of the top of the wall bevelled 1",
            body: Body::Wall,
            at: &[WALL_FRONT, WALL_BACK],
            work: |e| chamfer(e, T / 2.0),
            comes: Comes::Exactly(WALL_VOLUME - 2.0 * (T / 2.0) * (T / 2.0) / 2.0 * 20.0),
            faces: None,
        },
        Row {
            name: "one edge of the top of the wall rounded R2",
            body: Body::Wall,
            at: &[WALL_FRONT],
            work: |e| fillet(e, T),
            comes: Comes::Exactly(WALL_VOLUME - quarter(T) * 20.0),
            faces: None,
        },
        Row {
            name: "one edge of the top of the wall bevelled 2",
            body: Body::Wall,
            at: &[WALL_FRONT],
            work: |e| chamfer(e, T),
            comes: Comes::Exactly(WALL_VOLUME - T * T / 2.0 * 20.0),
            faces: None,
        },
        Row {
            name: "both edges of the top of the wall rounded R2",
            body: Body::Wall,
            at: &[WALL_FRONT, WALL_BACK],
            work: |e| fillet(e, T),
            comes: Comes::Exactly(20.0 * (16.0 + 4.0 * PI / 3.0 - 1.732_050_807_568_877_2)),
            faces: None,
        },
        Row {
            name: "both edges of the top of the wall bevelled 2",
            body: Body::Wall,
            at: &[WALL_FRONT, WALL_BACK],
            work: |e| chamfer(e, T),
            comes: Comes::Refused,
            faces: None,
        },
        Row {
            name: "one edge of the top of the wall rounded R2.02",
            body: Body::Wall,
            at: &[WALL_FRONT],
            work: |e| fillet(e, T * 1.01),
            // rolled on the far edge of the top, the ball touching the front and that edge
            comes: Comes::Exactly(382.490_747),
            faces: None,
        },
    ]
}

/// Every blend of the table.
fn rows() -> Vec<Row> {
    let mut all = l_rows();
    all.extend(wall_rows());
    all
}

/// How far a volume may stand from the one worked out, as a share of it.
const SAME_SHARE: f64 = 1e-6;

/// The body of `body` landed as `BODY` on `k`.
fn made(k: &mut Kernel, body: Body) {
    match body {
        Body::L => {
            let along_x = block_at(Vec3 { x: 20.0, y: T, z: 10.0 }, Point3::ORIGIN, Combine::NewBody);
            let along_y = block_at(Vec3 { x: T, y: 20.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody);
            k.apply(Ask::new_body(FIRST, along_x)).expect("a wall along X");
            k.apply(Ask::new_body(SECOND, along_y)).expect("a wall along Y");
            let work = Work::Boolean(BooleanAsk {
                tool: BodyKey::from_bits(SECOND),
                joining: Joining::Add,
                carry: qymcad_math::Placement::IDENTITY,
            });
            k.apply(Ask::on(Lands { body: BODY, from: FIRST }, work, Intent::AddsVolume)).expect("the L");
        }
        Body::Wall => {
            let wall = block_at(Vec3 { x: 20.0, y: T, z: 10.0 }, Point3::ORIGIN, Combine::NewBody);
            k.apply(Ask::new_body(BODY, wall)).expect("the wall");
        }
    }
}

#[test]
fn every_blend_of_a_thin_wall_lands_the_volume_worked_out_or_is_refused() {
    let mut faults = Vec::new();
    for row in rows() {
        let mut k = Kernel::new();
        made(&mut k, row.body);
        let edges = EdgeChoice::Named { edges: row.at.iter().map(|at| k.edge(BODY, *at)).collect() };
        let landed = k.apply(Ask::on(Lands { body: OUT, from: BODY }, (row.work)(edges), Intent::ChangesFaces));
        if let Err(refused) = landed {
            if matches!(row.comes, Comes::Exactly(_)) {
                faults.push(format!("{}: refused {:?}", row.name, refused.reason));
            }
            continue;
        }
        let Comes::Exactly(want) = row.comes else {
            faults.push(format!("{}: landed {} mm^3", row.name, k.volume(OUT)));
            continue;
        };
        let sound = k.ask(&Question::Validity { body: BodyKey::from_bits(OUT) });
        if !matches!(sound, Answer::Validity(Validity::Sound)) {
            faults.push(format!("{}: landed {sound:?}", row.name));
        }
        let faces = k.faces(OUT).len();
        if row.faces.is_some_and(|want| want != faces) {
            faults.push(format!("{}: {faces} faces, not the eight of the L and one round for each upright", row.name));
        }
        let volume = k.volume(OUT);
        if ((volume - want) / want).abs() > SAME_SHARE {
            faults.push(format!("{}: {volume} mm^3, not {want}", row.name));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
