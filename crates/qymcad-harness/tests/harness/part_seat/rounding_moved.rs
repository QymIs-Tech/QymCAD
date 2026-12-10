//! A ROUNDING ON A BODY WHOSE SKETCH WAS MOVED KEEPS ITS EDGE IN THE TOOL: the block rounded on its top front edge, the
//! block a piece of the body a larger post joined after it makes; the block's sketch moved onto the top of the post -
//! the block now stands in the body of its own extrusion - and the rounding, reopened by its row, holds its edge, and
//! Enter leaves it built.

use qymcad_doc::{AnyId, FeatureCode};
use qymcad_harness::{Driver, Fixture, ToolUse, Typed};
use qymcad_math::{Point2, Point3};
use qymcad_rebuild::NodeOutcome;
use qymcad_tool::{Aim, code};

use super::SKETCH;
use crate::part_placed::edges_held;
use crate::part_profile::{PLANE_XY, refusals, sketch};
use crate::start;

/// The state of the node `row` in the derived data the window holds.
fn outcome(driver: &Driver, row: AnyId) -> Option<NodeOutcome> {
    let AnyId::Node(id) = row else { return None };
    driver.harness().read(|read| read.derived().node(id).map(|n| n.outcome.clone())).flatten()
}

/// A ROUNDING ON A BODY WHOSE SKETCH WAS MOVED, REOPENED, HOLDS ITS EDGE AND APPLIES: the block 40 x 30 x 10, a post
/// 20 x 20 x 40 beside it joined to the part's body (the block a piece of the post's body), the block's top front
/// edge rounded R1; the block's sketch moved onto the top of the post; the rounding built, reopened by its row - its
/// edge held - Enter: nothing refused, the tool put down, the rounding built. Reported behaviour: the rounding lost its
/// edge once the sketch under its body was put on another face.
#[test]
fn a_rounding_on_a_body_whose_sketch_was_moved_reopened_holds_its_edge_and_applies() {
    let mut driver = start("rounding-sketch-moved");
    Fixture::Block.build(&mut driver).expect("the block");
    sketch(&mut driver, PLANE_XY, |driver| {
        let rect = driver.tool("sketch", code!("rect")).expect("the rectangle");
        let corners = vec![Aim::Sheet(Point2 { x: -30.0, y: 0.0 }), Aim::Sheet(Point2 { x: -10.0, y: 20.0 })];
        driver.use_tool(&ToolUse::drawn(rect, corners)).expect("the post's square");
    });
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    let post = ToolUse::of(
        extrude,
        vec![Aim::Face(Point3 { x: -20.0, y: 10.0, z: 0.0 })],
        vec![Typed::number(code!("length"), 40.0)],
    );
    driver.use_tool(&post).expect("the post");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    let rounded = ToolUse::of(
        fillet,
        vec![Aim::Edge(Point3 { x: 20.0, y: 0.0, z: 10.0 })],
        vec![Typed::number(code!("radius"), 1.0)],
    );
    driver.use_tool(&rounded).expect("the top front edge rounded");
    let rounding = driver.last_node(Some(FeatureCode::Fillet)).expect("GUARD: the rounding laid");
    assert_eq!(outcome(&driver, rounding), Some(NodeOutcome::Built), "GUARD: the rounding is built");
    let seat = driver.tool("part", code!("sketch-seat")).expect("the move of a sketch");
    driver.take(&seat).expect("taken");
    driver.click_aim(&Aim::Named(SKETCH.to_owned())).expect("the row of the block's sketch clicked");
    driver.click_aim(&Aim::Face(Point3 { x: -20.0, y: 10.0, z: 40.0 })).expect("the top of the post clicked");
    driver.settle().expect("settled");
    if driver.tool_in_hand().is_some() {
        driver.enter().expect("the move applied");
        driver.settle().expect("settled");
    }
    let moved = outcome(&driver, rounding);
    driver.open_row(rounding).expect("the rounding reopened");
    driver.settle().expect("settled");
    let held = edges_held(&driver);
    let before = refusals(&driver).len();
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let in_hand = driver.tool_in_hand().is_some();
    let refused: Vec<String> = refusals(&driver).into_iter().skip(before).collect();
    let applied = outcome(&driver, rounding);
    driver.quit();
    assert!(
        moved == Some(NodeOutcome::Built)
            && held == 1
            && !in_hand
            && refused.is_empty()
            && applied == Some(NodeOutcome::Built),
        "moved: the rounding {moved:?}; reopened: {held} edges held; Enter: in hand {in_hand}, refused {refused:?}, \
         the rounding {applied:?}"
    );
}
