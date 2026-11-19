//! Which loop of points holds which: a square inside another is held and does not touch it, a square sharing a side
//! with its outer one touches it, a square reaching out of it is not held, and the touch distance is a millionth of
//! the outer polygon's size.

use qymcad_curve2::polygon::{Loops, RegularCorner, RegularRing, holds_all, touches};
use qymcad_math::Point2;

/// A square of side `side` with its lower left corner at `at`.
#[derive(Clone, Copy)]
struct Square {
    at: Point2,
    side: f64,
}

fn square(sq: Square) -> Vec<Point2> {
    let Square { at, side } = sq;
    vec![
        at,
        Point2 { x: at.x + side, y: at.y },
        Point2 { x: at.x + side, y: at.y + side },
        Point2 { x: at.x, y: at.y + side },
    ]
}

fn outer() -> Vec<Point2> {
    square(Square { at: Point2 { x: 0.0, y: 0.0 }, side: 100.0 })
}

#[test]
fn a_loop_inside_another_is_held_and_one_reaching_out_is_not() {
    let inside = square(Square { at: Point2 { x: 10.0, y: 10.0 }, side: 20.0 });
    assert!(holds_all(Loops { outer: &outer(), inner: &inside }));
    assert!(!touches(Loops { outer: &outer(), inner: &inside }));
    let out = square(Square { at: Point2 { x: 90.0, y: 10.0 }, side: 20.0 });
    assert!(!holds_all(Loops { outer: &outer(), inner: &out }), "a loop reaching out of the outer one is held");
    assert!(!holds_all(Loops { outer: &inside, inner: &outer() }), "the inner loop holds the outer one");
    assert!(!holds_all(Loops { outer: &outer(), inner: &[] }), "no points are held");
    assert!(!holds_all(Loops { outer: &outer()[..2], inner: &inside }), "two points hold something");
}

#[test]
fn a_loop_on_the_boundary_touches_within_a_millionth_of_the_size() {
    // the diagonal of the outer square is 141.42 mm: a touch within 1.41e-4 mm
    let on_side = square(Square { at: Point2 { x: 0.0, y: 10.0 }, side: 20.0 });
    assert!(touches(Loops { outer: &outer(), inner: &on_side }), "a loop sharing a side does not touch");
    let near = square(Square { at: Point2 { x: 1.0e-4, y: 10.0 }, side: 20.0 });
    assert!(touches(Loops { outer: &outer(), inner: &near }), "a loop 1e-4 mm off the side does not touch");
    let off = square(Square { at: Point2 { x: 2.0e-4, y: 10.0 }, side: 20.0 });
    assert!(!touches(Loops { outer: &outer(), inner: &off }), "a loop 2e-4 mm off the side touches");
}

/// THE CORNERS OF A REGULAR POLYGON (`RegularRing::corner`), as the drawing of a polygon and a polygon profile lay them:
/// a hexagon of radius 2 about (1, 1) with its first corner at 0.5 rad has that corner at (1 + 2 cos 0.5, 1 + 2 sin
/// 0.5) and its fourth across the middle from it.
#[test]
fn the_corners_of_a_regular_polygon_stand_round_its_ring() {
    let middle = Point2 { x: 1.0, y: 1.0 };
    let ring = RegularRing { middle, radius: 2.0, first: 0.5 };
    let first = ring.corner(RegularCorner { index: 0, sides: 6 });
    let fourth = ring.corner(RegularCorner { index: 3, sides: 6 });
    let want = Point2 { x: 1.0 + 2.0 * 0.5_f64.cos(), y: 1.0 + 2.0 * 0.5_f64.sin() };
    assert!(first.distance(want) <= 1e-12, "the first corner {first:?}, want {want:?}");
    assert!(first.lerp(fourth, 0.5).distance(middle) <= 1e-12, "the fourth corner {fourth:?} is not across the middle");
}
