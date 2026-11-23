//! A PLATE WITH BOSSES ROUNDS AND BEVELS AT THEIR ROOTS: the part `examples/test_fillet_new.qcad` - a plate 5
//! thick with round bosses united on it, the rim where each boss meets the plate rounded - opens, and every node of it
//! builds; no node is refused.

use std::path::PathBuf;

use crate::bench::Bench;

#[test]
fn every_rounding_at_the_root_of_a_boss_on_the_plate_builds() {
    let mut bench = Bench::new("plate-bosses");
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/test_fillet_new.qcad");
    bench.opened_copy(&source, "test_fillet_new.qcad");
    let failed: Vec<String> =
        bench.failed_nodes().into_iter().map(|node| format!("{node:?}: {:?}", bench.state(node))).collect();
    assert!(failed.is_empty(), "refused: {failed:#?}\nsaid: {:#?}", bench.said());
}
