//! A ROUNDING REFUSED COUNTS THE SMOOTH JUNCTIONS IT WAS NAMED: a block of 10 with its top front edge rounded R2 has
//! two smooth junctions, where the rounding meets the top and the front. A rounding R12 of the top back edge, past the
//! 8 of the top left, kept on its surface, is refused as too big; named with it none, one, both, or both and one again of the smooth
//! junctions, it says it passed over as many as were named, each once - not every smooth edge of the body.

use qymcad_kernel_port::{Combine, EdgeChoice, Intent, RefusalReason};
use qymcad_math::{Point3, Vec3};

use crate::contract::cross_shapes::{fillet, on_surface};
use crate::contract::fixture::{Ask, Kernel, Lands, block_at};

/// The block.
const BLOCK: u64 = 1;
/// The block with its top front edge rounded.
const ROUNDED: u64 = 2;
/// The rounding refused.
const OUT: u64 = 3;

/// The top front edge of the block, rounded R2 first.
const TOP_FRONT: Point3 = Point3 { x: 5.0, y: 0.0, z: 10.0 };
/// The top back edge, asked R12.
const TOP_BACK: Point3 = Point3 { x: 5.0, y: 10.0, z: 10.0 };
/// The smooth junctions of the rounding R2: with the top, 2 behind the front, and with the front, 2 below the top.
const ON_TOP: Point3 = Point3 { x: 5.0, y: 2.0, z: 10.0 };
const ON_FRONT: Point3 = Point3 { x: 5.0, y: 0.0, z: 8.0 };

/// One ask of the table: the smooth junctions named besides the top back edge, and how many of them are distinct.
struct Row {
    smooth: &'static [Point3],
    distinct: u32,
}

const ROWS: [Row; 4] = [
    Row { smooth: &[], distinct: 0 },
    Row { smooth: &[ON_TOP], distinct: 1 },
    Row { smooth: &[ON_TOP, ON_FRONT], distinct: 2 },
    Row { smooth: &[ON_TOP, ON_FRONT, ON_TOP], distinct: 2 },
];

#[test]
fn a_rounding_refused_counts_the_smooth_junctions_it_was_named_each_once() {
    let mut faults = Vec::new();
    for row in &ROWS {
        let mut k = Kernel::new();
        let block = block_at(Vec3 { x: 10.0, y: 10.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody);
        k.apply(Ask::new_body(BLOCK, block)).expect("the block");
        let front = EdgeChoice::Named { edges: vec![k.edge(BLOCK, TOP_FRONT)] };
        k.apply(Ask::on(Lands { body: ROUNDED, from: BLOCK }, fillet(front, 2.0), Intent::ChangesFaces))
            .expect("the top front edge rounded R2");
        let mut edges = vec![k.edge(ROUNDED, TOP_BACK)];
        edges.extend(row.smooth.iter().map(|at| k.edge(ROUNDED, *at)));
        // kept on its surface, the rounding past the faces is refused: kept on its edge it rolls on their far edges
        let asked = on_surface(fillet(EdgeChoice::Named { edges }, 12.0));
        let said = match k.apply(Ask::on(Lands { body: OUT, from: ROUNDED }, asked, Intent::ChangesFaces)) {
            Ok(_) => None,
            Err(refused) => {
                let RefusalReason::FilletRadiusTooBig { smooth_skipped, .. } = &refused.reason else {
                    faults.push(format!("{} named: refused {:?}", row.smooth.len(), refused.reason));
                    continue;
                };
                Some(*smooth_skipped)
            }
        };
        if said != Some(row.distinct) {
            faults.push(format!("{} named, {} distinct: said {said:?}", row.smooth.len(), row.distinct));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
