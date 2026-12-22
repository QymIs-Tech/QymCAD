//! THE HOLES OF TWO PARTS DRILLED BY ONE COMMAND IN THE CHAIN OF REAL USE: two drilled blocks on one setup, the rims of
//! both holes selected, "Drill holes" and Enter - an operation of each part, one step - and that undone. The one job
//! owned here: the steps that drill several parts at once.

use qymcad_cam::PartCopyId;
use qymcad_math::Point3;
use qymcad_tool::{Aim, code};

use super::{SectionHeld, holds_files};
use crate::check::{StepKind, Watch};
use crate::driver::Driver;
use crate::error::DriverError;
use crate::fixture::Fixture;
use crate::fixture::machining::machining_section;

/// The two parts and their setup: what the section holds before a hole is drilled.
const SET_UP: SectionHeld = SectionHeld { sides: 2, records: 3 };
/// The same with an operation of each part.
const DRILLED: SectionHeld = SectionHeld { sides: 2, records: 5 };

/// THE HOLES OF BOTH BLOCKS SELECTED AND DRILLED by one command: two operations more, each of its own part.
fn drill_both(driver: &mut Driver) -> Result<StepKind, DriverError> {
    let z = qymcad_tool::kit::BLOCK.height;
    // a point of the rim of each hole 20 across at (20, 15) of its block, the second block 60 along X
    let rims = [Aim::Edge(Point3 { x: 20.0, y: 5.0, z }), Aim::Edge(Point3 { x: 80.0, y: 5.0, z })];
    driver.select(&rims)?;
    driver.settle()?;
    driver.run_named(qymcad::harness::MACHINING, code!("drill"))?;
    driver.settle()?;
    driver.enter()?;
    driver.settle()?;
    let section = machining_section(driver).unwrap_or_default();
    let parts: Vec<PartCopyId> = section.operations().flat_map(|entry| entry.op.parts()).collect();
    match parts.as_slice() {
        [first, second] if first != second => holds_files(driver, DRILLED),
        found => Err(DriverError::HolesOfParts { parts: found.iter().map(|part| part.raw()).collect() }),
    }
}

/// THE HOLES OF TWO PARTS DRILLED BY ONE COMMAND AND THAT UNDONE, on a project of their own: the last steps of the
/// chain, as the project of the chain is let go.
pub(crate) fn holes_of_two_parts(driver: &mut Driver, watch: &mut Watch) {
    let built = driver.put_down().and_then(|()| Fixture::TwoHoledBlocksOnSetup.build(driver));
    let built = built.and_then(|()| holds_files(driver, SET_UP)).map(|_| StepKind::File);
    watch.step(driver, "two drilled blocks brought into the Machining and set up together", built);
    let drilled = drill_both(driver);
    watch.step(driver, "the holes of both blocks drilled by one command, an operation of each, one step", drilled);
    let undone = driver.undo().and_then(|()| driver.settle()).and_then(|()| holds_files(driver, SET_UP));
    watch.step(driver, "the holes of both blocks undone", undone.map(|_| StepKind::Undo));
}
