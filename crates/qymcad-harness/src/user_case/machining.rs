//! THE MACHINING OF THE CHAIN OF REAL USE: the Machining switched on on the page of the add-ons, chosen on the path bar,
//! the front of the housing clicked and brought in, its copy found in the Machining's section of the document, and the
//! window given back to the CAD. The one job owned here: the steps of the Machining.

use qymcad_math::Point3;
use qymcad_phrase::key;
use qymcad_tool::{Aim, code};

use super::{HOUSING_TALLER, HOUSING_WIDTH};
use crate::check::{StepKind, Watch};
use crate::driver::Driver;
use crate::error::DriverError;

/// THE HOUSING BROUGHT INTO THE MACHINING: switched on, chosen, the front of the housing selected and brought in as one
/// step, its copy in the section; the CAD worked in again after.
pub(super) fn bring_the_housing_in(driver: &mut Driver, watch: &mut Watch) {
    let on = machining_on(driver).map(|()| StepKind::Look);
    watch.step(driver, "the Machining switched on", on);
    // the front of the housing beside its hole, which the view stands facing
    let front = Aim::Face(Point3 { x: HOUSING_WIDTH / 8.0, y: 0.0, z: HOUSING_TALLER / 2.0 });
    let brought = bring_in(driver, &front);
    watch.step(driver, "the housing brought into the Machining", brought);
    let back_to_cad = choose(driver).map(|()| StepKind::Look);
    watch.step(driver, "the CAD worked in again", back_to_cad);
}

/// The Machining ticked on the page of the add-ons, the settings closed again.
fn machining_on(driver: &mut Driver) -> Result<(), DriverError> {
    driver.settings_page(key!("settings-sec-addons"))?;
    driver.press_words(&driver.say(key!("wb-machining")))?;
    driver.settle()?;
    driver.close_settings_if_open()?;
    driver.settle()
}

/// The button of the Machining on the path bar pressed.
fn choose(driver: &mut Driver) -> Result<(), DriverError> {
    driver.press_words(&driver.say(key!("wb-machining")))?;
    driver.settle()
}

/// The body at `aim` selected, the Machining chosen, "Bring part in" run; the section then holds one copy.
fn bring_in(driver: &mut Driver, aim: &Aim) -> Result<StepKind, DriverError> {
    driver.clear_selection()?;
    driver.click_aim(aim)?;
    driver.settle()?;
    choose(driver)?;
    driver.run_named(qymcad::harness::MACHINING, code!("bring-in"))?;
    driver.settle()?;
    driver.escape()?;
    let one = qymcad_tool::Outcome::Section(qymcad_tool::SectionOutcome {
        code: qymcad::harness::MACHINING.to_owned(),
        sides: 1,
    });
    match crate::measure::measure_like(driver, &one) {
        Some(found) if found == one => Ok(StepKind::Edit),
        Some(qymcad_tool::Outcome::Section(found)) => Err(DriverError::SectionHolds {
            code: found.code,
            sides: usize::try_from(found.sides).unwrap_or(usize::MAX),
        }),
        Some(_) | None => Err(DriverError::SectionHolds { code: qymcad::harness::MACHINING.to_owned(), sides: 0 }),
    }
}
