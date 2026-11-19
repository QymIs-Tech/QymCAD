//! The dimensions between round curves and ellipses: the quadrants of two circles, the height of a block centred on the
//! axis, and the frame of a dimension between an ellipse and a line.

use super::*;

/// The distances between two points the open sketch holds.
fn distance_ends(driver: &mut Driver) -> Vec<Apart> {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let held = doc.sketch(sketch).expect("the sketch held");
            let at = |id| held.point_at(id);
            held.constraints
                .iter()
                .filter_map(|constraint| {
                    let ConstraintKind::Distance { first, second, .. } = &constraint.kind else { return None };
                    let ValueInput::Literal(number) = constraint.dimension()?.value.input() else { return None };
                    Some(Apart { number: *number, ends: [at(*first)?, at(*second)?] })
                })
                .collect()
        })
        .expect("the program runs")
}

/// A DIMENSION FROM A QUADRANT STANDS ON A POINT MADE THERE: circles of 20 about (0, 30) and (50, 30), the dimension
/// tool clicked on the far quadrants (-10, 30) and (60, 30) and the label put below - Enter with nothing typed lays a
/// distance of 70 between two points made on those quadrants, each held on its circle and level with its centre, in
/// one undo step. Red before: the clicks took the circles and laid the least distance between the near sides, 30.
#[test]
fn a_dimension_clicked_on_the_quadrants_of_two_circles_measures_between_them() {
    let mut driver = start("dim-quadrants");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    super::super::level::sized_circle(&mut driver, Point2 { x: 0.0, y: 30.0 }, 20.0);
    super::super::level::sized_circle(&mut driver, Point2 { x: 50.0, y: 30.0 }, 20.0);
    let points_before = driver
        .harness()
        .read(|read| read.doc().sketches().iter().map(|sketch| sketch.points.len()).sum::<usize>())
        .expect("the program runs");
    let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: -10.0, y: 30.0 })).expect("the far quadrant of the first");
    driver.click_aim(&Aim::Sheet(Point2 { x: 60.0, y: 30.0 })).expect("the far quadrant of the second");
    driver.click_aim(&Aim::Sheet(Point2 { x: 25.0, y: 12.0 })).expect("the label put below");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let laid = distance_ends(&mut driver);
    let points_laid = driver
        .harness()
        .read(|read| read.doc().sketches().iter().map(|sketch| sketch.points.len()).sum::<usize>())
        .expect("the program runs");
    driver.undo().expect("undo");
    driver.settle().expect("settled");
    let undone = distance_ends(&mut driver);
    let points_undone = driver
        .harness()
        .read(|read| read.doc().sketches().iter().map(|sketch| sketch.points.len()).sum::<usize>())
        .expect("the program runs");
    driver.quit();
    let near = |a: Point2, b: Point2| a.distance(b) < 1e-6;
    let mut faults = Vec::new();
    match laid.as_slice() {
        [Apart { number, ends: [one, two] }]
            if (number - 70.0).abs() < 1e-6
                && near(*one, Point2 { x: -10.0, y: 30.0 })
                && near(*two, Point2 { x: 60.0, y: 30.0 }) => {}
        other => faults.push(format!("laid {other:?}, wanted 70 between (-10, 30) and (60, 30)")),
    }
    if points_laid != points_before + 2 {
        faults.push(format!("points {points_before} before, {points_laid} after: wanted two made"));
    }
    if !undone.is_empty() || points_undone != points_before {
        faults.push(format!("one undo left {undone:?} and {points_undone} points of {points_before}"));
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// THE BLOCK CENTRED ON THE X AXIS IS GIVEN ITS HEIGHT: the fixture `block-off-axis` draws a rectangle from (200, -10)
/// to (240, 10), gives it its width and its height and extrudes it. Its right side clicked at its middle (240, 0) and
/// the label put right of it at (248, 0) put the label on the X axis, which the dimension tool takes as the second
/// thing measured, and no box opened for the
/// height; the fixture clicks a side a quarter along when its middle stands on an axis. Red before: `NoField value`,
/// the dimension tool left in hand, every point of `part:array-circular` red.
#[test]
fn the_block_centred_on_the_x_axis_is_given_its_height() {
    let mut driver = start("dimension-on-an-axis");
    let built = Fixture::BlockOffAxis.build(&mut driver);
    let told: Vec<String> = driver.harness().told().into_iter().rev().take(4).map(|told| told.words).collect();
    driver.quit();
    assert!(built.is_ok(), "the block off the axis built: {built:?}; said {told:?}");
}

/// The longest a frame of the dimension between an ellipse and a line may hold the window, held in the tier of time of
/// a release build ([`qymcad_math::work::measures_time`]). Measured in the test builds: the released window's longest
/// frame of the gesture 0.23 s (its line picked; stand `the_frames_of_a_dimension_between_an_ellipse_and_a_line`), this
/// window's 0.02 to 0.04 s.
const ELLIPSE_FRAME: std::time::Duration = std::time::Duration::from_millis(500);

/// The most work (processor time of the thread running it, the measure of the released stand) a frame of each step of
/// that gesture may take, held in the tier of time as [`ELLIPSE_FRAME`] is. The released window's longest frames by
/// work: 0.006 s the ellipse picked, 0.23 s the line, 0.035 s the label, 0.027 s Enter; this window's 0.01 to 0.02 s.
/// Reported behaviour: every frame that drew the picture of the view again worked 0.08 to 0.10 s turning its pixels
/// into bytes, unoptimised where the generic canvas was compiled.
const ELLIPSE_WORK: std::time::Duration = std::time::Duration::from_millis(60);

/// THE WINDOW KEEPS MOVING WHILE A DIMENSION BETWEEN AN ELLIPSE AND A LINE IS LAID: no frame of the gesture - the
/// tool taken, the ellipse, the line and the place of the label clicked, Enter - holds the window past
/// [`ELLIPSE_FRAME`], and none works past [`ELLIPSE_WORK`]. Reported behaviour: one frame of that dimension took
/// 28.7 s; the worst frames of the steps were 0.15, 30.2, 6.3 and 3.8 s.
#[test]
fn no_frame_of_a_dimension_between_an_ellipse_and_a_line_holds_the_window() {
    let mut driver = start("dim-ellipse-frame");
    Fixture::LineInSketch.build(&mut driver).expect("a line in a sketch");
    ellipse(&mut driver);
    driver.calm_frames();
    let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
    driver.take(&tool).expect("taken");
    let mut worst = Vec::new();
    let mut work = Vec::new();
    for at in [Point2 { x: 0.0, y: 26.0 }, Point2 { x: 12.0, y: 0.0 }, Point2 { x: 15.0, y: 15.0 }] {
        driver.click_aim(&Aim::Sheet(at)).expect("a click");
        worst.push(driver.worst_frame());
        work.push(driver.worst_work());
        driver.calm_frames();
    }
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    worst.push(driver.worst_frame());
    work.push(driver.worst_work());
    driver.quit();
    eprintln!("the worst frame of each step: {worst:?}, by work {work:?}");
    if qymcad_math::work::measures_time() {
        assert!(worst.iter().all(|took| *took < ELLIPSE_FRAME), "frames past {ELLIPSE_FRAME:?}: {worst:?}");
        assert!(work.iter().all(|took| *took < ELLIPSE_WORK), "frames working past {ELLIPSE_WORK:?}: {work:?}");
    }
}
