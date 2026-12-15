//! THE TOOL "CLEAR POCKET" BY ITS RULES, from the click: the top of the copy of the block drilled through, selected
//! before the command, is taken at once - its outline the wall, its hole passed over - and the path drawn before
//! Enter; Enter adds the pocket as one step and undo takes it back. A boss standing on the floor is its island, and
//! stays one when the pocket is reopened and changed. Its row "Pocket 1" double-clicked
//! reopens "Clear pocket" - not "Cut contour" - on it: the stepover typed changes the pocket as one step.

use qymcad_cam::{OperationKind, PocketRecord};
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point3;
use qymcad_phrase::key;
use qymcad_tool::{Aim, FieldKey, code};

use crate::machining::{cam_operations, cam_section, cut_pixels};

/// The top of the copy of the block clicked clear of its hole or boss, and "Clear pocket" run, left in hand.
fn pocket_on_the_top(driver: &mut Driver) {
    let top = Aim::Face(Point3 { x: 5.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height });
    let run = qymcad_harness::RunOn { aim: &top, command: code!("pocket"), ends: qymcad_harness::RunEnds::InHand };
    qymcad_harness::run_on(driver, run).expect("the command run on the top of the copy");
}

/// The pockets the section holds.
fn pockets(driver: &Driver) -> Vec<PocketRecord> {
    cam_operations(driver, |kind| match kind {
        OperationKind::Pocket(pocket) => Some(pocket.clone()),
        OperationKind::Contour(_) | OperationKind::Drill(_) | OperationKind::Engrave(_) => None,
    })
}

#[test]
fn the_top_with_a_hole_selected_before_clear_pocket_is_cleared_over_the_hole_as_one_step() {
    let mut driver = crate::start("machining-pocket-enter");
    Fixture::HoleBlockOnSetup.build(&mut driver).expect("the block with a hole on its setup");
    let steps = driver.undo_steps().expect("the steps");
    let before = cut_pixels(&mut driver);
    pocket_on_the_top(&mut driver);
    let drawn = cut_pixels(&mut driver);
    assert!(drawn > before + 50, "the path of the pocket is not drawn before Enter: {drawn} pixels, {before} before");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let made = pockets(&driver);
    assert_eq!(made.len(), 1, "one pocket is made");
    assert!(made[0].islands.is_empty(), "a hole going down leaves a column of material over it");
    assert_eq!(driver.undo_steps().expect("the steps"), steps + 1, "the pocket is not one step");
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert!(pockets(&driver).is_empty(), "undo left the pocket");
    driver.quit();
}

#[test]
fn a_pocket_is_reopened_from_its_row_by_its_own_tool_and_its_stepover_changed_in_one_step() {
    let mut driver = crate::start("machining-pocket-reopened");
    Fixture::HoleBlockOnSetup.build(&mut driver).expect("the block with a hole on its setup");
    pocket_on_the_top(&mut driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let row = qymcad_harness::plan_row_words(&driver, key!("cam-plan-pocket-row"), 1);
    driver.double_click_words(&row).expect("the row of the pocket double-clicked");
    driver.settle().expect("the program comes to rest");
    let steps = driver.undo_steps().expect("the steps");
    // the stepover is a field of "Clear pocket" alone: "Cut contour" reopened on the pocket has none
    driver.type_field(&FieldKey::of(code!("stepover")), "1.5").expect("the stepover typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let made = pockets(&driver);
    assert_eq!(made.len(), 1, "the pocket reopened was made again or lost, not changed");
    assert!((made[0].stepover.mm - 1.5).abs() <= qymcad_math::tol::SAME_POINT.mm, "the stepover typed is not kept");
    assert_eq!(cam_section(&driver).operations().count(), 1, "another operation was made");
    assert_eq!(driver.undo_steps().expect("the steps"), steps + 1, "the change is not one step");
    driver.quit();
}

/// A BOSS STANDING ON THE FLOOR IS THE ISLAND OF ITS POCKET, AND STAYS ONE THROUGH A CHANGE: what the edges of the
/// record put back in the slot make is the same region.
#[test]
fn a_boss_on_the_floor_is_an_island_and_stays_one_when_the_pocket_is_changed() {
    let mut driver = crate::start("machining-pocket-boss");
    Fixture::BlockWithBossAndBore.build(&mut driver).expect("the block with a boss");
    qymcad_harness::machining_on(&mut driver).expect("the Machining turned on");
    let floor = Aim::Face(Point3 { x: 5.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height });
    qymcad_harness::bring_in_at(&mut driver, &floor).expect("the part brought in");
    let setup = qymcad_harness::RunOn { aim: &floor, command: code!("setup"), ends: qymcad_harness::RunEnds::Applied };
    qymcad_harness::run_on(&mut driver, setup).expect("the part set up");
    pocket_on_the_top(&mut driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let made = pockets(&driver);
    assert_eq!(made.len(), 1, "one pocket is made");
    let names = |pocket: &PocketRecord| {
        let islands = pocket.islands.iter().map(|island| {
            let mut names: Vec<_> = island.edges.iter().map(|edge| edge.name).collect();
            names.sort();
            names
        });
        islands.collect::<Vec<_>>()
    };
    let before = names(&made[0]);
    assert_eq!(before.iter().map(Vec::len).collect::<Vec<_>>(), vec![4], "the boss is not the island");
    let row = qymcad_harness::plan_row_words(&driver, key!("cam-plan-pocket-row"), 1);
    driver.double_click_words(&row).expect("the row of the pocket double-clicked");
    driver.settle().expect("the program comes to rest");
    driver.type_field(&FieldKey::of(code!("stepover")), "1.5").expect("the stepover typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let changed = pockets(&driver);
    assert!((changed[0].stepover.mm - 1.5).abs() <= qymcad_math::tol::SAME_POINT.mm, "the stepover is not changed");
    assert_eq!(names(&changed[0]), before, "the pocket changed lost its island");
    driver.quit();
}
