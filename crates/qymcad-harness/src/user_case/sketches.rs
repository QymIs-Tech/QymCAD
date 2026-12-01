//! THE SKETCHES OF THE CHAIN OF REAL USE: a sized rectangle as a person makes it; a row of circles laid along a line
//! of the sketch by the linear pattern measured from that line, and a rectangle whose every corner the fillet rounds
//! at once with "All corners" ticked. The one job owned here: the steps of sketches the chain makes.

use qymcad_math::Point2;
use qymcad_tool::{Aim, ChoiceKey, FieldKey, Lit, ModeIs, ModeKey, SwitchIs, SwitchKey, code};

use crate::check::{StepKind, Watch};
use crate::driver::Driver;
use crate::error::DriverError;
use crate::fixture::steps::{
    Corners, SKETCH, circle, height_dimension, lines, plane_xy, rectangle, sketch_on, width_dimension,
};
use crate::person::{ToolUse, Typed};

/// A sketch of a sized rectangle as a person makes it, each move a step of its own.
pub(super) struct RectangleSketch<'a> {
    /// The name of the sketch in the steps.
    pub(super) name: &'a str,
    /// Where the sketch stands: a plane's row, a face.
    pub(super) place: Aim,
    /// The corners of the rectangle on the sheet.
    pub(super) corners: Corners,
}

/// A SKETCH OF A SIZED RECTANGLE, each move checked as a step: the sketch opened, the rectangle drawn, its width and
/// its height dimensioned, the sketch finished.
pub(super) fn rectangle_sketch(driver: &mut Driver, watch: &mut Watch, sketch: &RectangleSketch<'_>) {
    let RectangleSketch { name, place, corners } = sketch;
    let Corners { from, to } = *corners;
    let opened = sketch_on(driver, place.clone()).map(|()| StepKind::Edit);
    watch.step(driver, &format!("{name}: opened"), opened);
    let drawn = rectangle(driver, *corners).map(|()| StepKind::Edit);
    watch.step(driver, &format!("{name}: a rectangle drawn"), drawn);
    let width = width_dimension(driver, *corners, (to.x - from.x).abs()).map(|()| StepKind::Edit);
    watch.step(driver, &format!("{name}: its width dimensioned"), width);
    let height = height_dimension(driver, *corners, (to.y - from.y).abs()).map(|()| StepKind::Edit);
    watch.step(driver, &format!("{name}: its height dimensioned"), height);
    let finished = driver.finish_open().map(|()| StepKind::Edit);
    watch.step(driver, &format!("{name}: finished"), finished);
}

/// Where the line the row runs along starts: off to the side of every body of the chain.
const LINE_FROM: Point2 = Point2 { x: 100.0, y: 0.0 };

/// Where it ends: 45 deg up from its start.
const LINE_TO: Point2 = Point2 { x: 130.0, y: 30.0 };

/// The circle repeated: R2 below the line.
const HOLE_AT: Point2 = Point2 { x: 100.0, y: -20.0 };

/// Its radius.
const HOLE_RADIUS: f64 = 2.0;

/// A rectangle beside the row, every corner of it rounded at once.
const PLATE: Corners = Corners { from: Point2 { x: 140.0, y: 0.0 }, to: Point2 { x: 170.0, y: 20.0 } };

/// A ROW OF CIRCLES ALONG A LINE: a sketch on XY, a line at 45 deg and a circle drawn in it, the circle selected, the
/// linear pattern taken, measured from the line picked in the sketch, three copies 10 apart typed and Enter; a
/// rectangle drawn beside and its four corners rounded 1 by the fillet with "All corners" ticked; the sketch finished. Each move a step of its own.
pub(super) fn row_along_a_line(driver: &mut Driver, watch: &mut Watch) {
    let name = "the lid's sketch of a row along a line";
    let opened = sketch_on(driver, plane_xy()).map(|()| StepKind::Edit);
    watch.step(driver, &format!("{name}: opened"), opened);
    let line = lines(driver, &[LINE_FROM, LINE_TO]).map(|()| StepKind::Edit);
    watch.step(driver, &format!("{name}: a line drawn"), line);
    let round = circle(driver, HOLE_AT, HOLE_RADIUS).map(|()| StepKind::Edit);
    watch.step(driver, &format!("{name}: a circle drawn"), round);
    let laid = row_laid(driver);
    watch.step(driver, &format!("{name}: the circle laid three times along the line"), laid);
    let frame = rectangle(driver, PLATE).map(|()| StepKind::Edit);
    watch.step(driver, &format!("{name}: a rectangle drawn"), frame);
    let rounded = plate_rounded(driver);
    watch.step(driver, &format!("{name}: every corner of the rectangle rounded 1 by All corners"), rounded);
    let finished = driver.finish_open().map(|()| StepKind::Edit);
    watch.step(driver, &format!("{name}: finished"), finished);
}

/// The fillet taken, "All corners" ticked, a side of the rectangle clicked, 1 typed and Enter.
fn plate_rounded(driver: &mut Driver) -> Result<StepKind, DriverError> {
    driver.clear_selection()?;
    let fillet = driver.tool(SKETCH, code!("corner"))?;
    let switches = vec![SwitchIs { key: SwitchKey::of(code!("all-corners")), is: Lit::On }];
    let side = Aim::Sheet(Point2 { x: f64::midpoint(PLATE.from.x, PLATE.to.x), y: PLATE.from.y });
    let values = vec![Typed::number(code!("radius"), 1.0)];
    driver.use_tool(&ToolUse { switches, ..ToolUse::of(fillet, vec![side], values) })?;
    Ok(StepKind::Edit)
}

/// The circle selected, the pattern measured from the line, three copies 10 apart, Enter.
fn row_laid(driver: &mut Driver) -> Result<StepKind, DriverError> {
    driver.clear_selection()?;
    driver.click_aim(&Aim::Sheet(Point2 { x: HOLE_AT.x + HOLE_RADIUS, y: HOLE_AT.y }))?;
    let pattern = driver.tool(SKETCH, code!("pattern-linear"))?;
    driver.take(&pattern)?;
    driver.set_mode(&ModeIs { group: ModeKey::of(code!("from")), choice: ChoiceKey::of(code!("line")) })?;
    driver.click_aim(&Aim::Sheet(LINE_FROM.lerp(LINE_TO, 0.5)))?;
    driver.type_field(&FieldKey::of(code!("count")), "3")?;
    driver.type_field(&FieldKey::of(code!("spacing")), "10")?;
    driver.type_field(&FieldKey::of(code!("angle")), "0")?;
    driver.enter()?;
    driver.settle()?;
    Ok(StepKind::Edit)
}
