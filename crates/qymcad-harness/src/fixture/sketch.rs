//! THE FIXTURES OF THE SKETCH'S CONTRACTS: a new part with a sketch opened on XY (or on the top of the block) and the
//! curves the contracts click drawn on it, some of them picked, one copied to the clipboard.

use qymcad_tool::{Aim, code};

use qymcad_math::Point2;

use super::steps::{
    Corners, SKETCH, Setup, block, circle, lines, new_part, part_with_sketch_on, plane_xy, rectangle, sized_rectangle,
    sketch_on,
};
use crate::driver::Driver;
use crate::error::DriverError;
use crate::person::ToolUse;

/// The line of 30 at 45 deg from the origin ends at 30 / sqrt(2) on both axes.
const HALF_DIAGONAL: f64 = 30.0 * std::f64::consts::FRAC_1_SQRT_2;

/// A new part's sketch on XY, open, holding a 40 x 30 rectangle from the origin.
pub(super) fn rectangle_in_sketch(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    part_with_sketch_on(driver, setup, plane_xy())?;
    rectangle(driver, Corners { from: Point2 { x: 0.0, y: 0.0 }, to: super::part::block_far() })
}

/// The rectangle with its width and height given by dimensions laid beside its bottom and its right side.
pub(super) fn sized_rectangle_in_sketch(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    part_with_sketch_on(driver, setup, plane_xy())?;
    sized_rectangle(driver, Corners { from: Point2 { x: 0.0, y: 0.0 }, to: super::part::block_far() })
}

/// The rectangle with its bottom side picked.
pub(super) fn rectangle_side_picked(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    rectangle_in_sketch(driver, setup)?;
    driver.select(&[Aim::Sheet(Point2 { x: 20.0, y: 0.0 })])
}

/// A circle of radius 10 about the origin.
pub(super) fn circle_in_sketch(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    part_with_sketch_on(driver, setup, plane_xy())?;
    circle(driver, Point2 { x: 0.0, y: 0.0 }, 10.0)
}

/// Two lines of 30 from the origin, along X and at 45 deg.
pub(super) fn two_lines_in_sketch(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    part_with_sketch_on(driver, setup, plane_xy())?;
    lines(driver, &[Point2 { x: 0.0, y: 0.0 }, Point2 { x: 30.0, y: 0.0 }])?;
    lines(driver, &[Point2 { x: 0.0, y: 0.0 }, Point2 { x: HALF_DIAGONAL, y: HALF_DIAGONAL }])
}

/// A line of 30 from the origin along X and a line of 20 from the origin at 45 deg: the end of the first and the
/// middle of the second stand apart, so a midpoint has something to move.
pub(super) fn two_lines_of_two_lengths(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    part_with_sketch_on(driver, setup, plane_xy())?;
    lines(driver, &[Point2 { x: 0.0, y: 0.0 }, Point2 { x: 30.0, y: 0.0 }])?;
    lines(driver, &[Point2 { x: 0.0, y: 0.0 }, Point2 { x: HALF_DIAGONAL * 2.0 / 3.0, y: HALF_DIAGONAL * 2.0 / 3.0 }])
}

/// Two circles of radius 5, about the origin and about (30, 0).
pub(super) fn two_circles_in_sketch(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    part_with_sketch_on(driver, setup, plane_xy())?;
    circle(driver, Point2 { x: 0.0, y: 0.0 }, 5.0)?;
    circle(driver, Point2 { x: 30.0, y: 0.0 }, 5.0)
}

/// A circle of radius 10 about the origin and a line from (-20, 0) to (20, 0) across it.
pub(super) fn line_through_circle(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    part_with_sketch_on(driver, setup, plane_xy())?;
    circle(driver, Point2 { x: 0.0, y: 0.0 }, 10.0)?;
    lines(driver, &[Point2 { x: -20.0, y: 0.0 }, Point2 { x: 20.0, y: 0.0 }])
}

/// A line from the origin to (20, 0) and an upright line across its way at x = 30.
pub(super) fn line_short_of_line(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    part_with_sketch_on(driver, setup, plane_xy())?;
    lines(driver, &[Point2 { x: 0.0, y: 0.0 }, Point2 { x: 20.0, y: 0.0 }])?;
    lines(driver, &[Point2 { x: 30.0, y: -20.0 }, Point2 { x: 30.0, y: 20.0 }])
}

