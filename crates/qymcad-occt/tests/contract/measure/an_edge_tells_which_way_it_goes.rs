//! AN EDGE TELLS WHICH WAY IT GOES: the listing of the edges tells each sharp edge of a solid convex (an outer corner,
//! a blend takes material off) or concave (an inner corner, a blend lays material on), and a rounding chosen by rule
//! takes one kind or the other. A block has only convex edges; a block boss united on its top makes the four edges of
//! its root concave; a pocket cut in the top makes its rim convex and its floor and its upright corners concave; a
//! round boss makes its root circle concave and its top circle convex. Every sharp edge of a solid is told one way.

use qymcad_kernel_port::{Combine, Intent, Junction, Lean, Work};
use qymcad_math::{Point3, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands, Rod, block_at, rod_at};

/// The block every case starts from: 40 x 30 x 10.
const BLOCK: u64 = 1;
/// The body of a case.
const OUT: u64 = 2;
/// The size of the block.
const SIZE: Vec3 = Vec3 { x: 40.0, y: 30.0, z: 10.0 };

/// A case: what is done to the block, and how many convex and concave edges the body comes to.
struct Case {
    what: &'static str,
    work: Option<Change>,
    convex: usize,
    concave: usize,
}

/// A work on the block and what it means for the volume.
struct Change {
    work: Work,
    intent: Intent,
}

/// The counts of the body `body` of `k`: convex, concave, and sharp edges whose way is not told.
struct Counts {
    convex: usize,
    concave: usize,
    untold: usize,
}

fn counts(k: &Kernel, body: u64) -> Counts {
    let mut out = Counts { convex: 0, concave: 0, untold: 0 };
    for edge in k.edges(body) {
        match edge.junction {
            Junction::Sharp { lean: Some(Lean::Convex) } => out.convex += 1,
            Junction::Sharp { lean: Some(Lean::Concave) } => out.concave += 1,
            Junction::Sharp { lean: None } => out.untold += 1,
            Junction::Smooth | Junction::Seam => {}
        }
    }
    out
}

fn cases() -> Vec<Case> {
    let on_top = |size: Vec3| Point3 { x: 20.0 - size.x / 2.0, y: 15.0 - size.y / 2.0, z: 10.0 };
    let boss = Vec3 { x: 10.0, y: 10.0, z: 5.0 };
    let pocket = Vec3 { x: 10.0, y: 10.0, z: 5.0 };
    let sunk = Point3 { z: 5.0, ..on_top(pocket) };
    vec![
        Case { what: "a block", work: None, convex: 12, concave: 0 },
        Case {
            what: "a block boss on top",
            work: Some(Change { work: block_at(boss, on_top(boss), Combine::Add), intent: Intent::AddsVolume }),
            // the block's 12 and the boss's 4 top and 4 upright; its root
            convex: 20,
            concave: 4,
        },
        Case {
            what: "a pocket in the top",
            work: Some(Change { work: block_at(pocket, sunk, Combine::Cut), intent: Intent::RemovesVolumeInside }),
            // the block's 12 and the rim; the floor and the upright corners
            convex: 16,
            concave: 8,
        },
        Case {
            what: "a round boss on top",
            work: Some(Change {
                work: rod_at(Rod { radius: 5.0, height: 5.0 }, Point3 { x: 20.0, y: 15.0, z: 10.0 }, Combine::Add),
                intent: Intent::AddsVolume,
            }),
            // the block's 12 and the top circle; the root circle
            convex: 13,
            concave: 1,
        },
    ]
}

#[test]
fn every_sharp_edge_of_a_solid_is_told_convex_or_concave_as_its_corner_goes() {
    let mut faults = Vec::new();
    for case in cases() {
        let mut k = Kernel::new();
        k.apply(Ask::new_body(BLOCK, block_at(SIZE, Point3::ORIGIN, Combine::NewBody))).expect("the block");
        let body = match case.work {
            None => BLOCK,
            Some(Change { work, intent }) => {
                k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, intent)).expect("the work");
                OUT
            }
        };
        let got = counts(&k, body);
        if got.convex != case.convex || got.concave != case.concave || got.untold != 0 {
            faults.push(format!(
                "{}: {} convex, {} concave, {} untold; not {} and {}",
                case.what, got.convex, got.concave, got.untold, case.convex, case.concave
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
