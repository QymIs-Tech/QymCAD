//! SHAPES DRAWN SIDE BY SIDE, sharing sides and corners, worked on by the tools as a person works them: two rectangles
//! beside each other and a square on top of the right one, the corner of the left one rounded where the three meet;
//! then Extend on the side the two rectangles share, its end the end of the rounding, and a line drawn from the other
//! end of the rounding to the corner.
//!
//! Reported behaviour: Extend on the shared side moved the whole drawing and extended nothing, with no word why; a line
//! drawn after it from the end of the rounding made the lines of the left rectangle vanish and left the points.

use qymcad_harness::Driver;
use qymcad_math::Point2;
use qymcad_phrase::{Phrase, Tone, key};
use qymcad_tool::{Aim, code};

use super::corners::cut;
use super::kit::{empty_sketch, held_sketch, told_times};
use super::{chain, curve_count};

/// A rectangle by two opposite corners.
struct Corners {
    from: Point2,
    to: Point2,
}

/// The left rectangle 20 x 60, the right one beside it, the square 20 x 20 on top of the right one.
const SHAPES: [Corners; 3] = [
    Corners { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 20.0, y: 60.0 } },
    Corners { from: Point2 { x: 20.0, y: 0.0 }, to: Point2 { x: 40.0, y: 60.0 } },
    Corners { from: Point2 { x: 20.0, y: 60.0 }, to: Point2 { x: 40.0, y: 80.0 } },
];

/// The radius the top right corner of the left rectangle is rounded by: the rounding runs from (8, 60) to (20, 48).
const ROUNDING: f64 = 12.0;

/// The three shapes drawn with the rectangle tool, the corner of the left one at (20, 60) rounded by its top and its
/// right side. The right rectangle takes the clicked corner (20, 0) of the left one; its corner (20, 60) is a point of its
/// own, so the shared side is two lines lying over each other, and a click on it takes the one drawn first.
fn shapes_rounded(name: &str) -> Driver {
    let mut driver = empty_sketch(name);
    let tool = driver.tool("sketch", code!("rect")).expect("the rectangle tool");
    driver.take(&tool).expect("taken");
    for shape in &SHAPES {
        for at in [shape.from, shape.to] {
            driver.click_aim(&Aim::Sheet(at)).expect("a corner");
        }
    }
    driver.put_down().expect("put down");
    cut(&mut driver, &code!("corner"), None, &[Point2 { x: 10.0, y: 60.0 }, Point2 { x: 20.0, y: 30.0 }], ROUNDING);
    driver.put_down().expect("put down");
    driver.settle().expect("settled");
    driver
}

/// Where every point of the open sketch stands.
fn standing(driver: &mut Driver) -> Vec<Point2> {
    held_sketch(driver).points.iter().map(|point| point.at).collect()
}

/// Of `places`, those no curve of the open sketch runs through.
fn bare(driver: &mut Driver, places: &[Point2]) -> Vec<Point2> {
    let held = held_sketch(driver);
    let curves: Vec<qymcad_curve2::Curve> = held.entities.iter().filter_map(|entity| held.curve(entity)).collect();
    places
        .iter()
        .copied()
        .filter(|at| !curves.iter().any(|curve| curve.nearest(*at).point.distance(*at) < 1e-6))
        .collect()
}

/// EXTEND ON THE SHARED SIDE, WHOSE UPPER END IS THE END OF THE ROUNDING, MOVES NOTHING AND SAYS THE END IS JOINED: the
/// side clicked twice with Extend in hand; no point of the sketch moved, and the refusal says the end is shared.
#[test]
fn extend_on_a_side_whose_end_is_the_end_of_a_rounding_moves_nothing_and_says_why() {
    let mut driver = shapes_rounded("side-by-side-extend");
    let before = standing(&mut driver);
    let told = driver.harness().told_count();
    let tool = driver.tool("sketch", code!("extend")).expect("extend");
    driver.take(&tool).expect("taken");
    for _ in 0..2 {
        driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 30.0 })).expect("the shared side clicked");
    }
    driver.settle().expect("settled");
    let after = standing(&mut driver);
    let joined = told_times(&driver, told, &Phrase::new(key!("sketch-extend-end-joined")), Tone::Refusal);
    driver.quit();
    assert_eq!(after, before, "Extend on the shared side moved the points of the sketch");
    assert!(joined > 0, "Extend on the shared side did not say the end is joined");
}

/// A LINE FROM THE END OF THE ROUNDING TO THE CORNER LEAVES EVERY OTHER LINE WHERE IT WAS: after Extend on the shared
/// side, a line drawn from (8, 60) to (20, 60); the sketch holds one curve more, and every side and the rounding of the
/// left rectangle and the sides of the right one still run where they ran.
#[test]
fn a_line_from_the_end_of_a_rounding_leaves_the_lines_beside_it() {
    let mut driver = shapes_rounded("side-by-side-line");
    let extend = driver.tool("sketch", code!("extend")).expect("extend");
    driver.take(&extend).expect("taken");
    for _ in 0..2 {
        driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 30.0 })).expect("the shared side clicked");
    }
    driver.put_down().expect("put down");
    let before = curve_count(&mut driver);
    chain(&mut driver, &[Point2 { x: 8.0, y: 60.0 }, Point2 { x: 20.0, y: 60.0 }]);
    driver.settle().expect("settled");
    let after = curve_count(&mut driver);
    let half = std::f64::consts::FRAC_PI_4;
    let shown = [
        Point2 { x: 0.0, y: 30.0 },
        Point2 { x: 10.0, y: 0.0 },
        Point2 { x: 4.0, y: 60.0 },
        Point2 { x: 8.0 + ROUNDING * half.cos(), y: 48.0 + ROUNDING * half.sin() },
        Point2 { x: 30.0, y: 0.0 },
        Point2 { x: 40.0, y: 30.0 },
        Point2 { x: 30.0, y: 80.0 },
    ];
    let gone = bare(&mut driver, &shown);
    driver.quit();
    assert_eq!(after, before + 1, "a line drawn left {after} curves, there were {before}");
    assert!(gone.is_empty(), "after the line from the end of the rounding no curve runs through {gone:?}");
}
