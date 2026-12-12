//! The pictures of the help of the Machining: its tools at work, reached through the window as a person reaches them.

use qymcad_harness::{Driver, Fixture, RunEnds, RunOn};
use qymcad_tool::{FieldKey, code};

use super::said;

/// THE MACHINING WITH NOTHING BROUGHT IN YET, over an assembly of two blocks: "Bring part in" in hand, the blocks of the
/// CAD shown to be picked, and the end of the second block's name typed in the field of the name - the list under the
/// field holds that part alone. The pointer is left over the empty plan, where no hint stands by it.
pub(super) fn part_searched_to_bring_in(driver: &mut Driver) -> Result<(), String> {
    Fixture::TwoBlocksInAssembly.build(driver).map_err(said)?;
    qymcad_harness::machining_on(driver).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    qymcad_harness::press_machining(driver).map_err(said)?;
    driver.run_named(qymcad::harness::MACHINING, code!("bring-in")).map_err(said)?;
    driver.settle().map_err(said)?;
    let name = FieldKey::new("part-name").map_err(said)?;
    driver.type_field(&name, "2").map_err(said)?;
    let clear = driver.view().map_err(said)?.clear;
    let over_the_plan = egui::pos2(qymcad_math::single(clear.min.x / 2.0), qymcad_math::single(clear.max.y - 40.0));
    driver.rest_over(over_the_plan);
    driver.settle().map_err(said)
}

/// THE SETUP IN HAND ON THE BLOCK BROUGHT IN: the copy of the block on its table clicked, "Set up" taken - the stock
/// stands around the copy as a veil, the arrows of its two margins with their fields, the axes of the zero on the front
/// left corner of its top.
pub(super) fn setup_in_hand(driver: &mut Driver) -> Result<(), String> {
    Fixture::BlockInMachining.build(driver).map_err(said)?;
    let top = qymcad_tool::Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::run_on(driver, RunOn { aim: &top, command: code!("setup"), ends: RunEnds::InHand }).map_err(said)
}

/// The block on its setup, the top of its copy selected and "Cut contour" taken: the path drawn round the block, the
/// arrow of the depth down at it with its field.
pub(super) fn contour_in_hand(driver: &mut Driver) -> Result<(), String> {
    contour_on_setup(driver, RunEnds::InHand)
}

/// The block on its setup with the contour of its top made: its row "Contour 1" in the plan with the button that writes
/// its program, its path standing in the view.
pub(super) fn contour_made(driver: &mut Driver) -> Result<(), String> {
    contour_on_setup(driver, RunEnds::Applied)
}

/// "Cut contour" run on the top of the copy of the block on its setup, ending as `ends` says.
fn contour_on_setup(driver: &mut Driver, ends: RunEnds) -> Result<(), String> {
    Fixture::BlockOnSetup.build(driver).map_err(said)?;
    let top = qymcad_tool::Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::run_on(driver, RunOn { aim: &top, command: code!("contour"), ends }).map_err(said)
}
