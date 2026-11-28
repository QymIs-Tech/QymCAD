//! THE SIDES AND THE FEET OF A PLATE BETWEEN ITS BOSSES ROUNDED, on the person's own documents: the examples
//! `test_fillet_new.qcad` to `test_fillet_new_4.qcad` opened as the person opens them.

use qymcad_doc::FeatureCode;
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
        .now()
        .notes
        .iter()
        .filter(|note| matches!(note, NodeNote::Landing(LandingNote::EdgesDropped { .. })))
        .collect();
    assert!(
        matches!(rebuilt.now().outcome, Some(NodeOutcome::Built)) && dropped.is_empty(),
        "the rounding stands {:?}, edges left out {dropped:?}",
        rebuilt.now().outcome
    );
}

/// A rounding of a document as it stands: its outcome, what was said of it and how many faces its body holds.
struct Rounded {
    outcome: Option<NodeOutcome>,
    notes: Vec<NodeNote>,
    faces: usize,
}

/// The roundings of a document as the file held them and after every node was built again, in the order of the
/// timeline.
struct Rebuilt {
    saved: Vec<Rounded>,
    now: Vec<Rounded>,
}

impl Rebuilt {
    /// The last rounding as the file held it.
    fn saved(&self) -> &Rounded {
        self.saved.last().expect("GUARD: the document holds a rounding")
    }

    /// The last rounding built again.
    fn now(&self) -> &Rounded {
        self.now.last().expect("GUARD: the document holds a rounding")
    }
}

/// Every rounding of the document open, in the order of the timeline, read.
fn roundings(driver: &qymcad_harness::Driver) -> Vec<Rounded> {
    let read = driver.harness().read(|read| {
        let derived = read.derived();
        read.doc()
            .timeline()
            .in_order()
            .filter(|node| node.kind.code() == FeatureCode::Fillet)
            .map(|node| {
                let stands = derived.node(node.id);
                Rounded {
                    outcome: stands.map(|stands| stands.outcome.clone()),
                    notes: stands.map(|stands| stands.notes.clone()).unwrap_or_default(),
                    faces: derived.body(BodyKey::own(node.id)).map_or(0, |body| body.built.faces().len()),
                }
            })
            .collect()
    });
    read.expect("the program runs")
}

/// The example `name` opened as the person opens it and every node built again from the Edit menu, its roundings read
/// before and after; the program started for it under the name of the example.
fn rebuilt(name: &str) -> Rebuilt {
    let mut driver = start(name.trim_end_matches(".qcad"));
    let path = crate::tree_released::example(&driver, name);
    driver.open(&path).expect("the example opens");
    driver.settle().expect("the example is read");
    let saved = roundings(&driver);
    // the file holds its finished geometry: every node built again, as a person asks it of the menu
    driver.menu(&[key!("menu-edit"), key!("menu-rebuild")]).expect("Edit -> Rebuild everything");
    driver.settle().expect("every node built again");
    let now = roundings(&driver);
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
        matches!(rebuilt.now().outcome, Some(NodeOutcome::Built))
            && rebuilt.now().notes.is_empty()
            && rebuilt.now().faces == rebuilt.saved().faces + 2,
        "the rounding stands {:?} with notes {:?} and {} faces, the file held {}",
        rebuilt.now().outcome,
        rebuilt.now().notes,
        rebuilt.now().faces,
        rebuilt.saved().faces
    );
}

/// THE FOOT OF A BOSS WHOSE SIDE IS ONE CYLINDER WITH THE PLATE'S ROUND CORNER ROUNDS R5 WHOLE, on the person's
/// document: the example opened - a plate whose corners are arcs of the radius of its bosses and about their axes, so
/// the side of a boss and the corner of the plate below it are one face, two feet already rounded - and every node
/// built again from the Edit menu: the rounding R5 of the third foot is built with nothing said. Reported behaviour: a
/// hole in the body after the rounding R5, the face of the boss and the corner left with crossed boundaries, the node
/// marked with a warning.
#[test]
fn the_foot_of_a_boss_whose_side_is_one_cylinder_with_the_round_corner_of_the_plate_rounds_r5_with_nothing_said() {
    let rebuilt = rebuilt("test_fillet_new_3.qcad");
    assert!(
        matches!(rebuilt.now().outcome, Some(NodeOutcome::Built)) && rebuilt.now().notes.is_empty(),
        "the rounding R5 stands {:?} with notes {:?}",
        rebuilt.now().outcome,
        rebuilt.now().notes
    );
}

/// EVERY FOOT OF A PLATE WITH TANGENT AND SLANTED SIDES RUNS OUT AT BOTH ENDS, on the person's document: the example
/// opened - three bosses on a plate whose bottom side runs tangent into two of them and whose other sides leave them
/// slanted, their feet rounded R2, R4 and R2 with "Keep surface" off - and every node built again from the Edit menu:
/// each rounding is built with nothing said and the bodies hold 15, 18 and 22 faces - each end running out along the
/// top edge of the side it meets, to a point at a tangent side and cut low at a slanted one, two faces at every
/// rounding more than its ends cut by the sides. Reported behaviour: some ends ran out and others were cut up to R,
/// even the two ends of one rounding, and "Keep surface" changed only some of them.
#[test]
fn every_foot_of_a_plate_with_tangent_and_slanted_sides_runs_out_at_both_ends() {
    let rebuilt = rebuilt("test_fillet_new_4.qcad");
    let faces: Vec<usize> = rebuilt.now.iter().map(|rounded| rounded.faces).collect();
    let said: Vec<String> = rebuilt
        .now
        .iter()
        .filter(|rounded| !matches!(rounded.outcome, Some(NodeOutcome::Built)) || !rounded.notes.is_empty())
        .map(|rounded| format!("{:?} with notes {:?}", rounded.outcome, rounded.notes))
        .collect();
    assert!(said.is_empty() && faces == [15, 18, 22], "faces {faces:?}, not built with nothing said: {said:?}");
}
