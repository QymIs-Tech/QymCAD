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

/// A sketch opened on the face under `at` by a click of the sketch tool, a circle of radius `radius` about `round`
/// drawn in it, finished; the sketch made.
fn circle_on_face(driver: &mut Driver, at: Point3, round: Point2, radius: f64) -> Id<SketchRec> {
    let tool = driver.tool("part", code!("sketch")).expect("the sketch tool");
    // a face clicked opens the sketch at once and puts the tool down: the sketch open is checked by the circle drawn
    let _opened = driver.use_tool(&ToolUse { end: End::InHand, ..ToolUse::of(tool, vec![Aim::Face(at)], Vec::new()) });
    let _down = driver.put_down();
    let circle = driver.tool("sketch", code!("circle")).expect("the circle tool");
    let rim = Point2 { x: round.x + radius, y: round.y };
    driver.use_tool(&ToolUse::drawn(circle, vec![Aim::Sheet(round), Aim::Sheet(rim)])).expect("a circle drawn");
    driver.finish_open().expect("the sketch finished");
    last_sketch(driver)
}

/// A SKETCH ON A FACE OF AN OPERATION THE BAR PUTS ASIDE STAYS WHERE IT STOOD: the block, a boss of radius 6 and 2 high
/// on its top, a sketch with a circle on the boss's top; "Roll back to here" on the block's extrusion - the boss is
/// put aside, and the sketch on its top is still shown, where it stood. Reported behaviour: rolled back above the
/// operation a sketch lay on, the sketch drawn after it was gone from the view.
#[test]
fn a_sketch_on_a_face_of_an_operation_rolled_back_stays_shown_where_it_stood() {
    let mut driver = start("sketch-on-rolled-back-face");
    Fixture::Block.build(&mut driver).expect("the block");
    driver.put_down().expect("nothing in hand");
    let block = driver.last_node(Some(FeatureCode::Prism)).expect("the block's extrusion");
    let middle = Point2 { x: 20.0, y: 15.0 };
    let boss_sketch = circle_on_face(&mut driver, Point3 { x: 20.0, y: 15.0, z: 10.0 }, middle, 6.0);
    extruded(&mut driver, boss_sketch, 2.0);
    let on_boss = circle_on_face(&mut driver, Point3 { x: 20.0, y: 15.0, z: 12.0 }, middle, 3.0);
    let before = crate::tree::sketches_shown(&mut driver).contains(&on_boss);
    row_menu(&mut driver, block, key!("act-rollback-here"));
    let rolled = outcomes(&mut driver);
    let after = crate::tree::sketches_shown(&mut driver).contains(&on_boss);
    driver.quit();
    assert!(before, "the sketch on the boss is shown before the bar is rolled back");
    assert!(rolled.contains(&NodeOutcome::PastBar), "the boss stands past the bar: {rolled:?}");
    assert!(after, "the sketch on the boss is shown with the boss put aside");
}

