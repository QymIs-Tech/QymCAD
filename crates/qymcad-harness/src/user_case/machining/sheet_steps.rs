//! A SHEET OF A SKETCH CUT IN THE CHAIN OF REAL USE: a sketch with no body selected in the CAD, brought in as a sheet
//! of the thickness typed, set up and cut through by a contour, and that undone. The one job owned here: the steps of a
//! sheet.

use qymcad_cam::OperationKind;
use qymcad_math::Point3;
use qymcad_phrase::key;
use qymcad_tool::{Aim, code};

use super::{SectionHeld, holds_files};
use crate::check::{StepKind, Watch};
use crate::driver::Driver;
use crate::error::DriverError;
use crate::fixture::Fixture;
use crate::fixture::machining::{RunEnds, RunOn, machining_section, press_machining, run_on};

/// The thickness typed, mm; the first one offered is 3.
const THICKNESS: f64 = 5.0;
/// The same as typed.
const THICKNESS_TYPED: &str = "5";

/// The section of the one sheet with `records` records.
fn sheet_with(driver: &mut Driver, records: u32) -> Result<StepKind, DriverError> {
    holds_files(driver, SectionHeld { sides: 1, records })
}

/// THE SKETCH SELECTED BROUGHT IN AS A SHEET: "Bring part in" opens the window with it ticked, the thickness is typed
/// and the button pressed.
fn bring_the_sheet_in(driver: &mut Driver) -> Result<StepKind, DriverError> {
    press_machining(driver)?;
    driver.run_named(qymcad::harness::MACHINING, code!("bring-in"))?;
    driver.settle()?;
    let caption = driver.say(key!("cam-sheet-thickness"));
    let field = driver.field_at_geometry(&caption).and_then(|node| node.bounds);
    driver.click(field.ok_or(DriverError::NoSuchWords { words: caption })?.center())?;
    driver.replace_text(THICKNESS_TYPED)?;
    driver.enter()?;
    driver.settle()?;
    driver.press(key!("cam-import-take"))?;
    driver.settle()?;
    let held = sheet_with(driver, 1)?;
    driver.escape()?;
    driver.settle()?;
    driver.clear_selection()?;
    Ok(held)
}

/// THE SHEET CUT ROUND by a contour offered down to its far side: the thickness typed under its top.
fn cut_through(driver: &mut Driver, top: &Aim) -> Result<StepKind, DriverError> {
    run_on(driver, RunOn { aim: top, command: code!("contour"), ends: RunEnds::Applied })?;
    let held = sheet_with(driver, 3)?;
    let section = machining_section(driver).unwrap_or_default();
    let bottom_of = |kind: &OperationKind| match kind {
        OperationKind::Contour(made) => Some(made.heights.bottom.offset.mm),
        OperationKind::Pocket(_)
        | OperationKind::Slot(_)
        | OperationKind::Flats(_)
        | OperationKind::Face(_)
        | OperationKind::Drill(_)
        | OperationKind::Bore(_)
        | OperationKind::Thread(_)
        | OperationKind::Engrave(_)
        | OperationKind::VCarve(_)
        | OperationKind::Surface(_)
        | OperationKind::Chamfer(_) => None,
    };
    let bottoms: Vec<f64> = section.operations().filter_map(|entry| bottom_of(&entry.op.kind)).collect();
    match bottoms.as_slice() {
        [bottom] if (bottom + THICKNESS).abs() < qymcad_math::tol::WELD.mm => Ok(held),
        found => Err(DriverError::CutDownTo { bottoms: found.to_vec(), asked: -THICKNESS }),
    }
}

/// A SHEET BROUGHT IN, SET UP, CUT THROUGH AND THAT UNDONE, on a project of its own.
pub(crate) fn sheet_cut_through(driver: &mut Driver, watch: &mut Watch) {
    let built = driver.put_down().and_then(|()| Fixture::RectangleSketch.build(driver));
    watch.step(driver, "a part of a sketch alone, the sketch selected", built.map(|()| StepKind::File));
    let brought = bring_the_sheet_in(driver);
    watch.step(driver, "the sketch brought in as a sheet of the thickness typed", brought);
    let top = Aim::Face(Point3 { x: 20.0, y: 15.0, z: 0.0 });
    let set_up = run_on(driver, RunOn { aim: &top, command: code!("setup"), ends: RunEnds::Applied });
    let set_up = set_up.and_then(|()| sheet_with(driver, 2));
    watch.step(driver, "the sheet set up", set_up);
    let cut = cut_through(driver, &top);
    watch.step(driver, "the sheet cut round by a contour down to its far side", cut);
    let undone = driver.undo().and_then(|()| driver.settle()).and_then(|()| sheet_with(driver, 2));
    watch.step(driver, "the contour of the sheet undone", undone.map(|_| StepKind::Undo));
}
