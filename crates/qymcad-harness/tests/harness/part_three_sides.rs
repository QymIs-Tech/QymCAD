//! THE THREE SIDES OF A PLATE BETWEEN ITS BOSSES ROUNDED, on the person's own document: the example
//! `test_fillet_new.qcad` opened as the person opens it.

use qymcad_doc::{AnyId, FeatureCode};
use qymcad_kernel_port::LandingNote;
use qymcad_phrase::key;
use qymcad_rebuild::{NodeNote, NodeOutcome};

use crate::start;

/// THE ROUNDING OF THE THREE TOP SIDES OF A PLATE BETWEEN THREE BOSSES TAKES EVERY SIDE: the example opened and every
/// node built again - three bosses R5 standing on a plate whose outline runs round them, the three top edges of its
/// sides rounded R2 - the rounding is built and leaves none of the three edges out. Reported behaviour: only one edge
/// of the three was rounded, the seam of a boss lying under the end of a side's stripe, 1.13 mm round from its end.
#[test]
fn the_rounding_of_the_three_top_sides_of_a_plate_between_three_bosses_takes_every_side() {
    let mut driver = start("three-sides");
    let path = crate::tree_released::example(&driver, "test_fillet_new.qcad");
    driver.open(&path).expect("the example opens");
    driver.settle().expect("the example is read");
    // the file holds its finished geometry: every node built again, as a person asks it of the menu
    driver.menu(&[key!("menu-edit"), key!("menu-rebuild")]).expect("Edit -> Rebuild everything");
    driver.settle().expect("every node built again");
    let node = driver.last_node(Some(FeatureCode::Fillet)).expect("the rounding of the sides");
    let AnyId::Node(node) = node else { panic!("GUARD: the rounding is a node, {node:?}") };
    let derived = driver.harness().read(|read| read.derived().node(node).cloned()).flatten();
    driver.quit();
    let derived = derived.expect("GUARD: the rounding is derived");
    let dropped: Vec<&NodeNote> = derived
        .notes
        .iter()
        .filter(|note| matches!(note, NodeNote::Landing(LandingNote::EdgesDropped { .. })))
        .collect();
    assert!(
        matches!(derived.outcome, NodeOutcome::Built) && dropped.is_empty(),
        "the rounding stands {:?}, edges left out {dropped:?}",
        derived.outcome
    );
}
