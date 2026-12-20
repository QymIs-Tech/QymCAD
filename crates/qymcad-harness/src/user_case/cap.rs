//! THE CAP OF THE CHAIN OF REAL USE: a part of its own beside the housing, a block whose top front edge is rounded,
//! shelled from its top with "Tangent chain" ticked, so the rounding of its rim opens with the top;
//! then its back bottom edge projected, picked in 3D, into a sketch on XY. The one job owned here: the steps of the
//! cap.

use qymcad_doc::AnyId;
use qymcad_math::{Point2, Point3};
use qymcad_tool::{Aim, code};

use super::shelled::shell_made;
use super::{RectangleSketch, Switched, part_tool_switched, rectangle_sketch, switch};
use crate::check::{StepKind, Watch};
use crate::driver::Driver;
use crate::error::DriverError;
use crate::fixture::steps::{ASSEMBLY, Corners, SKETCH, extrude, plane_xy, sketch_on};
use crate::person::Typed;

/// Where the cap starts along X: 20 past the housing's 60, so nothing of the two parts touches.
const CAP_FROM: f64 = 80.0;
/// The cap: 30 x 20 on XY, 10 tall.
const CAP_WIDTH: f64 = 30.0;
/// See [`CAP_WIDTH`].
const CAP_DEPTH: f64 = 20.0;
/// See [`CAP_WIDTH`].
const CAP_HEIGHT: f64 = 10.0;
/// The radius of its top front edge.
const RIM_RADIUS: f64 = 2.0;
/// Its wall: thinner than the rounding's radius.
const WALL: f64 = 1.0;

/// THE CAP: a new part, its sketch on XY beside the housing, extruded 10; its top front edge rounded 2, the rounding
/// tangent to the top and to the front; shelled 1 from its top with "Tangent chain" ticked - the top and the rounding
/// of its rim open, the front beyond the rounding walled: a box walled at its front, back, sides and bottom, open
/// over its top and its rounded rim. Its component is answered.
pub(super) fn cap(driver: &mut Driver, watch: &mut Watch) -> Result<AnyId, DriverError> {
    let made = driver.run_named(ASSEMBLY, code!("new-part")).map(|()| StepKind::Edit);
    watch.step(driver, "a new part: the cap", made);
    let part = driver.last_component()?;
    let corners =
        Corners { from: Point2 { x: CAP_FROM, y: 0.0 }, to: Point2 { x: CAP_FROM + CAP_WIDTH, y: CAP_DEPTH } };
    rectangle_sketch(driver, watch, &RectangleSketch { name: "the cap's sketch on XY", place: plane_xy(), corners });
    let extruded = extrude(driver, CAP_HEIGHT).map(|()| StepKind::Edit);
    watch.step(driver, "the cap extruded 10", extruded);
    let top_front = Aim::Edge(Point3 { x: CAP_FROM + CAP_WIDTH / 2.0, y: 0.0, z: CAP_HEIGHT });
    let rim = part_tool_switched(
        driver,
        code!("fillet"),
        Switched {
            picks: vec![top_front],
            values: vec![Typed::number(code!("radius"), RIM_RADIUS)],
            switches: vec![switch(code!("tangent"), qymcad_tool::Lit::Off)],
            modes: Vec::new(),
        },
    );
    watch.step(driver, "the top front edge of the cap rounded 2", rim);
    let top = Aim::Face(Point3 { x: CAP_FROM + CAP_WIDTH / 2.0, y: CAP_DEPTH / 2.0, z: CAP_HEIGHT });
    let shelled = shell_made(driver, |driver| {
        part_tool_switched(
            driver,
            code!("shell"),
            Switched {
                picks: vec![top],
                values: vec![Typed::number(code!("thickness"), WALL)],
                switches: vec![switch(code!("tangent-chain"), qymcad_tool::Lit::On)],
                modes: Vec::new(),
            },
        )
    });
    watch.step(driver, "the cap shelled 1 from its top, the rounding of its rim opened with it", shelled);
    let opened = sketch_on(driver, plane_xy()).map(|()| StepKind::Edit);
    watch.step(driver, "a sketch on XY in the cap", opened);
    let projected = back_edge_projected(driver);
    watch.step(
        driver,
        "the back bottom edge of the cap projected into it, picked in 3D, as linked construction",
        projected,
    );
    let finished = driver.finish_open().map(|()| StepKind::Edit);
    watch.step(driver, "the sketch of the projected edge finished", finished);
    let left = driver.finish_open().map(|()| StepKind::Look);
    watch.step(driver, "the cap left", left);
    Ok(part)
}

/// The projection taken with "Pick in 3D" ticked, the back bottom edge of the cap clicked in the space shown, Enter.
fn back_edge_projected(driver: &mut Driver) -> Result<StepKind, DriverError> {
    let tool = driver.tool(SKETCH, code!("project"))?;
    driver.take(&tool)?;
    driver.set_switch(&switch(code!("pick-in-space"), qymcad_tool::Lit::On))?;
    // the space shown once "Pick in 3D" is ticked turned to look from behind, where the back bottom edge is seen
    let edge = Aim::Edge(Point3 { x: CAP_FROM + CAP_WIDTH / 2.0, y: CAP_DEPTH, z: 0.0 });
    driver.looking_from(qymcad_view::StandardView::Back, |driver| driver.click_aim(&edge))?;
    driver.enter()?;
    driver.settle()?;
    Ok(StepKind::Edit)
}