/// THE SCENARIO OF A SKETCH ON A FACE ROLLED BACK, EXTRUDED: the block, a boss of radius 6 and 2 high on its
/// top, a second boss of radius 3 beside it on the block; a sketch with a circle of radius 2 drawn on the first boss's
/// top - its face read off the body the second boss leaves; "Roll back to here" on the first boss - the second is put
/// aside, the sketch stays shown; the sketch extruded 3 there builds at the bar; the rollback cleared, every node
/// built. Reported behaviour: the extrusion was refused as standing before what it reads, where the released program
/// built it - a sketch did not depend on the history.
#[test]
fn a_sketch_on_a_face_of_an_operation_rolled_back_is_extruded_at_the_bar_and_everything_builds() {
    let mut driver = start("sketch-rolled-back-extruded");
    Fixture::Block.build(&mut driver).expect("the block");
    driver.put_down().expect("nothing in hand");
    let boss_sketch =
        circle_on_face(&mut driver, Point3 { x: 15.0, y: 15.0, z: 10.0 }, Point2 { x: 15.0, y: 15.0 }, 6.0);
    extruded(&mut driver, boss_sketch, 2.0);
    let boss = driver.last_node(Some(FeatureCode::Prism)).expect("the boss");
    let beside = circle_on_face(&mut driver, Point3 { x: 33.0, y: 15.0, z: 10.0 }, Point2 { x: 33.0, y: 15.0 }, 3.0);
    extruded(&mut driver, beside, 2.0);
    let on_boss = circle_on_face(&mut driver, Point3 { x: 15.0, y: 15.0, z: 12.0 }, Point2 { x: 15.0, y: 15.0 }, 2.0);
    row_menu(&mut driver, boss, key!("act-rollback-here"));
    let shown = crate::tree::sketches_shown(&mut driver).contains(&on_boss);
    let rolled = outcomes(&mut driver);
    extruded(&mut driver, on_boss, 3.0);
    let at_the_bar = outcomes(&mut driver);
    let refused = driver.harness().told().iter().any(|told| told.tone == qymcad_phrase::Tone::Refusal);
    row_menu(&mut driver, boss, key!("act-clear-rollback"));
    let at_end = outcomes(&mut driver);
    driver.quit();
    assert!(shown, "the sketch on the boss is shown with the second boss put aside");
    assert!(
        at_the_bar.len() > rolled.len() && !refused,
        "the extrusion of the sketch at the bar is made, nothing refused: {rolled:?} then {at_the_bar:?}"
    );
    assert!(
        at_the_bar.iter().filter(|outcome| **outcome == NodeOutcome::PastBar).count()
            == rolled.iter().filter(|outcome| **outcome == NodeOutcome::PastBar).count()
            && at_the_bar.iter().all(|outcome| matches!(outcome, NodeOutcome::Built | NodeOutcome::PastBar)),
        "at the bar every node above it built: {at_the_bar:?}"
    );
    assert!(at_end.iter().all(|outcome| *outcome == NodeOutcome::Built), "everything built at the end: {at_end:?}");
}

/// How the node `node` came out.
fn outcome_of(driver: &mut Driver, node: Id<Node>) -> Option<NodeOutcome> {
    driver.harness().read(|read| read.derived().node(node).map(|built| built.outcome.clone())).flatten()
}

/// THE SCENARIO OF A PART ROLLED BACK: two blocks in an assembly, each the one operation of a part of its own,
/// the first made first; the first part stepped into by a double click on its row and "Roll back to here" on its
/// block; the block of the second part stays built, seen around the first in context and in the assembly once left -
/// each part has a timeline of its own. Reported behaviour: the timeline rolled back in one part, the other part and
/// the operations built after it were gone from the assembly and from the context of the first.
#[test]
fn a_part_rolled_back_leaves_the_other_part_built_in_context_and_in_the_assembly() {
    let mut driver = start("part-rolled-back");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    let blocks: Vec<Id<Node>> = driver
        .harness()
        .read(|read| {
            let timeline = read.doc().timeline();
            timeline.in_order().filter(|node| node.kind.code() == FeatureCode::Prism).map(|node| node.id).collect()
        })
        .unwrap_or_default();
    assert_eq!(blocks.len(), 2, "GUARD: two blocks, the timeline holds {blocks:?}");
    let first = blocks.first().copied().expect("the first block");
    let second = blocks.last().copied().expect("the second block");
    let part = driver.harness().read(|read| read.doc().node(first).map(|node| node.part)).flatten().expect("its part");
    // the fixture leaves the assembly worked in, or a part of it: the assembly either way
    let _root = driver.finish_open();
    driver.open_row(AnyId::Component(part)).expect("the first part's row double-clicked");
    driver.settle().expect("settled");
    row_menu(&mut driver, AnyId::Node(first), key!("act-rollback-here"));
    let in_context = outcome_of(&mut driver, second);
    driver.finish_open().expect("the assembly worked in again");
    let in_assembly = outcome_of(&mut driver, second);
    let own = outcome_of(&mut driver, first);
    driver.quit();
    assert_eq!(
        [own, in_context, in_assembly],
        [Some(NodeOutcome::Built), Some(NodeOutcome::Built), Some(NodeOutcome::Built)],
        "the rolled block, the other in context of the first, the other in the assembly"
    );
}
