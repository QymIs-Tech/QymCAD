//! A ROUNDING OF TWO LEGS LAYS ITS FIRST LEG ON THE FACE ASKED, the other on the other face, and on the other face of
//! an edge turned: the top front edge of a block of 40 x 30 x 10 rounded by legs 1 and 3 from its first side (the top,
//! by the axes) leaves the top from y 1 to 30 - its middle at y 15.5 - and the front from z 0 to 7 - its middle at z
//! 3.5; turned, the top from y 3 (middle 16.5) and the front to z 9 (middle 4.5). One kernel asked both: the turned is
//! built again, not answered from what the kernel holds of the first.
//!
//! A CHORD 4 WIDE TURNED ABOUT ITS MIDDLE lays the legs the angle between the faces gives: across the right angle of
//! the edge 4 sin(45 deg + tilt) on the top and 4 sin(45 deg - tilt) on the front - turned 15 deg, 3.464 on the top
//! (middle y 16.732) and 2 on the front (middle z 4); turned -15 deg or the edge turned, the other way round; turned 0,
//! 2.828 on both, the chord's own rounding. Turned 50 deg the front keeps no leg: refused as the chord turned past
//! the faces.

use qymcad_kernel_port::{
    BlendOverflow, ChainReach, Combine, EdgeChoice, FilletAsk, FilletCorner, FilletPartial, FilletRadius,
    FilletSection, Intent, NameId, ReferenceFace, RefusalReason, Work,
};
use qymcad_math::{Angle, Length, Point3, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands, block_at};

/// The block.
const BLOCK: u64 = 1;
/// The middle of the top front edge of the block.
const FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 10.0 };
/// How near the middle of a face stands to the one worked out, mm.
const WITHIN: f64 = 1e-6;

/// A rounding asked: its words, the body it lands as, its size, the edges turned, and the middles of the top (Y) and
/// the front (Z) worked out, or none where it is refused.
struct Case {
    what: &'static str,
    body: u64,
    radius: FilletRadius,
    turned: Vec<NameId>,
    want: Option<Point3>,
}

/// Legs 1 on the reference face and 3 on the other, the first side by the axes.
const LEGS: FilletRadius =
    FilletRadius::TwoLegs { first: Length::mm(1.0), second: Length::mm(3.0), from: ReferenceFace::FirstSide };

/// A chord 4 wide turned by `deg`, the first side by the axes.
pub(crate) fn tilted(deg: f64) -> FilletRadius {
    FilletRadius::TiltedChord { width: Length::mm(4.0), tilt: Angle::degrees(deg), from: ReferenceFace::FirstSide }
}

/// The legs of a rounding of the top front edge: on the top and on the front, mm.
struct Legs {
    top: f64,
    front: f64,
}

/// The middles of the top and the front after the legs `legs`.
fn after(legs: &Legs) -> Point3 {
    Point3 { x: 0.0, y: legs.top.midpoint(30.0), z: 0.5 * (10.0 - legs.front) }
}

/// The middle of the top of `body` along Y and of its front along Z.
fn middles(k: &Kernel, body: u64) -> Option<Point3> {
    let faces = k.faces(body);
    let top = faces.iter().find(|f| f.normal.get().z > 0.999)?.at.y;
    let front = faces.iter().find(|f| f.normal.get().y < -0.999)?.at.z;
    Some(Point3 { x: 0.0, y: top, z: front })
}

/// The rounding of the top front edge at `radius`, `turned` the edges turned.
pub(crate) fn rounding(front: NameId, radius: FilletRadius, turned: Vec<NameId>) -> Work {
    Work::Fillet(FilletAsk {
        edges: EdgeChoice::Named { edges: vec![front] },
        radius,
        chain: ChainReach::Tangent,
        corner: FilletCorner::Ball,
        section: FilletSection::Circular,
        overflow: BlendOverflow::KeepEdge,
        partial: FilletPartial::Whole,
        spans: Vec::new(),
        turned,
    })
}

#[test]
fn a_rounding_of_two_legs_or_of_a_chord_turned_lays_its_first_leg_on_the_face_asked_and_turned_on_the_other() {
    let mut k = Kernel::new();
    let block = block_at(Vec3 { x: 40.0, y: 30.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody);
    k.apply(Ask::new_body(BLOCK, block)).expect("the block");
    let front = k.edge(BLOCK, FRONT);
    let mut faults = Vec::new();
    let high = 4.0 * 60.0_f64.to_radians().sin();
    let low = 4.0 * 30.0_f64.to_radians().sin();
    let even = 4.0 * std::f64::consts::FRAC_1_SQRT_2;
    let asked = [
        Case {
            what: "legs as asked",
            body: 2,
            radius: LEGS,
            turned: Vec::new(),
            want: Some(after(&Legs { top: 1.0, front: 3.0 })),
        },
        Case {
            what: "legs turned",
            body: 3,
            radius: LEGS,
            turned: vec![front],
            want: Some(after(&Legs { top: 3.0, front: 1.0 })),
        },
        Case {
            what: "chord turned 15",
            body: 4,
            radius: tilted(15.0),
            turned: Vec::new(),
            want: Some(after(&Legs { top: high, front: low })),
        },
        Case {
            what: "chord turned -15",
            body: 5,
            radius: tilted(-15.0),
            turned: Vec::new(),
            want: Some(after(&Legs { top: low, front: high })),
        },
        Case {
            what: "chord turned 15, edge turned",
            body: 6,
            radius: tilted(15.0),
            turned: vec![front],
            want: Some(after(&Legs { top: low, front: high })),
        },
        Case {
            what: "chord turned 0",
            body: 7,
            radius: tilted(0.0),
            turned: Vec::new(),
            want: Some(after(&Legs { top: even, front: even })),
        },
        Case { what: "chord turned 50", body: 8, radius: tilted(50.0), turned: Vec::new(), want: None },
    ];
    for Case { what, body, radius, turned, want } in asked {
        let landed =
            k.apply(Ask::on(Lands { body, from: BLOCK }, rounding(front, radius, turned), Intent::ChangesFaces));
        match (landed, want) {
            (Err(refused), None) if refused.reason == RefusalReason::ChordTiltPastFaces => {}
            (Err(refused), None) => {
                faults.push(format!("{what}: refused {:?}, not the tilt past the faces", refused.reason));
            }
            (Err(refused), Some(_)) => faults.push(format!("{what}: refused {:?}", refused.reason)),
            (Ok(_), None) => faults.push(format!("{what}: built, a refusal was wanted")),
            (Ok(_), Some(want)) => match middles(&k, body) {
                Some(got) if (got.y - want.y).abs() <= WITHIN && (got.z - want.z).abs() <= WITHIN => {}
                got => faults.push(format!("{what}: the top and the front stand at {got:?}, not {want:?}")),
            },
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
