//! A ring of points: its signed area by the shoelace sum and whether a point lies inside it by the parity of crossings
//! (`ring_area`, `ring_holds`, `odd_crossings`).

use qymcad_math::{Point2, odd_crossings, ring_area, ring_holds};

/// The square [0, 10] x [0, 10], counter-clockwise.
const SQUARE: [Point2; 4] =
    [Point2 { x: 0.0, y: 0.0 }, Point2 { x: 10.0, y: 0.0 }, Point2 { x: 10.0, y: 10.0 }, Point2 { x: 0.0, y: 10.0 }];

#[test]
fn a_ring_counter_clockwise_has_a_positive_area_and_clockwise_a_negative_one() {
    let mut back = SQUARE;
    back.reverse();
    assert!((ring_area(&SQUARE) - 100.0).abs() < 1e-12, "the square read {}", ring_area(&SQUARE));
    assert!((ring_area(&back) + 100.0).abs() < 1e-12, "the square run back read {}", ring_area(&back));
    assert!(ring_area(&SQUARE[..2]).abs() < 1e-12, "two points enclose nothing");
}

#[test]
fn a_point_inside_the_ring_is_held_and_one_outside_is_not() {
    let inside = Point2 { x: 3.0, y: 7.0 };
    let outside = Point2 { x: 13.0, y: 7.0 };
    let below = Point2 { x: 3.0, y: -1.0 };
    assert!(ring_holds(&SQUARE, inside), "a point inside");
    assert!(!ring_holds(&SQUARE, outside), "a point to the right");
    assert!(!ring_holds(&SQUARE, below), "a point below");
    // Only the two upright sides cross the line y = 7: the parity over them alone is the answer over all four.
    assert!(odd_crossings(&SQUARE, inside, &mut [1_usize, 3].into_iter()), "the band of the upright sides");
}
