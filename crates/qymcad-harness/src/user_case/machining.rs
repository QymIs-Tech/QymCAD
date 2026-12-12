//! THE MACHINING OF THE CHAIN OF REAL USE: the Machining switched on on the page of the add-ons, chosen on the path
//! bar,
//! the side of the housing clicked and brought in, its copy found in the Machining's section of the document, a setup
//! made of the copy, and the window given back to the CAD. The one job owned here: the steps of the Machining.

use qymcad_math::Point3;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{Aim, FieldKey, code};

use super::{HOUSING_DEPTH, HOUSING_TALLER, HOUSING_WIDTH};
use crate::check::{StepKind, Watch};
use crate::driver::Driver;
use crate::error::DriverError;
use crate::fixture::machining::{bring_in_at, machining_on, press_machining};

/// THE HOUSING BROUGHT INTO THE MACHINING AND SET UP: switched on, chosen, the side of the housing selected and brought
/// in as one step, the copy measured as the housing, its copy in the section; its copy clicked and a setup made of it,
/// one record more; the CAD worked in
/// again after.
pub(super) fn bring_the_housing_in(driver: &mut Driver, watch: &mut Watch) {
    let on = machining_on(driver).map(|()| StepKind::Look);
    watch.step(driver, "the Machining switched on", on);
    // the right side of the housing, which the view stands facing: its front has holes the lid behind them shows
    // through, and a click there picks the lid
    let side = Aim::Face(Point3 { x: HOUSING_WIDTH, y: HOUSING_DEPTH / 2.0, z: HOUSING_TALLER / 2.0 });
    let brought = bring_in_at(driver, &side).and_then(|()| the_housing_brought(driver));
    watch.step(driver, "the housing brought into the Machining", brought);
    let set_up = set_up(driver, &side).and_then(|()| holds(driver, 2));
    watch.step(driver, "a setup made of the copy of the housing", set_up);
    let changed = change_the_setup(driver);
    watch.step(driver, "the setup reopened from its row of the plan and its side margin made 5", changed);
    let back_to_cad = press_machining(driver).map(|()| StepKind::Look);
    watch.step(driver, "the CAD worked in again", back_to_cad);
}

/// The copy at `aim` clicked, "Set up" run on it, Enter: a setup of the copy with the margins and the zero it offers.
fn set_up(driver: &mut Driver, aim: &Aim) -> Result<(), DriverError> {
    driver.clear_selection()?;
    driver.click_aim(aim)?;
    driver.settle()?;
    driver.run_named(qymcad::harness::MACHINING, code!("setup"))?;
    driver.settle()?;
    driver.enter()?;
    driver.settle()?;
    driver.clear_selection()?;
    driver.settle()
}

/// THE SETUP REOPENED FROM ITS ROW OF THE PLAN AND CHANGED: its row double-clicked, its side margin typed 5, Enter -
/// the one setup has the side margin 5.
fn change_the_setup(driver: &mut Driver) -> Result<StepKind, DriverError> {
    let row = Phrase::new(key!("cam-plan-setup-row")).with("number", Arg::count(1));
    let words = driver.harness().say(&row);
    driver.double_click_words(&words)?;
    driver.settle()?;
    driver.type_field(&FieldKey::of(code!("side")), "5")?;
    driver.enter()?;
    driver.settle()?;
    let code = qymcad_value::Code::new(qymcad::harness::MACHINING)
        .map_err(|_| DriverError::NotACode { code: qymcad::harness::MACHINING })?;
    let side = driver
        .harness()
        .read(|read| {
            let section = qymcad_cam::read_section(read.doc().section(&code)?.main()).ok()?;
            let entry = section.setups().next()?;
            let qymcad_cam::Stock::AroundParts(margins) = entry.setup.stock;
            Some(margins.side().mm)
        })
        .flatten();
    let five = side.is_some_and(|side| (side - 5.0).abs() <= qymcad_math::tol::SAME_POINT.mm);
    if five { holds(driver, 2) } else { Err(DriverError::SetupNotChanged { side }) }
}

/// Whether the one part brought in is the housing - its copy as wide, deep and tall as the housing - and the section
/// holds it alone.
fn the_housing_brought(driver: &mut Driver) -> Result<StepKind, DriverError> {
    let kind = holds(driver, 1)?;
    let code = qymcad_value::Code::new(qymcad::harness::MACHINING)
        .map_err(|_| DriverError::NotACode { code: qymcad::harness::MACHINING })?;
    let extent = driver
        .harness()
        .read(|read| {
            let section = qymcad_cam::read_section(read.doc().section(&code)?.main()).ok()?;
            let part = section.parts().next()?;
            match part.part.extent {
                qymcad_cam::PartExtent::Measured(span) => Some(span),
                qymcad_cam::PartExtent::Unmeasured => None,
            }
        })
        .flatten();
    let wanted = Point3 { x: HOUSING_WIDTH, y: HOUSING_DEPTH, z: HOUSING_TALLER };
    let size = extent.map(|span| span.max - span.min);
    let fits = size.is_some_and(|size| {
        Point3 { x: size.x, y: size.y, z: size.z }.distance(wanted) <= qymcad_math::tol::SAME_POINT.mm
    });
    if fits { Ok(kind) } else { Err(DriverError::CopyOfAnother { size }) }
}

/// Whether the Machining's section holds the one copy and `records` records (the part, then its setup).
fn holds(driver: &mut Driver, records: u32) -> Result<StepKind, DriverError> {
    let want = qymcad_tool::Outcome::Section(qymcad_tool::SectionOutcome {
        code: qymcad::harness::MACHINING.to_owned(),
        sides: 1,
        records,
    });
    match crate::measure::measure_like(driver, &want) {
        Some(found) if found == want => Ok(StepKind::Edit),
        Some(qymcad_tool::Outcome::Section(found)) => {
            Err(DriverError::SectionHolds { code: found.code, sides: found.sides, records: found.records })
        }
        Some(_) | None => {
            Err(DriverError::SectionHolds { code: qymcad::harness::MACHINING.to_owned(), sides: 0, records: 0 })
        }
    }
}
