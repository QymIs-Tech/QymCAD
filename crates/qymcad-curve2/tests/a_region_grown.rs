//! A REGION GROWN COVERS WHAT STANDS WITHIN THE DISTANCE OF IT AND NOTHING MORE, AND WHAT TWO REGIONS SHARE IS WHAT
//! LIES IN BOTH, over generated rounded rooms with round holes, some shaped as a C so the growth closes round a place,
//! of every distance from nothing to past the width of the holes, moved against each other by every step: a place
//! nearer than the distance lies in the grown region, a farther one lies in none, a place lies in the answer of the two
//! exactly when it lies in each, and both answers are the same asked twice.

use proptest::prelude::*;
use qymcad_curve2::arrange::Region;
use qymcad_curve2::{Arc2, Bulge, Closure, Contour, Curve, Sweep, TaggedEdge};
use qymcad_math::{Angle, Box2, Length, Point2, Vec2, tol};

/// A room: its size, what is cut into its right side, its hole.
#[derive(Clone, Copy, Debug)]
struct Room {
    size: Vec2,
    /// How wide the mouth in the middle of the right side is, three quarters of the room deep; none under a millimetre.
    mouth: f64,
    /// The radius of the hole near the left side; none under a millimetre.
    hole: f64,
    /// Where its corner stands.
    at: Vec2,
}

impl Room {
    /// The region the room is.
    fn region(self) -> Region<usize> {
        let Room { size, mouth, hole, at } = self;
        let place = |x: f64, y: f64| Point2 { x, y } + at;
        let mut corners = vec![place(0.0, 0.0), place(size.x, 0.0)];
        if mouth >= 1.0 {
            let (low, high, deep) = (0.5 * (size.y - mouth), f64::midpoint(size.y, mouth), 0.25 * size.x + 8.0);
            corners.extend([place(size.x, low), place(deep, low), place(deep, high), place(size.x, high)]);
        }
        corners.extend([place(size.x, size.y), place(0.0, size.y)]);
        let sides: Vec<Bulge> = corners.into_iter().map(|at| Bulge { at, bulge: 0.0 }).collect();
        let outer = Contour::of_bulges(&sides, Closure::Closed).expect("the sides of a room meet");
        let centre = place(4.0, 0.5 * size.y);
        let round = Curve::Round(Arc2 { centre, radius: hole, start: Angle::ZERO, sweep: Sweep::Whole });
        let holes = if hole >= 1.0 {
            vec![Contour::new(vec![TaggedEdge { curve: round, tag: 99 }]).expect("a circle")]
        } else {
            Vec::new()
        };
        Region { outer, holes }
    }
}

/// A room drawn.
fn room() -> impl Strategy<Value = Room> {
    let at = (-30.0..30.0f64, -30.0..30.0f64).prop_map(|(x, y)| Vec2 { x, y });
    (30.0..60.0f64, 20.0..40.0f64, 0.0..12.0f64, 0.0..3.0f64, at).prop_map(|(x, y, mouth, hole, at)| Room {
        size: Vec2 { x, y },
        mouth,
        hole,
        at,
    })
}

/// How far `p` stands from `region`, below zero inside it.
fn off(region: &Region<usize>, p: Point2) -> f64 {
    let walls = region.distance_to(p).unwrap_or(f64::INFINITY);
    if region.contains(p) { -walls } else { walls }
}

/// The places of a grid over `region` and round it.
fn places(region: &Region<usize>, round: f64) -> Vec<Point2> {
    let Box2::Spanned(span) = region.outer.bounds().grown(Length::mm(round)) else { return Vec::new() };
    let size = span.max - span.min;
    let at = |i: u8, j: u8| span.min + Vec2 { x: size.x * f64::from(i) / 30.0, y: size.y * f64::from(j) / 30.0 };
    (0..=30).flat_map(|i| (0..=30).map(move |j| at(i, j))).collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn a_region_grown_covers_what_stands_within_the_distance_and_nothing_more(room in room(), by in 0.0..12.0f64) {
        let region = room.region();
        let ask = || region.grown(Length::mm(by)).map_err(|refused| TestCaseError::fail(format!("{refused:?}")));
        let grown = ask()?;
        prop_assert_eq!(&grown, &ask()?, "asked twice");
        for p in places(&region, 1.3 * by) {
            let from = off(&region, p);
            if (from - by).abs() > 2.0 * tol::OFFSET.mm {
                let covered = grown.iter().any(|one| one.contains(p));
                prop_assert_eq!(covered, from < by, "{:?} stands {} off, grown by {}", p, from, by);
            }
        }
    }

    #[test]
    fn what_two_regions_share_lies_in_both_and_is_all_of_it(one in room(), other in room()) {
        let (one, other) = (one.region(), other.region());
        let shared = one.common(&other);
        prop_assert_eq!(&shared, &one.common(&other), "asked twice");
        for p in places(&one, 5.0) {
            let (first, second) = (off(&one, p), off(&other, p));
            if first.abs().min(second.abs()) > 2.0 * tol::OFFSET.mm {
                let covered = shared.iter().any(|region| region.contains(p));
                prop_assert_eq!(covered, first < 0.0 && second < 0.0, "{:?} stands {} and {}", p, first, second);
            }
        }
    }
}

#[test]
fn a_distance_that_is_none_is_refused_and_none_at_all_leaves_the_region() {
    let region = Room { size: Vec2 { x: 40.0, y: 30.0 }, mouth: 0.0, hole: 2.0, at: Vec2 { x: 0.0, y: 0.0 } }.region();
    for by in [-1.0, f64::NAN, f64::INFINITY] {
        assert!(region.grown(Length::mm(by)).is_err(), "a growth by {by} is taken");
    }
    assert_eq!(region.grown(Length::mm(0.0)), Ok(vec![region.clone()]), "grown by nothing");
}
