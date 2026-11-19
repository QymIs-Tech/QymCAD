//! The corners a set of picked lines makes: every pair that meets, more than two on one point taken two at a time in
//! the order picked, a line picked twice once, a construction line never, two halves of one straight none.

use std::collections::BTreeSet;

use qymcad_doc::{EntityRec, EntityUse, Id, SketchRec};
use qymcad_math::Point2;
use qymcad_ops::{CornerPair, OpRequest, SetUse, SketchOp, corner_pairs};

use crate::bench::Bench;
use crate::kit::{Leg, ends, lines, point_at};

/// A triangle (0, 0), (40, 0), (20, 30).
const TRIANGLE: [Leg; 3] = [
    Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 40.0, y: 0.0 } },
    Leg { from: Point2 { x: 40.0, y: 0.0 }, to: Point2 { x: 20.0, y: 30.0 } },
    Leg { from: Point2 { x: 20.0, y: 30.0 }, to: Point2 { x: 0.0, y: 0.0 } },
];

/// One corner and a line far off on the other side of the sheet.
const CORNER_AND_FAR_LINE: [Leg; 3] = [
    Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 20.0, y: 0.0 } },
    Leg { from: Point2 { x: 20.0, y: 0.0 }, to: Point2 { x: 20.0, y: 20.0 } },
    Leg { from: Point2 { x: 200.0, y: 0.0 }, to: Point2 { x: 220.0, y: 0.0 } },
];

/// Four lines of one chain, a stair of three corners.
const CHAIN: [Leg; 4] = [
    Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 20.0, y: 0.0 } },
    Leg { from: Point2 { x: 20.0, y: 0.0 }, to: Point2 { x: 20.0, y: 20.0 } },
    Leg { from: Point2 { x: 20.0, y: 20.0 }, to: Point2 { x: 40.0, y: 20.0 } },
    Leg { from: Point2 { x: 40.0, y: 20.0 }, to: Point2 { x: 40.0, y: 40.0 } },
];

/// Two corners far apart with nothing joining them.
const APART: [Leg; 4] = [
    Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 20.0, y: 0.0 } },
    Leg { from: Point2 { x: 20.0, y: 0.0 }, to: Point2 { x: 20.0, y: 20.0 } },
    Leg { from: Point2 { x: 100.0, y: 0.0 }, to: Point2 { x: 120.0, y: 0.0 } },
    Leg { from: Point2 { x: 120.0, y: 0.0 }, to: Point2 { x: 120.0, y: 20.0 } },
];

/// Two squares sharing the point (20, 20): lines 1, 2, 4 and 7 stand on it (down, left, right, up).
pub(crate) const CROSS: [Leg; 8] = [
    Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 20.0, y: 0.0 } },
    Leg { from: Point2 { x: 20.0, y: 0.0 }, to: Point2 { x: 20.0, y: 20.0 } },
    Leg { from: Point2 { x: 20.0, y: 20.0 }, to: Point2 { x: 0.0, y: 20.0 } },
    Leg { from: Point2 { x: 0.0, y: 20.0 }, to: Point2 { x: 0.0, y: 0.0 } },
    Leg { from: Point2 { x: 20.0, y: 20.0 }, to: Point2 { x: 40.0, y: 20.0 } },
    Leg { from: Point2 { x: 40.0, y: 20.0 }, to: Point2 { x: 40.0, y: 40.0 } },
    Leg { from: Point2 { x: 40.0, y: 40.0 }, to: Point2 { x: 20.0, y: 40.0 } },
    Leg { from: Point2 { x: 20.0, y: 40.0 }, to: Point2 { x: 20.0, y: 20.0 } },
];

/// One line drawn as two halves meeting at (20, 0).
const HALVES: [Leg; 2] = [
    Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 20.0, y: 0.0 } },
    Leg { from: Point2 { x: 20.0, y: 0.0 }, to: Point2 { x: 40.0, y: 0.0 } },
];

/// A fresh sketch drawn by a check: the bench, the sketch as drawn, its lines in the order drawn.
struct Drawn {
    bench: Bench,
    sketch: SketchRec,
    lines: Vec<Id<EntityRec>>,
}

/// A fresh sketch holding a line for every leg, ends that meet shared.
fn drawn(name: &str, legs: &[Leg]) -> Drawn {
    let mut bench = Bench::new(name);
    let id = bench.sketch();
    let lines = lines(&mut bench, id, legs);
    let sketch = bench.sketch_held(id);
    Drawn { bench, sketch, lines }
}

/// A corner as the two lines in the order the rule pairs them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Paired {
    first: Id<EntityRec>,
    second: Id<EntityRec>,
}

/// The corners of `picked`, each as its two lines in order.
fn paired(sketch: &SketchRec, picked: &[Id<EntityRec>]) -> Vec<Paired> {
    corner_pairs(sketch, picked).corners.iter().map(|c| Paired { first: c.first, second: c.second }).collect()
}

/// A corner as a set of its two lines, whichever was picked first.
fn unordered(pairs: &[CornerPair]) -> BTreeSet<BTreeSet<Id<EntityRec>>> {
    pairs.iter().map(|p| [p.first, p.second].into_iter().collect()).collect()
}

