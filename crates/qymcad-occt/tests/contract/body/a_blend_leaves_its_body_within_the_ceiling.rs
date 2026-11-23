//! A BLEND LEAVES ITS BODY WITHIN THE CEILING OF A RESULT: every rounding and bevel lands a body whose largest
//! tolerance of vertices, edges and faces is at most [`tol::HELD`], of the volume the blend takes off - an edge of a
//! block of 10 rounded R1 takes (1 - pi / 4) x 10 mm^3, bevelled 1 takes 5, bevelled 0.005 takes 1.25e-4; every edge
//! rounded R2 and the rim of the top of a cylinder of 5 x 10 rounded R1 (its section swept round the axis at its
//! centroid, Pappus) land sound. Measured: roundings leave 1e-7 here, bevels 1e-4 at their vertices.

use std::f64::consts::PI;

use qymcad_kernel_port::{Answer, BodyKey, EdgeChoice, Intent, Question};
use qymcad_math::{Point3, tol};

use crate::contract::cross_shapes::{chamfer, fillet};
use crate::contract::fixture::{Ask, Kernel, Lands};

/// The body blended.
const BODY: u64 = 1;
/// The blend.
const OUT: u64 = 2;

/// The body a row blends.
#[derive(Clone, Copy, Debug)]
enum Body {
    /// A block of 10 from the origin.
    Block,
    /// A cylinder of radius 5 and height 10 on the origin.
    Cylinder,
}

/// What a row takes off.
#[derive(Clone, Copy, Debug)]
enum Takes {
    /// Exactly so much, mm^3.
    Exactly(f64),
    /// Some volume, its amount not worked out here.
    SomeVolume,
}

/// One blend of the table.
struct Row {
    name: &'static str,
    body: Body,
    /// A point on the edge blended, or `None` for every edge.
    at: Option<Point3>,
    work: fn(EdgeChoice) -> qymcad_kernel_port::Work,
    takes: Takes,
    /// What tolerance the blend leaves.
    leaves: Leaves,
}

/// The tolerance a blend leaves, as measured.
#[derive(Clone, Copy, Debug)]
enum Leaves {
    /// A rounding of planes and cylinders: 1e-7 measured, at most [`ROUNDED`].
    Rounded,
    /// A bevel: 1e-4 at its vertices measured, at least [`BEVEL_VERTEX`].
    Bevelled,
}

/// The most a rounding of planes and cylinders leaves, mm.
const ROUNDED: f64 = 1e-6;

impl Leaves {
    /// Whether `t` is what the blend leaves, and within the ceiling of a result.
    fn holds(self, t: f64) -> bool {
        let band = match self {
            Leaves::Rounded => t > 0.0 && t <= ROUNDED,
            Leaves::Bevelled => t >= BEVEL_VERTEX,
        };
        band && t <= tol::HELD.mm
    }
}

/// The top front edge of the block.
const TOP_FRONT: Point3 = Point3 { x: 5.0, y: 0.0, z: 10.0 };
/// A point of the rim of the top of the cylinder.
const RIM: Point3 = Point3 { x: 5.0, y: 0.0, z: 10.0 };

/// What a rounding r of a right-angled edge takes across it, per its length: r^2 (1 - pi / 4).
fn rounding_section(r: f64) -> f64 {
    r * r * (1.0 - PI / 4.0)
}

fn rows() -> Vec<Row> {
    vec![
        Row {
            name: "an edge of the block rounded R1",
            body: Body::Block,
            at: Some(TOP_FRONT),
            work: |e| fillet(e, 1.0),
            takes: Takes::Exactly(rounding_section(1.0) * 10.0),
            leaves: Leaves::Rounded,
        },
        Row {
            name: "an edge of the block bevelled 1",
            body: Body::Block,
            at: Some(TOP_FRONT),
            work: |e| chamfer(e, 1.0),
            takes: Takes::Exactly(5.0),
            leaves: Leaves::Bevelled,
        },
        Row {
            name: "an edge of the block bevelled 0.005",
            body: Body::Block,
            at: Some(TOP_FRONT),
            work: |e| chamfer(e, 0.005),
            takes: Takes::Exactly(0.005 * 0.005 / 2.0 * 10.0),
            leaves: Leaves::Bevelled,
        },
        Row {
            name: "every edge of the block rounded R2",
            body: Body::Block,
            at: None,
            work: |e| fillet(e, 2.0),
            takes: Takes::SomeVolume,
            leaves: Leaves::Rounded,
        },
        Row {
            name: "the rim of the cylinder rounded R1",
            body: Body::Cylinder,
            at: Some(RIM),
            work: |e| fillet(e, 1.0),
            takes: Takes::Exactly(2.0 * PI * (5.0 - (10.0 - 3.0 * PI) / (3.0 * (4.0 - PI))) * rounding_section(1.0)),
            leaves: Leaves::Rounded,
        },
    ]
}

