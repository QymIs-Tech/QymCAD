//! THE BALL OF THE CHAIN OF REAL USE: a pocket cut along a round, its walls normal to it. The one job owned here: the
//! steps of the ball.

use qymcad_doc::FeatureCode;
use qymcad_math::{Point2, Point3};
use qymcad_tool::{Aim, ModeKey, code};

use super::{RectangleSketch, mode_of, part_tool, rectangle_sketch};
use crate::check::{StepKind, Watch};
use crate::driver::Driver;
use crate::error::DriverError;
use crate::fixture::steps::{Corners, PART, plane_xy};
use crate::person::{NewDoc, ToolUse, Typed};

/// The radius of the ball about the origin.
const RADIUS: f64 = 40.0;
/// Half the side of the pocket.
const HALF: f64 = 10.0;

/// A POCKET TO THE CENTRE OF A BALL, each move checked as a step: a square on XY in a new part, a ball about it, the
/// square cut 1 deep along the round of the ball with its walls normal to it. The square goes first: the ball covers
/// the place XY is clicked at.
pub(super) fn pocket_to_the_centre(driver: &mut Driver, watch: &mut Watch) {
    let new = driver.new_document(NewDoc::Part).map(|()| StepKind::File);
    watch.step(driver, "a new part for a ball", new);
    let corners = Corners { from: Point2 { x: -HALF, y: -HALF }, to: Point2 { x: HALF, y: HALF } };
    rectangle_sketch(driver, watch, &RectangleSketch { name: "a square on XY", place: plane_xy(), corners });
    let radius = vec![Typed::number(code!("radius"), RADIUS)];
    let ball = part_tool(driver, code!("sphere"), vec![Aim::Space(Point3::ORIGIN)], radius);
    watch.step(driver, "a ball of 40 about the origin", ball);
    let cut = pocket(driver);
    watch.step(driver, "the square cut 1 deep along the ball, its walls to the centre", cut);
}

/// The square, chosen by its row, cut along the round of the ball.
fn pocket(driver: &mut Driver) -> Result<StepKind, DriverError> {
    let square = driver.last_node(Some(FeatureCode::Sketch))?;
    driver.select_row(square)?;
    let extrude = driver.tool(PART, code!("extrude"))?;
    // the front of the ball: 0.6 and 0.8 of its radius
    let on_ball = Aim::Face(Point3 { x: 0.0, y: -0.6 * RADIUS, z: 0.8 * RADIUS });
    let mut using = ToolUse::of(extrude, vec![on_ball], vec![Typed::number(code!("length"), 1.0)]);
    using.modes = vec![
        mode_of(ModeKey::of(code!("combine")), code!("cut")),
        mode_of(ModeKey::of(code!("extent")), code!("along-face")),
        mode_of(ModeKey::of(code!("walls")), code!("normal-to-face")),
    ];
    driver.use_tool(&using)?;
    Ok(StepKind::Edit)
}
