//! THE RIM OF THE HOUSING CHAMFERED in the chain of real use: a band 2 wide zoomed onto, clicked from above and
//! bevelled by a cone. The one job owned here: those steps.

use qymcad_math::Point3;
use qymcad_tool::{Aim, code};

use super::super::{HOUSING_DEPTH, HOUSING_TALLER, HOUSING_WIDTH};
use crate::driver::Driver;
use crate::error::DriverError;
use crate::fixture::machining::{RunEnds, RunOn, run_on};

/// THE RIM OF THE HOUSING CHAMFERED: its top clicked from above at the back, where it stands 2 wide between the
/// outside and the opening, "Chamfer" run on it and Enter: a cone along its outline outside and round its opening.
pub(super) fn chamfer_the_rim(driver: &mut Driver) -> Result<(), DriverError> {
    driver.looking_from(qymcad_view::StandardView::Top, |driver| {
        let rim = Aim::Face(Point3 { x: HOUSING_WIDTH / 2.0, y: HOUSING_DEPTH - 1.0, z: HOUSING_TALLER });
        zoomed_onto_the_rim(driver)?;
        run_on(driver, RunOn { aim: &rim, command: code!("chamfer"), ends: RunEnds::InHand })?;
        driver.enter()?;
        driver.settle()?;
        driver.clear_selection()?;
        driver.settle()
    })
}

/// How wide the rim of the housing stands on the screen before it is clicked, logical points: wide enough that a click
/// in its middle picks its face, not one of its edges.
const RIM_SEEN: f32 = 16.0;
/// The most turns of the wheel the rim is zoomed onto by.
const RIM_ZOOMS: u32 = 40;

/// THE VIEW ZOOMED ONTO THE RIM by the wheel over it, as a person does to click a band 2 wide on a table seen whole,
/// until the band stands [`RIM_SEEN`] wide on the screen.
fn zoomed_onto_the_rim(driver: &mut Driver) -> Result<(), DriverError> {
    let at = |y: f64| Point3 { x: HOUSING_WIDTH / 2.0, y, z: HOUSING_TALLER };
    for _ in 0..RIM_ZOOMS {
        let unseen = |p: Point3| DriverError::NotInView { aim: Aim::Face(p) };
        let outer = driver.on_screen(at(HOUSING_DEPTH)).ok_or_else(|| unseen(at(HOUSING_DEPTH)))?;
        let inner = driver.on_screen(at(HOUSING_DEPTH - 2.0)).ok_or_else(|| unseen(at(HOUSING_DEPTH - 2.0)))?;
        if outer.distance(inner) >= RIM_SEEN {
            return Ok(());
        }
        driver.wheel(outer.lerp(inner, 0.5), 1.0)?;
    }
    Ok(())
}
