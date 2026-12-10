//! THE PATTERN OF THE CHAIN OF REAL USE: the cap copied by a linear pattern of components whose row runs along the top
//! front edge of the housing ("Edge" on the bar, the edge clicked), so the copy follows the edge. The one job owned
//! here: the step of the pattern along an edge.

use qymcad_doc::AnyId;
use qymcad_math::Point3;
use qymcad_tool::{Aim, ModeIs, ModeKey, code};

use super::body_box;
use crate::check::StepKind;
use crate::driver::Driver;
use crate::error::DriverError;
use crate::fixture::steps::ASSEMBLY;

/// The step between the cap and its copy along the edge, mm: past the cap's 30, so the two stand apart.
const PITCH: f64 = 40.0;

/// The two parts the pattern reads: the part copied and the part whose edge the row runs along.
#[derive(Clone, Copy)]
pub(super) struct AlongEdge {
    pub(super) copied: AnyId,
    pub(super) edge_of: AnyId,
}

/// THE CAP COPIED ALONG AN EDGE OF THE HOUSING: the linear pattern of components by its command, "Edge" chosen for
/// the first direction, the cap selected before it as the part to copy, the top front edge of the housing clicked as
/// the line the row runs along, two copies 40 apart typed, Enter.
pub(super) fn cap_along_the_housing(driver: &mut Driver, parts: AlongEdge) -> Result<StepKind, DriverError> {
    let edge_of = body_box(driver, parts.edge_of).ok_or(DriverError::NotRunning)?;
    let rim = Point3 { x: f64::midpoint(edge_of.min.x, edge_of.max.x), y: edge_of.min.y, z: edge_of.max.z };
    // the cap selected by its row before the command: its top is opened by its shell, and the tool takes what was
    // selected before it at once
    driver.select_row(parts.copied)?;
    driver.run_named(ASSEMBLY, code!("pattern-linear"))?;
    driver.settle()?;
    driver.set_mode(&ModeIs {
        group: ModeKey::of(code!("first-axis")),
        choice: qymcad_tool::ChoiceKey::of(qymcad_tool::kit::AXIS_ALONG_EDGE),
    })?;
    driver.click_aim(&Aim::Edge(rim))?;
    driver.settle()?;
    driver.type_field(&qymcad_tool::FieldKey::of(code!("count")), "2")?;
    driver.type_field(&qymcad_tool::FieldKey::of(code!("pitch")), &format!("{PITCH}"))?;
    driver.enter()?;
    driver.put_down()?;
    Ok(StepKind::Edit)
}