/// The tolerance a bevel leaves at its vertices at the least, mm: measured 1e-4 on every bevel, a thousand times the
/// 1e-7 a rounding of a plane leaves, so one answer for every body is no measure.
const BEVEL_VERTEX: f64 = 1e-5;

/// How far the volume taken off may stand from the one worked out, as a share of it.
const TAKEN_SHARE: f64 = 1e-6;

#[test]
fn every_blend_lands_its_body_within_the_ceiling_of_a_result() {
    let mut faults = Vec::new();
    for row in rows() {
        let mut k = Kernel::new();
        match row.body {
            Body::Block => k.block(BODY, 10.0, Point3::ORIGIN),
            Body::Cylinder => k.cylinder(BODY),
        }
        let edges = match row.at {
            Some(at) => EdgeChoice::Named { edges: vec![k.edge(BODY, at)] },
            None => EdgeChoice::Every,
        };
        if let Err(refused) = k.apply(Ask::on(Lands { body: OUT, from: BODY }, (row.work)(edges), Intent::ChangesFaces))
        {
            faults.push(format!("{}: refused {:?}", row.name, refused.reason));
            continue;
        }
        let answer = k.ask(&Question::Tolerance { body: BodyKey::from_bits(OUT) });
        let tolerance = if let Answer::Tolerance(t) = answer { Some(t.mm) } else { None };
        match tolerance {
            Some(t) if row.leaves.holds(t) => {}
            Some(_) | None => faults.push(format!("{}: tolerance {answer:?}, past {:?}", row.name, tol::HELD)),
        }
        let off = k.volume(BODY) - k.volume(OUT);
        match row.takes {
            Takes::Exactly(want) if ((off - want) / want).abs() <= TAKEN_SHARE => {}
            Takes::SomeVolume if off > 0.0 => {}
            Takes::Exactly(_) | Takes::SomeVolume => {
                faults.push(format!("{}: took off {off} mm^3, not {:?}", row.name, row.takes));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A ROUNDING REFUSED FOR ITS TOLERANCE IS TOLD AT ONCE, never tried at its limit or stepped back over: every edge of a
/// plate 20 x 20 x 2 rounded R1.2 crosses its roundings and comes out past the ceiling of a result, which no size a
/// hair smaller mends - it is refused after the one build of the size asked.
#[test]
fn a_rounding_past_the_ceiling_of_its_tolerance_is_refused_after_one_build() {
    let mut k = Kernel::new();
    let plate = crate::contract::fixture::block_at(
        qymcad_math::Vec3 { x: 20.0, y: 20.0, z: 2.0 },
        Point3::ORIGIN,
        qymcad_kernel_port::Combine::NewBody,
    );
    k.apply(Ask::new_body(1, plate)).expect("the plate");
    let run = qymcad_math::work::counted(|| {
        k.apply(Ask::on(Lands { body: 2, from: 1 }, fillet(EdgeChoice::Every, 1.2), Intent::ChangesFaces))
    });
    let built = run.work.of(qymcad_math::work::WorkKind::BlendBuilt);
    let got = run.answer;
    let Err(refused) = got else { panic!("the plate rounded R1.2 landed") };
    assert!(
        matches!(refused.reason, qymcad_kernel_port::RefusalReason::ToleranceOverCeiling { .. }) && built == 1,
        "refused {:?} after {built} builds",
        refused.reason
    );
}
