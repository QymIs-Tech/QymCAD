//! THE LEGS OF A BEVEL OF TWO LEGS FOLLOW THE AXES: the first leg lies on the face of an edge nearest the Z axis, then
//! the Y axis, then the X axis - the four edges of the top of a block bevelled 1 x 3 from their first side lay the leg
//! of 1 on the top and the leg of 3 down each side, every face of the bevel standing its middle 1.5 below the top.
//! Reported behaviour: by the walk of the body the four edges took their legs in no order, the diagonal ones alike and
//! the neighbours swapped.

use qymcad_kernel_port::{ChainReach, ChamferAsk, ChamferSize, EdgeChoice, Intent, ReferenceFace, Work};
use qymcad_math::{Length, Point3};

use crate::contract::fixture::{Ask, Kernel, Lands};

/// The block, a cube of 10 from the origin.
const BLOCK: u64 = 1;
/// The block bevelled.
const BEVELLED: u64 = 2;

/// The middles of the four top edges of the block.
const TOP: [Point3; 4] = [
    Point3 { x: 5.0, y: 0.0, z: 10.0 },
    Point3 { x: 10.0, y: 5.0, z: 10.0 },
    Point3 { x: 5.0, y: 10.0, z: 10.0 },
    Point3 { x: 0.0, y: 5.0, z: 10.0 },
];

/// The heights of the middles of the faces of the bevel `size` of the edges at `picks` of the block, mm: the faces
/// that lean, neither upright nor level.
fn bevelled(picks: &[Point3], size: ChamferSize) -> Vec<f64> {
    let mut k = Kernel::new();
    k.block(BLOCK, 10.0, Point3::ORIGIN);
    let edges = picks.iter().map(|at| k.edge(BLOCK, *at)).collect();
    let bevel = Work::Chamfer(ChamferAsk { edges: EdgeChoice::Named { edges }, size, chain: ChainReach::Tangent });
    k.apply(Ask::on(Lands { body: BEVELLED, from: BLOCK }, bevel, Intent::ChangesFaces)).expect("the bevel");
    k.faces(BEVELLED)
        .iter()
        .filter(|face| {
            let n = face.normal.get();
            n.z.abs() > 1e-6 && n.z.abs() < 1.0 - 1e-6
        })
        .map(|face| face.at.z)
        .collect()
}

/// Whether `heights` are `count` heights, each at `at`.
fn all_at(heights: &[f64], count: usize, at: f64) -> bool {
    heights.len() == count && heights.iter().all(|z| (z - at).abs() < 1e-6)
}

#[test]
fn the_four_edges_of_the_top_of_a_block_lay_their_first_leg_on_the_top() {
    let size = ChamferSize::TwoLegs { first: Length::mm(1.0), second: Length::mm(3.0), from: ReferenceFace::FirstSide };
    let leaning = bevelled(&TOP, size);
    assert!(
        all_at(&leaning, 4, 8.5),
        "the faces of the bevel stand their middles at heights {leaning:?}, not four at 8.5"
    );
}

/// THE BEVEL AT ITS LIMIT LAYS ITS LEGS BY THE SAME AXES: one top edge of the block bevelled 1 x 10 from its first
/// side, the leg of 10 the whole height of the side, is built by the exact construction of a blend at its limit; the
/// leg of 1 lies on the top as in the bevel below its limit, the face of the bevel standing its middle at z = 5.
#[test]
fn a_bevel_at_its_limit_lays_its_first_leg_on_the_top() {
    let size =
        ChamferSize::TwoLegs { first: Length::mm(1.0), second: Length::mm(10.0), from: ReferenceFace::FirstSide };
    let leaning = bevelled(&TOP[..1], size);
    assert!(
        all_at(&leaning, 1, 5.0),
        "the face of the bevel at its limit stands its middle at heights {leaning:?}, not one at 5"
    );
}

/// A BEVEL OF A RELEASED FILE KEEPS THE WALK: the four top edges of the block bevelled 1 x 3 from their first side by
/// the walk of the body, as a chamfer of a file of schema 2 with no face chosen is asked, lay the leg of 1 down each
/// side as the released program did, every face of the bevel standing its middle at 9.5.
#[test]
fn a_bevel_of_a_released_file_lays_its_legs_by_the_walk() {
    let size =
        ChamferSize::TwoLegs { first: Length::mm(1.0), second: Length::mm(3.0), from: ReferenceFace::FirstByWalk };
    let leaning = bevelled(&TOP, size);
    assert!(
        all_at(&leaning, 4, 9.5),
        "the faces of the bevel by the walk stand their middles at heights {leaning:?}, not four at 9.5"
    );
}
