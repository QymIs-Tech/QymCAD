//! Coincident ends are welded within the distance asked: two ends of a corner come apart by 0.036 mm are one point
//! within 0.2 mm, and the two lines become one chain through it; the corner of a triangle left 0.05 mm off the origin
//! closes within 0.1 mm into one closed loop of its three sides; points farther apart than the distance stay two.
//!
//! Which points a sketch lets be welded (never the centres of concentric circles, never the origin or the axes) is the
//! sketch's choice, not a door of this crate.

use qymcad_curve2::weld::{Grid, chains};
use qymcad_curve2::{Closure, Curve, Segment2, TaggedEdge};
use qymcad_math::{Length, Point2};

#[macro_use]
#[expect(dead_code, reason = "each probe of the curves takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

macro_rules! side {
    ($from:expr => $to:expr, $tag:expr) => {
        TaggedEdge { curve: Curve::Line(Segment2 { from: $from, to: $to }), tag: $tag }
    };
}

#[test]
fn a_corner_come_apart_is_one_point_within_the_weld() {
    let mut grid = Grid::new(Length::mm(0.2));
    let corner = grid.weld(p!(10.0, 0.0)).expect("a finite point");
    let apart = grid.weld(p!(10.02, 0.03)).expect("a finite point");
    assert_eq!(corner, apart, "the two ends of the corner 0.036 apart are one point within 0.2");
    let far = grid.weld(p!(0.0, 0.0)).expect("a finite point");
    assert_ne!(far, corner, "a point 10 off is another point");
    assert_eq!(grid.len(), 2, "{:?}", grid.points());
    let joined = chains(
        vec![side!(p!(0.0, 0.0) => p!(10.0, 0.0), 0_u32), side!(p!(10.02, 0.03) => p!(10.0, 10.0), 1_u32)],
        Length::mm(0.2),
    );
    assert_eq!(joined.contours.len(), 1, "the two lines are one chain through their corner: {:#?}", joined.contours);
    assert_eq!(joined.contours[0].closure(), Closure::Open);
    assert_eq!(joined.contours[0].edges().len(), 2);
    assert!(joined.left.is_empty(), "{:?}", joined.left);
}

#[test]
fn a_gap_at_the_origin_bigger_than_the_profile_weld_closes_within_a_tenth() {
    let edges = || {
        vec![
            side!(p!(0.0, 0.0) => p!(10.0, 0.0), 0_u32),
            side!(p!(10.0, 0.0) => p!(10.0, 10.0), 1_u32),
            side!(p!(10.0, 10.0) => p!(0.05, 0.0), 2_u32),
        ]
    };
    let healed = chains(edges(), Length::mm(0.1));
    assert_eq!(healed.contours.len(), 1, "{:#?}", healed.contours);
    let triangle = &healed.contours[0];
    assert_eq!(triangle.closure(), Closure::Closed, "the corner at the origin closes within 0.1");
    assert_eq!(triangle.edges().len(), 3);
    let torn = chains(edges(), Length::mm(0.01));
    assert!(torn.contours.iter().all(|c| c.closure() == Closure::Open), "a gap of 0.05 closed within 0.01: {torn:#?}");
}
