//! ENTER PRESSED WHILE THE SURFACES ARE COUNTED TAKES THE COUNT, by the path of the person: the mesh brought in,
//! Recognise taken, the mesh clicked, and Enter while the bar says the surfaces are looked for - one exact body stands,
//! in one step of undo, and the bar was not waited for.
//!
//! Reported behaviour: the walls were counted, and Enter began the recognition from the first triangle.

use qymcad_doc::{AnyId, BodySlot, FeatureCode};
use qymcad_harness::NewDoc;
use qymcad_phrase::key;
use qymcad_rebuild::{BodyKey, Sheetness};
use qymcad_tool::code;

use crate::part_import::brought_in;
use crate::part_mesh_split::{seen_on, side};
use crate::start;

#[test]
fn enter_while_the_surfaces_are_counted_builds_the_mesh_counted() {
    let Some(path) = crate::private_samples::sample("grip.stl") else {
        eprintln!("PASSED OVER: grip.stl is not among the private samples");
        return;
    };
    let mut driver = start("recognise-once");
    brought_in(&mut driver, NewDoc::Part, "grip.stl", &std::fs::read(path).expect("the sample reads"));
    let AnyId::Node(mesh) = driver.last_node(Some(FeatureCode::MeshPiece)).expect("the mesh brought in") else {
        panic!("no node of the mesh")
    };
    let on_mesh = seen_on(&driver, BodyKey { node: mesh, slot: BodySlot::OWN });
    let steps = crate::undo_steps(&driver);
    let recognise = driver.tool("part", code!("recognise")).expect("the recognition");
    driver.take(&recognise).expect("taken");
    // the count waits for the workers, so it is not over when Enter is pressed however fast the machine
    let held = driver.harness().hold_workers();
    let at = driver.aim(&on_mesh).expect("the mesh is seen");
    driver.click_now(at, qymcad_harness::Button::Primary);
    driver.frames_seen(3, |_| {});
    let counting = driver.say(key!("recognise-counting"));
    let seen = crate::sketch::words_drawn(&driver).iter().any(|words| words.contains(&counting));
    drop(held);
    driver.enter().expect("Enter");
    driver.settle().expect("built");
    let made = driver.last_node(Some(FeatureCode::MeshRecognised));
    let steps = crate::undo_steps(&driver) - steps;
    let body =
        if let Ok(AnyId::Node(node)) = made { side(&driver, BodyKey { node, slot: BodySlot::OWN }) } else { None };
    driver.quit();
    assert!(seen, "GUARD: the surfaces are counted when Enter is pressed");
    assert_eq!(steps, 1, "steps of undo");
    assert!(body.as_ref().is_some_and(|body| body.sheet == Sheetness::Solid), "{made:?} came to {body:?}");
}