/// One chain of the line tool from (30, 0) to the origin and up to (0, 30).
pub(super) fn corner_in_sketch(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    part_with_sketch_on(driver, setup, plane_xy())?;
    lines(driver, &[Point2 { x: 30.0, y: 0.0 }, Point2 { x: 0.0, y: 0.0 }, Point2 { x: 0.0, y: 30.0 }])
}

/// A line from (10, 5) to (30, 25), picked, and an upright line from (0, -20) to (0, 20).
pub(super) fn line_and_axis_picked(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    part_with_sketch_on(driver, setup, plane_xy())?;
    lines(driver, &[Point2 { x: 10.0, y: 5.0 }, Point2 { x: 30.0, y: 25.0 }])?;
    lines(driver, &[Point2 { x: 0.0, y: -20.0 }, Point2 { x: 0.0, y: 20.0 }])?;
    driver.select(&[Aim::Sheet(Point2 { x: 20.0, y: 15.0 })])
}

/// The picked line copied to the clipboard by the base point (10, 5).
pub(super) fn line_and_axis_copied(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    line_and_axis_picked(driver, setup)?;
    let tool = driver.tool(SKETCH, code!("clip-copy"))?;
    driver.use_tool(&ToolUse::drawn(tool, vec![Aim::Sheet(Point2 { x: 10.0, y: 5.0 })]))
}

/// A line from (-20, 0) to (20, 0) and an upright line from (0, -20) to (0, 20), both picked.
pub(super) fn lines_crossing_picked(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    part_with_sketch_on(driver, setup, plane_xy())?;
    lines(driver, &[Point2 { x: -20.0, y: 0.0 }, Point2 { x: 20.0, y: 0.0 }])?;
    lines(driver, &[Point2 { x: 0.0, y: -20.0 }, Point2 { x: 0.0, y: 20.0 }])?;
    driver.select(&[Aim::Sheet(Point2 { x: 10.0, y: 0.0 }), Aim::Sheet(Point2 { x: 0.0, y: 10.0 })])
}

/// The block with a sketch opened on its top face.
pub(super) fn sketch_on_block_top(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    new_part(driver, setup)?;
    block(
        driver,
        Corners { from: Point2 { x: 0.0, y: 0.0 }, to: super::part::block_far() },
        qymcad_tool::kit::BLOCK.height,
    )?;
    sketch_on(driver, Aim::Face(qymcad_tool::kit::BLOCK.top()))
}

/// A line from (-20, 0) to (20, 0).
pub(super) fn line_in_sketch(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    part_with_sketch_on(driver, setup, plane_xy())?;
    lines(driver, &[Point2 { x: -20.0, y: 0.0 }, Point2 { x: 20.0, y: 0.0 }])
}

/// A quarter arc of radius 20 about the origin from (20, 0) to (0, 20), drawn by its centre, its start and its end.
pub(super) fn arc_in_sketch(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    part_with_sketch_on(driver, setup, plane_xy())?;
    let tool = driver.tool(SKETCH, code!("arc"))?;
    let clicks = [Point2 { x: 0.0, y: 0.0 }, Point2 { x: 20.0, y: 0.0 }, Point2 { x: 0.0, y: 20.0 }];
    driver.use_tool(&ToolUse::drawn(tool, clicks.into_iter().map(Aim::Sheet).collect()))
}

/// An ellipse about the origin, its major radius 20 along X and its minor 10, drawn by its centre and the ends of its
/// two radii.
pub(super) fn ellipse_in_sketch(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    part_with_sketch_on(driver, setup, plane_xy())?;
    let tool = driver.tool(SKETCH, code!("ellipse"))?;
    let clicks = [Point2 { x: 0.0, y: 0.0 }, Point2 { x: 20.0, y: 0.0 }, Point2 { x: 0.0, y: 10.0 }];
    driver.use_tool(&ToolUse::drawn(tool, clicks.into_iter().map(Aim::Sheet).collect()))
}

/// A spline through (-20, 0), (-10, 10), (10, -10), (20, 0), laid by Esc after its last node.
pub(super) fn spline_in_sketch(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    part_with_sketch_on(driver, setup, plane_xy())?;
    let tool = driver.tool(SKETCH, code!("spline"))?;
    let clicks = [
        Point2 { x: -20.0, y: 0.0 },
        Point2 { x: -10.0, y: 10.0 },
        Point2 { x: 10.0, y: -10.0 },
        Point2 { x: 20.0, y: 0.0 },
    ];
    driver.use_tool(&ToolUse::drawn(tool, clicks.into_iter().map(Aim::Sheet).collect()))
}
