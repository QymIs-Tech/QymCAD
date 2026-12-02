//! A SKETCH PAST THE ROLLBACK BAR STAYS A SKETCH: the bar puts the bodies past it aside, not the sketches - a sketch
//! drawn after the place the bar is rolled back to is shown and taken by an operation there, the operation and the
//! sketch standing at the bar; the bar at the end, everything builds.
//!
//! Reported behaviour: with the timeline rolled back above where a sketch was made, the sketch was gone from the view
//! and nothing could be extruded from it.

use qymcad_doc::{AnyId, FeatureCode, Id, Node, SketchRec};
use qymcad_harness::{Button, Driver, End, Fixture, ToolUse, Typed};
use qymcad_math::{Point2, Point3};
use qymcad_phrase::key;
use qymcad_rebuild::NodeOutcome;
use qymcad_tool::{Aim, code};

use super::start;

/// The sketch drawn last.
fn last_sketch(driver: &mut Driver) -> Id<SketchRec> {
    driver.harness().read(|read| read.doc().sketches().ids().last()).flatten().expect("a sketch")
}

/// How every node of the timeline came out, in its order: built, past the bar, or why not.
fn outcomes(driver: &mut Driver) -> Vec<NodeOutcome> {
    driver
        .harness()
        .read(|read| {
            let order: Vec<Id<Node>> = read.doc().timeline().order().to_vec();
            order.iter().filter_map(|id| read.derived().node(*id).map(|node| node.outcome.clone())).collect()
        })
        .unwrap_or_default()
}

/// The menu of the row of the operation `node` opened by a right click and its item `item` pressed.
fn row_menu(driver: &mut Driver, node: AnyId, item: qymcad_phrase::Key) {
    let row = driver.tree_row_of(node).expect("the row");
    driver.click_with(row.center(), Button::Secondary).expect("the row's menu");
    driver.settle().expect("settled");
    let words = driver.say(item);
    driver.press_words(&words).expect("the item pressed");
    driver.settle().expect("settled");
}

/// The sketch `sketch` selected by its row and extruded `length` by the Extrude tool.
fn extruded(driver: &mut Driver, sketch: Id<SketchRec>, length: f64) {
    driver.select_row(AnyId::Sketch(sketch)).expect("the sketch's row selected");
    let tool = driver.tool("part", code!("extrude")).expect("the extrude tool");
    driver.use_tool(&ToolUse::of(tool, Vec::new(), vec![Typed::number(code!("length"), length)])).expect("extruded");
    driver.settle().expect("settled");
}

/// THE SCENARIO: the block 40 x 30 x 10; a sketch on XY with a circle of radius 5 about (40, 15) on the end of
/// the block, extruded 5; "Roll back to here" on the block's extrusion - the circle's sketch, past the bar, is shown;
/// extruded 3 there (lower than the first, so that one adds the rest), its new body builds while the bar stands; the
/// bar at the end, the block, the first cylinder and the second built.
#[test]
fn a_sketch_past_the_bar_is_shown_and_extruded_there_and_everything_builds_at_the_end() {
    let mut driver = start("sketch-past-bar");
    Fixture::Block.build(&mut driver).expect("the block");
    driver.put_down().expect("nothing in hand");
    let block = driver.last_node(Some(FeatureCode::Prism)).expect("the block's extrusion");
    let tool = driver.tool("part", code!("sketch")).expect("the sketch tool");
    let xy = Aim::Space(Point3 { x: 60.0, y: 15.0, z: 0.0 });
    // a plane picked opens the sketch at once and puts the tool down: the sketch open is checked by the circle drawn
    let _opened = driver.use_tool(&ToolUse { end: End::InHand, ..ToolUse::of(tool, vec![xy], Vec::new()) });
    let _down = driver.put_down();
    let circle = driver.tool("sketch", code!("circle")).expect("the circle tool");
    // on the right end of the block, half over it: what is extruded joins the block's body
    let clicks = vec![Aim::Sheet(Point2 { x: 40.0, y: 15.0 }), Aim::Sheet(Point2 { x: 45.0, y: 15.0 })];
    driver.use_tool(&ToolUse::drawn(circle, clicks)).expect("a circle drawn");
    driver.finish_open().expect("the sketch finished");
    let sketch = last_sketch(&mut driver);
    extruded(&mut driver, sketch, 5.0);
    row_menu(&mut driver, block, key!("act-rollback-here"));
    let rolled = outcomes(&mut driver);
    let shown = crate::tree::sketches_shown(&mut driver).contains(&sketch);
    extruded(&mut driver, sketch, 3.0);
    let at_the_bar = outcomes(&mut driver);
    row_menu(&mut driver, block, key!("act-clear-rollback"));
    let at_end = outcomes(&mut driver);
    driver.quit();
    let past = rolled.iter().filter(|outcome| **outcome == NodeOutcome::PastBar).count();
    assert!(past >= 1, "rolled back to the block, the first cylinder stands past the bar: {rolled:?}");
    assert!(shown, "the sketch past the bar is shown");
    let built = at_the_bar.iter().filter(|outcome| **outcome == NodeOutcome::Built).count();
    assert!(
        built == rolled.len() + 1 - past && at_the_bar.len() == rolled.len() + 1,
        "the new extrusion at the bar builds, the rest above the bar as before: {rolled:?} then {at_the_bar:?}"
    );
    assert!(at_end.iter().all(|outcome| *outcome == NodeOutcome::Built), "everything built at the end: {at_end:?}");
}
