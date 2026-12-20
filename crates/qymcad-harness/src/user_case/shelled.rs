//! THE SHELLS OF THE CHAIN OF REAL USE AND THE INNER EDGES THEY LEAVE: a shell made only where it stands in the
//! history after its step; the housing shelled 2 from its top with the roundings of its rim; then the inner edges of
//! its floor rounded by rule on the faces picked, its inner edges bevelled and rounded by rule over the whole housing.
//! The one job owned here: these steps.

use qymcad_doc::FeatureCode;
use qymcad_math::Point3;
use qymcad_tool::{Aim, code};

use super::{HOUSING_DEPTH, HOUSING_HEIGHT, HOUSING_WIDTH, Switched, mode_of, part_tool_switched, switch};
use crate::check::StepKind;
use crate::driver::Driver;
use crate::error::DriverError;
use crate::person::Typed;

/// THE HOUSING SHELLED 2 FROM ITS TOP WITH THE ROUNDINGS OF ITS RIM: the top clicked, "Tangent chain" ticked, 2
/// typed, Enter; the shell stands in the history after it.
pub(super) fn shelled(driver: &mut Driver) -> Result<StepKind, DriverError> {
    let top = Aim::Face(Point3 { x: HOUSING_WIDTH / 2.0, y: HOUSING_DEPTH / 2.0, z: HOUSING_HEIGHT });
    shell_made(driver, |driver| {
        part_tool_switched(
            driver,
            code!("shell"),
            Switched {
                picks: vec![top],
                values: vec![Typed::number(code!("thickness"), 2.0)],
                switches: vec![switch(code!("tangent-chain"), qymcad_tool::Lit::On)],
                modes: Vec::new(),
            },
        )
    })
}

/// A SHELL ASKED BY `ask` AND MADE: the step is done only where a shell stands last in the history after it that did
/// not stand there before. A refusal of the kernel leaves the history as it was, and the step says so.
pub(super) fn shell_made(
    driver: &mut Driver,
    ask: impl FnOnce(&mut Driver) -> Result<StepKind, DriverError>,
) -> Result<StepKind, DriverError> {
    let before = driver.last_node(Some(FeatureCode::Shell)).ok();
    let done = ask(driver)?;
    let after = driver.last_node(Some(FeatureCode::Shell))?;
    if before == Some(after) {
        return Err(DriverError::NodeNotMade { kind: FeatureCode::Shell });
    }
    Ok(done)
}

/// THE INNER EDGES OF THE FLOOR OF THE SHELLED HOUSING ROUNDED 0.5 BY RULE, ONLY THE FACES PICKED: the rule "the inner
/// edges" chosen, "On the faces picked" ticked, the floor inside the housing clicked - the four edges where the floor
/// meets the walls are rounded, the upright inner edges are not.
pub(super) fn floor_rounded(driver: &mut Driver) -> Result<StepKind, DriverError> {
    // a place of the floor the home view sees through the open top, by the back wall: the front wall hides the rest
    let floor = Aim::Face(Point3 { x: HOUSING_WIDTH / 2.0 - 10.0, y: HOUSING_DEPTH - 5.0, z: 2.0 });
    part_tool_switched(
        driver,
        code!("fillet"),
        Switched {
            picks: vec![floor],
            values: vec![Typed::number(code!("radius"), 0.5)],
            switches: vec![switch(code!("rule-on-faces"), qymcad_tool::Lit::On)],
            modes: vec![
                mode_of(qymcad_tool::ModeKey::of(code!("edges-by")), code!("edges-inner")),
                mode_of(qymcad_tool::ModeKey::of(code!("by")), code!("by-radius")),
                mode_of(qymcad_tool::ModeKey::of(code!("profile")), code!("circular")),
            ],
        },
    )
}

/// THE INNER EDGES OF THE SHELLED HOUSING ROUNDED 0.5 BY RULE: the rule "the inner edges" chosen in the list of the
/// bar, the housing clicked by its front, every concave edge inside it rounded - the set follows the housing when it is
/// made taller later.
pub(super) fn inner_rounded(driver: &mut Driver) -> Result<StepKind, DriverError> {
    let front = Aim::Face(Point3 { x: HOUSING_WIDTH / 2.0, y: 0.0, z: HOUSING_HEIGHT / 2.0 });
    part_tool_switched(
        driver,
        code!("fillet"),
        Switched {
            picks: vec![front],
            values: vec![Typed::number(code!("radius"), 0.5)],
            // the rule over the whole housing, not over the faces picked alone, which the rounding of the floor
            // before it left on: the rounding remembers its switches between takes
            switches: vec![
                switch(code!("rule-on-faces"), qymcad_tool::Lit::Off),
                switch(code!("tangent"), qymcad_tool::Lit::On),
            ],
            modes: vec![
                mode_of(qymcad_tool::ModeKey::of(code!("edges-by")), code!("edges-inner")),
                mode_of(qymcad_tool::ModeKey::of(code!("by")), code!("by-radius")),
                mode_of(qymcad_tool::ModeKey::of(code!("profile")), code!("circular")),
            ],
        },
    )
}

/// THE INNER EDGES OF THE SHELLED HOUSING BEVELLED 0.5 BY RULE: the rule "the inner edges" chosen in the list of the
/// chamfer's bar, the housing clicked by its front; the rounding by rule after it takes the inner edges the bevels
/// leave at their feet.
pub(super) fn inner_bevelled(driver: &mut Driver) -> Result<StepKind, DriverError> {
    let front = Aim::Face(Point3 { x: HOUSING_WIDTH / 2.0, y: 0.0, z: HOUSING_HEIGHT / 2.0 });
    part_tool_switched(
        driver,
        code!("chamfer"),
        Switched {
            picks: vec![front],
            values: vec![Typed::number(code!("leg"), 0.5)],
            switches: vec![switch(code!("tangent"), qymcad_tool::Lit::On)],
            modes: vec![
                mode_of(qymcad_tool::ModeKey::of(code!("edges-by")), code!("edges-inner")),
                mode_of(qymcad_tool::ModeKey::of(code!("size")), code!("symmetric")),
                mode_of(qymcad_tool::ModeKey::of(code!("corner")), code!("flat")),
            ],
        },
    )
}
