//! THE SEAM OF TWO FACES FROM THE MENU, TO THE END: the fillet in hand on the block 40 x 30 x 10, its top right
//! clicked, "the edges between two faces" chosen and its front clicked - the slot holds the seam by its description;
//! Enter records the description (`TopoQuery::Between`), and the node opened again by its row holds it beside the
//! seam's edge and applies again as built with the description kept. Another edge clicked after the seam - on the
//! first take or reopened - lets the description go: the slot holds the seam and the edge by their names.

use qymcad_doc::{FeatureCode, TopoQuery};
use qymcad_harness::{Button, Driver, Fixture};
use qymcad_math::Point3;
use qymcad_rebuild::NodeOutcome;
use qymcad_tool::{Aim, Expansion, FieldKey, SlotFill, SlotKey, code};

use crate::part_rule::recorded_edges;
use crate::part_view::outcome_of;
use crate::start;

/// The middle of the top of the block, of its front, and of its top back edge.
const TOP: Point3 = Point3 { x: 20.0, y: 15.0, z: 10.0 };
const FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 5.0 };
const TOP_BACK: Point3 = Point3 { x: 20.0, y: 30.0, z: 10.0 };

/// The fillet taken on the block, the seam of its top and its front taken from the menu of the view.
fn seam_taken(name: &str) -> Driver {
    let mut driver = start(name);
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    let top = driver.aim(&Aim::Face(TOP)).expect("the top on the screen");
    driver.click_with(top, Button::Secondary).expect("the menu of the view");
    driver.settle().expect("settled");
    let words = driver.say(Expansion::Between.words());
    driver.press_words(&words).expect("the edges between two faces");
    driver.click_aim(&Aim::Face(FRONT)).expect("the front clicked");
    driver.settle().expect("settled");
    driver
}

/// Whether the slot of the edges of the tool in hand holds a description.
fn described(driver: &Driver) -> bool {
    let edges = SlotKey::of(code!("edges"));
    driver.harness().held(|tool| tool.state.slots.get(&edges).and_then(SlotFill::query).is_some()).unwrap_or(false)
}

#[test]
fn the_seam_from_the_menu_is_recorded_by_its_description_and_opens_and_applies_again_with_it() {
    let mut driver = seam_taken("seam-to-the-end");
    let mut faults = Vec::new();
    if !described(&driver) || driver.held_count("edges") != 1 {
        faults.push(format!("taken: described {}, {} values", described(&driver), driver.held_count("edges")));
    }
    driver.type_field(&FieldKey::of(code!("radius")), "1").expect("the radius typed");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    if !matches!(recorded_edges(&mut driver, FeatureCode::Fillet), Some(TopoQuery::Between { .. })) {
        faults.push(format!("applied: recorded {:?}", recorded_edges(&mut driver, FeatureCode::Fillet)));
    }
    let node = driver.last_node(Some(FeatureCode::Fillet)).expect("the node");
    driver.open_row(node).expect("reopened");
    driver.settle().expect("settled");
    if !described(&driver) || driver.held_count("edges") != 1 {
        faults.push(format!("reopened: described {}, {} values", described(&driver), driver.held_count("edges")));
    }
    driver.enter().expect("Enter again");
    driver.put_down().expect("put down again");
    if !matches!(recorded_edges(&mut driver, FeatureCode::Fillet), Some(TopoQuery::Between { .. })) {
        faults.push(format!("applied again: recorded {:?}", recorded_edges(&mut driver, FeatureCode::Fillet)));
    }
    if !matches!(outcome_of(&mut driver, FeatureCode::Fillet), Some(NodeOutcome::Built)) {
        faults.push(format!("applied again: {:?}", outcome_of(&mut driver, FeatureCode::Fillet)));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn an_edge_clicked_after_the_seam_lets_its_description_go_and_both_are_held_by_name() {
    let mut driver = seam_taken("seam-and-an-edge");
    driver.click_aim(&Aim::Edge(TOP_BACK)).expect("another edge clicked");
    driver.settle().expect("settled");
    let got = format!("described {}, {} values", described(&driver), driver.held_count("edges"));
    driver.quit();
    assert_eq!(got, "described false, 2 values");
}

#[test]
fn an_edge_clicked_after_the_seam_reopened_keeps_the_seam_and_the_edge_by_name() {
    let mut driver = seam_taken("seam-reopened-and-an-edge");
    driver.type_field(&FieldKey::of(code!("radius")), "1").expect("the radius typed");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let node = driver.last_node(Some(FeatureCode::Fillet)).expect("the node");
    driver.open_row(node).expect("reopened");
    driver.settle().expect("settled");
    driver.click_aim(&Aim::Edge(TOP_BACK)).expect("another edge clicked");
    driver.settle().expect("settled");
    let got = format!("described {}, {} values", described(&driver), driver.held_count("edges"));
    driver.quit();
    assert_eq!(got, "described false, 2 values");
}

/// THE SEAM FROM THE MENU TAKES EVERY EDGE OF THE SEAM AN EDIT UPSTREAM CUTS IT INTO: on the block with a boss and a
/// bore, the seam of the top of the plate and the front of the boss taken from the menu and rounded R1; the bore opened
/// again by its row and widened to 12 - it cuts the seam in two, x 10 .. 20 - sqrt 11 and 20 + sqrt 11 .. 30. The
/// rounding stays built, recorded by its description, its edges the pieces of the seam. Reported behaviour: a seam
/// rounding kept the edge it was clicked as and went red when the edge was cut.
#[test]
fn the_seam_from_the_menu_takes_every_edge_of_the_seam_an_edit_upstream_cuts_it_into() {
    let mut driver = start("seam-after-an-edit");
    Fixture::BlockWithBossAndBore.build(&mut driver).expect("the block with a boss and a bore");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    let plate_top = driver.aim(&Aim::Face(Point3 { x: 5.0, y: 5.0, z: 10.0 })).expect("the top of the plate");
    driver.click_with(plate_top, Button::Secondary).expect("the menu of the view");
    driver.settle().expect("settled");
    let words = driver.say(Expansion::Between.words());
    driver.press_words(&words).expect("the edges between two faces");
    driver.click_aim(&Aim::Face(Point3 { x: 20.0, y: 10.0, z: 15.0 })).expect("the front of the boss clicked");
    driver.settle().expect("settled");
    driver.type_field(&FieldKey::of(code!("radius")), "1").expect("the radius typed");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let bore = driver.last_node(Some(FeatureCode::Hole)).expect("the bore");
    driver.open_row(bore).expect("the bore reopened");
    driver.settle().expect("settled");
    driver.type_field(&FieldKey::of(code!("diameter")), "12").expect("the diameter typed");
    driver.enter().expect("Enter on the bore");
    driver.put_down().expect("put down");
    driver.settle().expect("the rebuild");
    let outcome = outcome_of(&mut driver, FeatureCode::Fillet);
    let recorded = recorded_edges(&mut driver, FeatureCode::Fillet);
    driver.quit();
    assert!(
        matches!(outcome, Some(NodeOutcome::Built)) && matches!(recorded, Some(TopoQuery::Between { .. })),
        "after the bore widened: {outcome:?}, recorded {recorded:?}"
    );
}
