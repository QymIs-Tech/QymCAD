//! The corners the sketch's corner tools find between curves of every kind that has ends: a spline and a line that
//! share an end make a corner at it, read by the same rule of ends the operation reads
//! ([`qymcad_ops::curves_ending_at`]).

use super::*;

/// The end the line and the spline share; the line comes to it from the left.
const SHARED: Point2 = Point2 { x: 40.0, y: 40.0 };

/// A line from (0, 40) to the shared end and an open spline from there through (55, 48) to (60, 65).
fn line_and_spline(driver: &mut Driver) {
    chain(driver, &[Point2 { x: 0.0, y: 40.0 }, SHARED]);
    crate::sketch::spline(driver, &[SHARED, Point2 { x: 55.0, y: 48.0 }, Point2 { x: 60.0, y: 65.0 }]);
}

/// A LINE AND A SPLINE THAT SHARE AN END ARE ROUNDED AT THAT END: the line, then the spline on its line off its nodes
/// with Shift, picked with the rounding, 3 typed and Enter - one arc of R3 stands within 10 mm of the shared end, above
/// the line, in the corner the two make.
/// Red before: the tool read the ends of lines and arcs only, took the pair for two curves that do not meet and looked
/// for their crossing.
#[test]
fn a_line_and_a_spline_that_share_an_end_are_rounded_at_that_end() {
    let mut driver = start("corner-line-spline-shared-end");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    line_and_spline(&mut driver);
    let tool = driver.tool("sketch", code!("corner")).expect("the rounding");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::OnCurve(Point2 { x: 20.0, y: 40.0 })).expect("the line");
    let on_spline = driver.aim(&Aim::OnCurve(Point2 { x: 48.0, y: 43.0 })).expect("the spline on screen");
    driver.click_holding(on_spline, egui::Modifiers::SHIFT).expect("the spline with Shift");
    let typed = driver.type_field(&FieldKey::of(code!("radius")), "3");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let laid: Vec<Point2> =
        arcs(&mut driver).into_iter().filter(|arc| (arc.radius - 3.0).abs() < 1e-6).map(|arc| arc.centre).collect();
    driver.quit();
    assert!(
        typed.is_ok() && laid.len() == 1 && laid.iter().all(|c| c.distance(SHARED) < 10.0 && c.y > SHARED.y),
        "typed {typed:?}; the arcs of R3 stand about {laid:?}, not one in the corner at {SHARED:?}"
    );
}

/// FILLET ALL ROUNDS THE CORNERS A SPLINE MAKES WITH THE LINES OF ITS SHAPE: two lines (0, 10) - (40, 10) - (40, 40)
/// closed by a spline from (40, 40) through (15, 35) back to (0, 10), the bottom clicked with fillet all, 2 typed and
/// Enter - three arcs of R2, one at each corner of the shape. Red before: the walk of the shape stopped at the spline
/// and rounded the one corner of the two lines.
#[test]
fn fillet_all_rounds_the_corners_a_spline_makes_with_the_lines_of_its_shape() {
    let mut driver = start("fillet-all-line-spline");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let corners = [Point2 { x: 0.0, y: 10.0 }, Point2 { x: 40.0, y: 10.0 }, Point2 { x: 40.0, y: 40.0 }];
    chain(&mut driver, &corners);
    crate::sketch::spline(&mut driver, &[corners[2], Point2 { x: 15.0, y: 35.0 }, corners[0]]);
    let tool = driver.tool("sketch", code!("fillet-all")).expect("fillet all");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 10.0 })).expect("the bottom");
    let typed = driver.type_field(&FieldKey::of(code!("radius")), "2");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let radii = arc_radii(&mut driver);
    driver.quit();
    let rounded = radii.iter().filter(|r| (*r - 2.0).abs() < 1e-6).count();
    assert!(typed.is_ok() && rounded == 3, "typed {typed:?}; the arcs laid: {radii:?}, not three of R2");
}
