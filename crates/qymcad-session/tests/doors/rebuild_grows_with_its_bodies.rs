//! THE LOOKING OF A REBUILD FOR ITS BODIES GROWS WITH THE BODIES AND NO FASTER: a document of twice as many blocks, each
//! rounded, is built anew with at most two and a half times the entries read ([`WorkKind::BodySought`]). A walk of all
//! the bodies of a wave for each of its bodies reads four times as many.

use qymcad_doc::Combine;
use qymcad_math::Vec3;
use qymcad_math::work::WorkKind;

use crate::bench::{Bench, Block, rounding_of, work_of};

/// How many blocks the smaller document holds; the bigger holds twice as many.
const BLOCKS: u32 = 24;
/// The most the entries read may grow, times ten, as the bodies double.
const MOST_TENTHS: u64 = 25;

/// The entries read by the building anew of `blocks` blocks apart, each rounded along its upright edges.
fn sought(blocks: u32) -> u64 {
    let mut bench = Bench::new(&format!("rebuild-grows-{blocks}"));
    for piece in 0..blocks {
        let block = bench.box_primitive(Block {
            size: Vec3 { x: 5.0, y: 5.0, z: 5.0 + f64::from(piece) * 0.1 },
            at: Vec3 { x: f64::from(piece) * 10.0, y: 0.0, z: 0.0 },
            combine: Combine::NewBody,
        });
        let edges = bench.upright_edges(block);
        assert_eq!(edges.len(), 4, "GUARD: the block {piece} has four upright edges");
        let _rounded = bench.feature(rounding_of(block, edges));
    }
    bench.settle();
    assert_eq!(bench.failed_nodes(), Vec::new(), "GUARD: every rounding is built");
    work_of(|| bench.built_anew()).of(WorkKind::BodySought)
}

#[test]
fn twice_the_bodies_are_built_anew_by_twice_the_looking() {
    let small = sought(BLOCKS);
    let big = sought(BLOCKS * 2);
    assert!(small > 0, "GUARD: the looking is counted");
    assert!(big * 10 <= small * MOST_TENTHS, "{BLOCKS} blocks read {small} entries, twice as many {big}");
}
