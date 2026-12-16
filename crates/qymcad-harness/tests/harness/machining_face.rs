//! THE TOOL "FACE" BY ITS RULES, from the click: the top of the copy of the block clicked before the command is taken
//! at once, the rows drawn over the whole stock before Enter; Enter adds the facing as one step, undo takes it back.
//! Cut in the simulation it leaves the whole top of the stock at the top of the part and goes into nothing. Its row
//! reopened runs the rows one way, as one step.

use qymcad_cam::{FaceRecord, OperationKind};
use qymcad_harness::{Driver, Fixture, RunEnds, RunOn};
use qymcad_math::Point3;
use qymcad_phrase::key;
use qymcad_tool::{Aim, FieldKey, code};
use qymcad_toolpath::{Direction, FaceRows};

use crate::machining::{cam_operations, cut_pixels};

/// The top of the copy of the block clicked clear of its hole and "Face" run, ending as `ends` says.
fn face_the_top(driver: &mut Driver, ends: RunEnds) {
    let top = Aim::Face(Point3 { x: 5.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height });
    qymcad_harness::run_on(driver, RunOn { aim: &top, command: code!("face"), ends }).expect("Face run on the top");
}

/// The facings the section holds.
fn facings(driver: &Driver) -> Vec<FaceRecord> {
    cam_operations(driver, |kind| match kind {
        OperationKind::Face(face) => Some(face.clone()),
        OperationKind::Contour(_) | OperationKind::Pocket(_) | OperationKind::Drill(_) | OperationKind::Engrave(_) => {
            None
        }
    })
}

#[test]
fn the_top_selected_before_face_is_taken_off_over_the_whole_stock_as_one_step() {
    let mut driver = crate::start("machining-face-enter");
    Fixture::HoleBlockOnSetup.build(&mut driver).expect("the block with a hole on its setup");
    let steps = driver.undo_steps().expect("the steps");
    let before = cut_pixels(&mut driver);
    face_the_top(&mut driver, RunEnds::InHand);
    let drawn = cut_pixels(&mut driver);
    assert!(drawn > before + 50, "the rows are not drawn before Enter: {drawn} pixels, {before} before");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let made = facings(&driver);
    assert_eq!(made.len(), 1, "one facing is made");
    assert_eq!(made[0].rows, FaceRows::BothWays, "a fresh facing runs there and back");
    assert_eq!(driver.undo_steps().expect("the steps"), steps + 1, "the facing is not one step");
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert!(facings(&driver).is_empty(), "undo left the facing");
    driver.quit();
}

#[test]
fn a_facing_is_reopened_from_its_row_and_run_one_way_in_one_step() {
    let mut driver = crate::start("machining-face-reopened");
    Fixture::HoleBlockOnSetup.build(&mut driver).expect("the block with a hole on its setup");
    face_the_top(&mut driver, RunEnds::Applied);
    let row = qymcad_harness::plan_row_words(&driver, key!("cam-plan-face-row"), 1);
    driver.double_click_words(&row).expect("the row of the facing double-clicked");
    driver.settle().expect("the program comes to rest");
    let steps = driver.undo_steps().expect("the steps");
    driver.press(key!("cam-face-one-way")).expect("One way pressed");
    driver.settle().expect("the program comes to rest");
    // the diameter of the cutter itself: a pocket takes half of it at most
    driver.type_field(&FieldKey::of(code!("stepover")), "5.5").expect("the stepover typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let made = facings(&driver);
    assert_eq!(made.len(), 1, "the facing reopened was made again or lost, not changed");
    assert_eq!(made[0].rows, FaceRows::OneWay(Direction::Climb), "the rows are not run one way");
    assert!((made[0].stepover.mm - 5.5).abs() <= qymcad_math::tol::SAME_POINT.mm, "the stepover typed is not kept");
    assert_eq!(driver.undo_steps().expect("the steps"), steps + 1, "the change is not one step");
    driver.quit();
}
