//! THE TOOL "CLEAR POCKET" BY ITS RULES, from the click: the top of the copy of the block drilled through, selected
//! before the command, is taken at once - its outline the wall, its hole an island - and the path drawn before Enter;
//! Enter adds the pocket round its island as one step and undo takes it back. Its row "Pocket 1" double-clicked
//! reopens "Clear pocket" - not "Cut contour" - on it: the stepover typed changes the pocket as one step.

use qymcad_cam::{OperationKind, PocketRecord};
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point3;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{Aim, FieldKey, code};

use crate::machining::{cam_section, cut_pixels};

/// The top of the copy of the block clicked clear of its hole, and "Clear pocket" run, left in hand.
fn pocket_on_the_top(driver: &mut Driver) {
    let top = Aim::Face(Point3 { x: 5.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height });
    let run = qymcad_harness::RunOn { aim: &top, command: code!("pocket"), ends: qymcad_harness::RunEnds::InHand };
    qymcad_harness::run_on(driver, run).expect("the command run on the top of the copy");
}

/// The pockets the section holds.
fn pockets(driver: &Driver) -> Vec<PocketRecord> {
    let section = cam_section(driver);
    let found = section.operations().filter_map(|entry| match &entry.op.kind {
        OperationKind::Pocket(pocket) => Some(pocket.clone()),
        OperationKind::Contour(_) | OperationKind::Drill(_) => None,
    });
    found.collect()
}

#[test]
fn the_top_with_a_hole_selected_before_clear_pocket_is_cleared_round_its_island_as_one_step() {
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
    assert_eq!(made[0].islands.len(), 1, "the hole of the top is not the island of the pocket");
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
    let row = driver.harness().say(&Phrase::new(key!("cam-plan-pocket-row")).with("number", Arg::count(1_u32)));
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
