//! A ROUNDING OF TWO LEGS LAYS ITS FIRST LEG ON THE FACE ASKED, the other on the other face, and on the other face of
//! an edge turned: the top front edge of a block of 40 x 30 x 10 rounded by legs 1 and 3 from its first side (the top,
//! by the axes) leaves the top from y 1 to 30 - its middle at y 15.5 - and the front from z 0 to 7 - its middle at z
//! 3.5; turned, the top from y 3 (middle 16.5) and the front to z 9 (middle 4.5). One kernel asked both: the turned is
//! built again, not answered from what the kernel holds of the first.

use qymcad_kernel_port::{
    BlendOverflow, ChainReach, Combine, EdgeChoice, FilletAsk, FilletCorner, FilletPartial, FilletRadius,
    FilletSection, Intent, NameId, ReferenceFace, Work,
};
use qymcad_math::{Length, Point3, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands, block_at};

/// The block.
const BLOCK: u64 = 1;
/// The middle of the top front edge of the block.
const FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 10.0 };
/// How near the middle of a face stands to the one worked out, mm.
const WITHIN: f64 = 1e-6;

/// A rounding asked: its words, the body it lands as, the edges turned, and the middles of the top (Y) and the front
/// (Z) worked out.
struct Case {
    what: &'static str,
    body: u64,
    turned: Vec<NameId>,
    want: Point3,
}

/// The middle of the top of `body` along Y and of its front along Z.
fn middles(k: &Kernel, body: u64) -> Option<Point3> {
    let faces = k.faces(body);
    let top = faces.iter().find(|f| f.normal.get().z > 0.999)?.at.y;
    let front = faces.iter().find(|f| f.normal.get().y < -0.999)?.at.z;
    Some(Point3 { x: 0.0, y: top, z: front })
}

/// The rounding of the top front edge by legs 1 on the top and 3 on the front, `turned` the edges turned.
fn rounding(front: NameId, turned: Vec<NameId>) -> Work {
    Work::Fillet(FilletAsk {
        edges: EdgeChoice::Named { edges: vec![front] },
        radius: FilletRadius::TwoLegs {
            first: Length::mm(1.0),
            second: Length::mm(3.0),
            from: ReferenceFace::FirstSide,
        },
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
fn a_rounding_of_two_legs_lays_its_first_leg_on_the_face_asked_and_turned_on_the_other() {
    let mut k = Kernel::new();
    let block = block_at(Vec3 { x: 40.0, y: 30.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody);
    k.apply(Ask::new_body(BLOCK, block)).expect("the block");
    let front = k.edge(BLOCK, FRONT);
    let mut faults = Vec::new();
    let asked = [
        Case { what: "as asked", body: 2, turned: Vec::new(), want: Point3 { x: 0.0, y: 15.5, z: 3.5 } },
        Case { what: "turned", body: 3, turned: vec![front], want: Point3 { x: 0.0, y: 16.5, z: 4.5 } },
    ];
    for Case { what, body, turned, want } in asked {
        match k.apply(Ask::on(Lands { body, from: BLOCK }, rounding(front, turned), Intent::ChangesFaces)) {
            Err(refused) => faults.push(format!("{what}: refused {:?}", refused.reason)),
            Ok(_) => match middles(&k, body) {
                Some(got) if (got.y - want.y).abs() <= WITHIN && (got.z - want.z).abs() <= WITHIN => {}
                got => faults.push(format!("{what}: the top and the front stand at {got:?}, not {want:?}")),
            },
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