#[test]
fn a_triangle_is_three_corners_and_two_of_its_lines_one() {
    let Drawn { bench: _bench, sketch: s, lines: l } = drawn("ported-pairs-triangle", &TRIANGLE);
    let all = corner_pairs(&s, &l);
    let want: BTreeSet<BTreeSet<Id<EntityRec>>> =
        [[l[0], l[1]], [l[1], l[2]], [l[2], l[0]]].into_iter().map(|p| p.into_iter().collect()).collect();
    assert_eq!(unordered(&all.corners), want, "each line of the contour with each other one");
    assert_eq!(corner_pairs(&s, &l[..2]).corners.len(), 1, "two of the three make one corner");
    for corner in &all.corners {
        for line in [corner.first, corner.second] {
            let at = ends(&s, line);
            assert!(at.start == corner.point || at.end == corner.point, "{corner:?}: {line:?} does not end there");
        }
    }
    assert_eq!(paired(&s, &[l[0], l[1], l[0], l[2]]), paired(&s, &l), "a line picked twice is one line");
}

#[test]
fn one_line_or_none_makes_no_corner_and_a_line_meeting_nothing_takes_none_away() {
    let Drawn { bench: _bench, sketch: s, lines: l } = drawn("ported-pairs-lone", &CORNER_AND_FAR_LINE);
    assert!(corner_pairs(&s, &l[..1]).corners.is_empty(), "one line is half of a corner");
    assert!(corner_pairs(&s, &[]).corners.is_empty(), "no lines, no corner");
    let want = vec![Paired { first: l[0], second: l[1] }];
    assert_eq!(paired(&s, &[l[0], l[2], l[1]]), want, "the line far off stands in no corner");
}

#[test]
fn a_chain_of_four_is_three_corners_and_two_corners_apart_are_two() {
    let chain = drawn("ported-pairs-chain", &CHAIN);
    let c = &chain.lines;
    let want = vec![
        Paired { first: c[0], second: c[1] },
        Paired { first: c[1], second: c[2] },
        Paired { first: c[2], second: c[3] },
    ];
    assert_eq!(paired(&chain.sketch, c), want, "a stair of three corners");
    let apart = drawn("ported-pairs-apart", &APART);
    let a = &apart.lines;
    let want = vec![Paired { first: a[0], second: a[1] }, Paired { first: a[2], second: a[3] }];
    assert_eq!(paired(&apart.sketch, a), want, "a set may hold two contours");
    assert_eq!(paired(&apart.sketch, &a[..3]).len(), 1, "the fourth line of the second corner is still wanted");
}

#[test]
fn four_lines_on_one_point_are_paired_two_at_a_time_in_the_order_picked() {
    let Drawn { bench: _bench, sketch: s, lines: l } = drawn("ported-pairs-cross", &CROSS);
    let shared = point_at(&s, Point2 { x: 20.0, y: 20.0 }).expect("the point the squares share");
    let e = [l[1], l[2], l[4], l[7]];
    for line in e {
        let at = ends(&s, line);
        assert!(at.start == shared || at.end == shared, "setup: {line:?} stands on the shared point");
    }
    let first = Paired { first: e[0], second: e[1] };
    assert_eq!(paired(&s, &e[..2]), vec![first], "the first two make the first corner");
    assert_eq!(paired(&s, &e[..3]), vec![first], "the third joins a corner made already");
    assert_eq!(paired(&s, &e), vec![first, Paired { first: e[2], second: e[3] }], "the fourth pairs with the third");
    let back = [e[3], e[2], e[1], e[0]];
    let want = vec![Paired { first: back[0], second: back[1] }, Paired { first: back[2], second: back[3] }];
    assert_eq!(paired(&s, &back), want, "picked the other way round they pair the other way");
    assert_eq!(paired(&s, &e), paired(&s, &e), "the same picks give the same corners twice");
}

#[test]
fn two_halves_of_one_straight_make_no_corner_and_are_named_passed_over() {
    let Drawn { bench: _bench, sketch: s, lines: l } = drawn("ported-pairs-straight", &HALVES);
    let found = corner_pairs(&s, &l);
    let mid = point_at(&s, Point2 { x: 20.0, y: 0.0 }).expect("the point the halves share");
    assert!(found.corners.is_empty(), "a joint of 180 deg is no corner: {found:?}");
    assert_eq!(found.straight, vec![mid], "the joint is passed over at its point");
    assert!(found.passed_over().is_some(), "the joint passed over is said");
}

#[test]
fn a_construction_line_is_no_side_of_a_corner() {
    let Drawn { mut bench, sketch: before, lines: l } = drawn("ported-pairs-construction", &TRIANGLE);
    bench.run(&OpRequest::Sketch(SketchOp::SetConstruction(SetUse {
        sketch: before.id,
        entities: vec![l[2]],
        usage: EntityUse::Construction,
    })));
    let s = bench.sketch_held(before.id);
    assert!(corner_pairs(&s, &[l[0], l[2]]).corners.is_empty(), "a side and a construction line made a corner");
    assert_eq!(paired(&s, &l), vec![Paired { first: l[0], second: l[1] }], "the two sides left make their corner");
}
