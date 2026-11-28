//! THE SIDES AND THE FEET OF A PLATE BETWEEN ITS BOSSES ROUNDED, on the person's own documents: the examples
//! `test_fillet_new.qcad` and `test_fillet_new_2.qcad` opened as the person opens them.

use qymcad_doc::{AnyId, FeatureCode};
use qymcad_kernel_port::LandingNote;
use qymcad_phrase::key;
use qymcad_rebuild::{BodyKey, NodeNote, NodeOutcome};

use crate::start;

/// THE ROUNDING OF THE THREE TOP SIDES OF A PLATE BETWEEN THREE BOSSES TAKES EVERY SIDE: the example opened and every
/// node built again - three bosses R5 standing on a plate whose outline runs round them, the three top edges of its
/// sides rounded R2 - the rounding is built and leaves none of the three edges out. Reported behaviour: only one edge
/// of the three was rounded, the seam of a boss lying under the end of a side's stripe, 1.13 mm round from its end.
#[test]
fn the_rounding_of_the_three_top_sides_of_a_plate_between_three_bosses_takes_every_side() {
    let rebuilt = rebuilt("test_fillet_new.qcad");
    let dropped: Vec<&NodeNote> = rebuilt
        .now
        .notes
        .iter()
        .filter(|note| matches!(note, NodeNote::Landing(LandingNote::EdgesDropped { .. })))
        .collect();
    assert!(
        matches!(rebuilt.now.outcome, Some(NodeOutcome::Built)) && dropped.is_empty(),
        "the rounding stands {:?}, edges left out {dropped:?}",
        rebuilt.now.outcome
    );
}

/// The last rounding of a document as it stands: its outcome, what was said of it and how many faces its body holds.
struct Rounded {
    outcome: Option<NodeOutcome>,
    notes: Vec<NodeNote>,
    faces: usize,
}

/// The last rounding of a document as the file held it and after every node was built again.
struct Rebuilt {
    saved: Rounded,
    now: Rounded,
}

/// The last rounding of the document open, read.
fn rounded(driver: &qymcad_harness::Driver) -> Rounded {
    let node = driver.last_node(Some(FeatureCode::Fillet)).expect("the rounding");
    let AnyId::Node(node) = node else { panic!("GUARD: the rounding is a node, {node:?}") };
    let read = driver.harness().read(|read| {
        let derived = read.derived();
        let stands = derived.node(node);
        Rounded {
            outcome: stands.map(|stands| stands.outcome.clone()),
            notes: stands.map(|stands| stands.notes.clone()).unwrap_or_default(),
            faces: derived.body(BodyKey::own(node)).map_or(0, |body| body.built.faces().len()),
        }
    });
    read.expect("the program runs")
}

/// The example `name` opened as the person opens it and every node built again from the Edit menu, its last rounding
/// read before and after; the program started for it under the name of the example.
fn rebuilt(name: &str) -> Rebuilt {
    let mut driver = start(name.trim_end_matches(".qcad"));
    let path = crate::tree_released::example(&driver, name);
    driver.open(&path).expect("the example opens");
    driver.settle().expect("the example is read");
    let saved = rounded(&driver);
    // the file holds its finished geometry: every node built again, as a person asks it of the menu
    driver.menu(&[key!("menu-edit"), key!("menu-rebuild")]).expect("Edit -> Rebuild everything");
    driver.settle().expect("every node built again");
    let now = rounded(&driver);
    driver.quit();
    Rebuilt { saved, now }
}

/// THE END OF A FOOT ROUNDED ON ITS EDGE RUNS OUT ALONG THE TOP EDGE OF THE SIDE TANGENT TO ITS BOSS, on the person's
/// document: the example opened - a plate whose sides run tangent into its bosses, the foot of a boss rounded R2 with
/// "Keep surface" off, saved cut by the side - and every node built again from the Edit menu: the rounding is built
/// with nothing said, and its body holds two faces more than the file held: at the end where the side below runs
/// tangent into the boss the ball rolls on the top edge of the side to nothing; at the other, past a slanted side, it
/// rolls on the top edge of that side until it touches it and is cut there low. Reported behaviour: the end was cut
/// by the side whether "Keep surface" was on or off.
#[test]
fn the_end_of_a_foot_rounded_on_its_edge_runs_out_along_the_top_edge_of_the_side_tangent_to_its_boss() {
    let rebuilt = rebuilt("test_fillet_new_2.qcad");
    assert!(
        matches!(rebuilt.now.outcome, Some(NodeOutcome::Built))
            && rebuilt.now.notes.is_empty()
            && rebuilt.now.faces == rebuilt.saved.faces + 2,
        "the rounding stands {:?} with notes {:?} and {} faces, the file held {}",
        rebuilt.now.outcome,
        rebuilt.now.notes,
        rebuilt.now.faces,
        rebuilt.saved.faces
    );
}
