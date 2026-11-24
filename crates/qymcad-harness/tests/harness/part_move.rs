//! A BODY OF THE PART MOVED BY ITS GIZMO: on the block, "Move" taken with the body selected before it or clicked after
//! it lays the arrows and rings of a gizmo at the body - selected before, at the middle of its box; 10 typed along X
//! moves the block 10 along X, its volume kept, one step of undo; a move with every number at zero stands unrefused,
//! changes nothing and makes no step.

use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point3;
use qymcad_tool::{Aim, FieldKey, code};

use crate::{body_measured, start};

/// The middle of the top of the block 40 x 30 x 10.
const TOP: Point3 = Point3 { x: 20.0, y: 15.0, z: 10.0 };

/// How far a bound may stand from the one worked out, mm: the display mesh of a block has its corners exact.
const WITHIN: f64 = 1e-6;

/// How the body comes into the tool.
#[derive(Clone, Copy, Debug)]
enum Given {
    /// Selected before the command.
    Before,
    /// Clicked with the tool in hand.
    After,
}

/// The block built and "Move" taken on its body as `given`, `along_x` typed and applied; the faults.
fn moved(given: Given, along_x: f64) -> Vec<String> {
    let mut driver = start(&format!("move-body-{given:?}-{along_x}"));
    Fixture::Block.build(&mut driver).expect("the block");
    let before = body_measured(&mut driver);
    let steps = crate::undo_steps(&driver);
    let tool = driver.tool("part", code!("gizmo-step")).expect("the move");
    match given {
        Given::Before => {
            driver.click_aim(&Aim::Face(TOP)).expect("the body selected");
            driver.take(&tool).expect("taken");
        }
        Given::After => {
            driver.take(&tool).expect("taken");
            driver.click_aim(&Aim::Face(TOP)).expect("the body clicked");
        }
    }
    driver.settle().expect("settled");
    let mut faults = Vec::new();
    let handles = driver.harness().held(|tool| tool.derived.handles.len()).unwrap_or(0);
    if handles == 0 {
        faults.push(format!("{given:?}: no gizmo at the body"));
    }
    // selected before, no point was clicked: the gizmo stands at the middle of the block's box
    if let Given::Before = given {
        let at = driver.harness().held(|tool| tool.state.memo.numbers()).unwrap_or_default();
        let near = |got: f64, want: f64| (got - want).abs() <= WITHIN;
        let stands = matches!(at.as_slice(), [x, y, z] if near(*x, 20.0) && near(*y, 15.0) && near(*z, 5.0));
        if !stands {
            faults.push(format!("{given:?}: the gizmo stands at {at:?}, not the middle of the block"));
        }
    }
    driver.type_field(&FieldKey::of(code!("move-x")), &format!("{along_x}")).expect("the shift typed");
    driver.settle().expect("settled");
    // a move of nothing is no fault: the tool stands unrefused, as any tool with nothing to apply
    let refused = driver.harness().held(|tool| matches!(tool.stage, qymcad_tool::Stage::Refused { .. }));
    if refused != Some(false) {
        faults.push(format!("{given:?} {along_x}: the tool stands refused before Enter: {refused:?}"));
    }
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let after = body_measured(&mut driver);
    let made = crate::undo_steps(&driver) - steps;
    let steps_want = usize::from(along_x.abs() > WITHIN);
    let was = before.bounds.centre();
    let now = after.bounds.centre();
    let shifted_right = if let Some(was) = was
        && let Some(now) = now
    {
        (now.x - was.x - along_x).abs() <= WITHIN && (now.y - was.y).abs() <= WITHIN
    } else {
        false
    };
    if !shifted_right {
        faults.push(format!("{given:?} {along_x}: the middle of the block from {was:?} to {now:?}"));
    }
    if (after.volume - before.volume).abs() > WITHIN * before.volume || made != steps_want {
        faults.push(format!("{given:?} {along_x}: volume {} -> {}, {made} steps of undo", before.volume, after.volume));
    }
    driver.quit();
    faults
}

#[test]
fn a_body_of_the_part_moves_by_its_gizmo_taken_before_or_after_it_is_picked_and_a_move_of_nothing_makes_no_step() {
    let mut faults = Vec::new();
    for given in [Given::Before, Given::After] {
        for along_x in [10.0, 0.0] {
            faults.extend(moved(given, along_x));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The middles of the boxes of the bodies of the document no node took in.
fn middles_standing(driver: &Driver) -> Vec<Point3> {
    driver
        .harness()
        .read(|read| {
            read.derived()
                .bodies()
                .values()
                .filter(|body| body.consumed_by.is_none())
                .filter_map(|body| body.built.mesh().bounds().centre())
                .collect()
        })
        .unwrap_or_default()
}

/// The bodies of the document no node took in.
fn bodies_standing(driver: &Driver) -> usize {
    driver
        .harness()
        .read(|read| read.derived().bodies().values().filter(|body| body.consumed_by.is_none()).count())
        .unwrap_or(0)
}

/// A COPY OF A BODY MOVED BY ITS GIZMO: on the block, "Move" taken on its body with "Create a copy" ticked and 50 typed
/// along X leaves the block where it was and a copy of it 50 along X - two bodies standing, one at the block's middle
/// and one 50 along X, of the same volume, one step of undo; the copy reopened by its row opens with "Create a copy"
/// ticked.
#[test]
fn a_copy_of_a_body_moved_by_its_gizmo_leaves_the_body_where_it_was() {
    let mut driver = start("move-body-copy");
    Fixture::Block.build(&mut driver).expect("the block");
    let before = body_measured(&mut driver);
    let standing = bodies_standing(&driver);
    let steps = crate::undo_steps(&driver);
    let tool = driver.tool("part", code!("gizmo-step")).expect("the move");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Face(TOP)).expect("the body clicked");
    let copy = qymcad_tool::SwitchIs { key: qymcad_tool::SwitchKey::of(code!("move-copy")), is: qymcad_tool::Lit::On };
    driver.set_switch(&copy).expect("a copy asked");
    driver.type_field(&FieldKey::of(code!("move-x")), "50").expect("the shift typed");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let mut faults = Vec::new();
    let now = bodies_standing(&driver);
    if now != standing + 1 {
        faults.push(format!("{standing} bodies before, {now} after: the copy did not stand beside the block"));
    }
    let made = crate::undo_steps(&driver) - steps;
    if made != 1 {
        faults.push(format!("{made} steps of undo"));
    }
    let after = body_measured(&mut driver);
    if (after.volume - before.volume).abs() > WITHIN * before.volume {
        faults.push(format!("volume {} -> {}", before.volume, after.volume));
    }
    // the block where it was and the copy 50 along X: the middles of the bodies standing
    let middles = middles_standing(&driver);
    let was = before.bounds.centre();
    let at = |shift: f64| {
        was.is_some_and(|was| {
            middles.iter().any(|m| (m.x - was.x - shift).abs() <= WITHIN && (m.y - was.y).abs() <= WITHIN)
        })
    };
    if !at(0.0) || !at(50.0) {
        faults.push(format!("the block stood at {was:?}, the bodies stand at {middles:?}"));
    }
    let node = driver.last_node(Some(qymcad_doc::FeatureCode::Move)).expect("the move");
    driver.open_row(node).expect("reopened");
    driver.settle().expect("settled");
    let ticked = driver.harness().held(|tool| tool.state.lit(&copy.key));
    if ticked != Some(qymcad_tool::Lit::On) {
        faults.push(format!("reopened with the copy {ticked:?}"));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}
