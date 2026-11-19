//! The generators of the plane geometry's inputs: points, curves of every kind, splines through generated nodes,
//! closed contours (star polygons, slots, discs) and scenes of several curves. Sizes run from a hundredth of a
//! millimetre to a few metres, angles over the whole turn, both windings.

use core::f64::consts::{PI, TAU};

use proptest::prelude::{Just, Strategy, prop_oneof};
use proptest::test_runner::Config;
use qymcad_curve2::{Arc2, BSpline, Closure, Contour, Curve, EllipseArc2, Segment2, SplineThrough, Sweep, TaggedEdge};
use qymcad_math::{Angle, Point2, Vec2};

/// The configuration of a property: `usual` cases on an ordinary run (chosen per property by its cost so the suite
/// stays within its minute), or the run's `PROPTEST_CASES`.
pub(crate) fn config(usual: u32) -> Config {
    let cases = std::env::var("PROPTEST_CASES").ok().and_then(|text| text.parse().ok()).unwrap_or(usual);
    Config { cases, ..Config::default() }
}

/// A coordinate of a drawing: within a metre of the origin.
pub(crate) fn coordinate() -> impl Strategy<Value = f64> {
    prop_oneof![Just(0.0), -1.0..1.0_f64, -1000.0..1000.0_f64]
}

/// A point of a drawing.
pub(crate) fn point() -> impl Strategy<Value = Point2> {
    (coordinate(), coordinate()).prop_map(|c| Point2 { x: c.0, y: c.1 })
}

/// A size: a hundredth of a millimetre to half a metre.
pub(crate) fn size() -> impl Strategy<Value = f64> {
    prop_oneof![0.01..1.0_f64, 1.0..50.0_f64, 50.0..500.0_f64]
}

/// An angle anywhere on the turn, in radians.
pub(crate) fn angle() -> impl Strategy<Value = f64> {
    -PI..PI
}

/// A sweep of an arc: a part either way, a hair short of the whole turn to a hair above nothing, or the whole.
pub(crate) fn sweep() -> impl Strategy<Value = Sweep> {
    let part =
        (0.01..TAU - 0.01, prop_oneof![Just(1.0), Just(-1.0)]).prop_map(|s| Sweep::Part(Angle::radians(s.0 * s.1)));
    prop_oneof![4 => part, 1 => Just(Sweep::Whole)]
}

/// A line of some length.
pub(crate) fn line() -> impl Strategy<Value = Curve> {
    (point(), angle(), size()).prop_map(|l| {
        let to = l.0 + Vec2::at_heading(Angle::radians(l.1)) * l.2;
        Curve::Line(Segment2 { from: l.0, to })
    })
}

/// A circle or an arc.
pub(crate) fn round() -> impl Strategy<Value = Curve> {
    (point(), size(), angle(), sweep())
        .prop_map(|a| Curve::Round(Arc2 { centre: a.0, radius: a.1, start: Angle::radians(a.2), sweep: a.3 }))
}

/// An ellipse or an arc of one: its axes square, the minor a share of the major.
pub(crate) fn oval() -> impl Strategy<Value = Curve> {
    (point(), size(), 0.1..1.0_f64, angle(), angle(), sweep()).prop_map(|e| {
        let way = Vec2::at_heading(Angle::radians(e.3));
        Curve::Oval(EllipseArc2 {
            centre: e.0,
            major: way * e.1,
            minor: way.left() * (e.1 * e.2),
            start: Angle::radians(e.4),
            sweep: e.5,
        })
    })
}

/// The nodes of a spline: 2 to `most` points, each a step from the one before, so a spline may bend tightly.
pub(crate) fn nodes(most: usize) -> impl Strategy<Value = Vec<Point2>> {
    (point(), proptest::collection::vec((angle(), 1.0..30.0_f64), 1..most)).prop_map(|n| {
        let mut at = n.0;
        let mut all = vec![at];
        for step in n.1 {
            at += Vec2::at_heading(Angle::radians(step.0)) * step.1;
            all.push(at);
        }
        all
    })
}

/// An open spline through 2 to `most` nodes.
pub(crate) fn spline(most: usize) -> impl Strategy<Value = Curve> {
    nodes(most).prop_filter_map("a spline through the nodes", |nodes| {
        BSpline::through(&SplineThrough { nodes, handles: Vec::new(), closure: Closure::Open }).ok().map(Curve::Spline)
    })
}

/// A curve of any kind; a spline of at most 12 nodes.
pub(crate) fn curve() -> impl Strategy<Value = Curve> {
    prop_oneof![3 => line(), 3 => round(), 2 => oval(), 2 => spline(12)]
}

/// Which way a closed contour runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Way {
    /// Counter-clockwise.
    Left,
    /// Clockwise.
    Right,
}

fn way() -> impl Strategy<Value = Way> {
    prop_oneof![Just(Way::Left), Just(Way::Right)]
}

/// A closed contour and the area it encloses, worked out apart from the contour.
#[derive(Clone, Debug)]
pub(crate) struct Shape {
    /// The contour, its edges tagged by their place.
    pub(crate) contour: Contour<u32>,
    /// The area enclosed, positive, by its own formula.
    pub(crate) area: f64,
    /// A point inside.
    pub(crate) inside: Point2,
}

/// A star polygon: 3 to 12 corners at increasing angles about a centre, each at its own distance, so the polygon is
/// simple and holds its centre; either way round.
pub(crate) fn star() -> impl Strategy<Value = Shape> {
    (point(), size(), proptest::collection::vec(0.3..1.0_f64, 3..=12), angle(), way()).prop_map(|s| {
        let n = s.2.len();
        let corners: Vec<Point2> =
            s.2.iter()
                .enumerate()
                .map(|corner| {
                    let turn = s.3 + TAU * f64::from(u32::try_from(corner.0).unwrap_or(0)) / f64::from(count(n));
                    s.0 + Vec2::at_heading(Angle::radians(turn)) * (s.1 * corner.1)
                })
                .collect();
        let area = qymcad_math::ring_area(&corners).abs();
        polygon(&corners, s.4, area, s.0)
    })
}

/// An axis-aligned rectangle, either way round.
pub(crate) fn rectangle() -> impl Strategy<Value = Shape> {
    (point(), size(), size(), way()).prop_map(|r| {
        let c = r.0;
        let corners = vec![c, c + Vec2 { x: r.1, y: 0.0 }, c + Vec2 { x: r.1, y: r.2 }, c + Vec2 { x: 0.0, y: r.2 }];
        polygon(&corners, r.3, r.1 * r.2, c + Vec2 { x: r.1 / 2.0, y: r.2 / 2.0 })
    })
}

/// A whole circle.
pub(crate) fn disc() -> impl Strategy<Value = Shape> {
    (point(), size()).prop_map(|d| {
        let curve = Curve::Round(Arc2 { centre: d.0, radius: d.1, start: Angle::ZERO, sweep: Sweep::Whole });
        let contour = Contour::new(vec![TaggedEdge { curve, tag: 0 }]).expect("a disc");
        Shape { contour, area: PI * d.1 * d.1, inside: d.0 }
    })
}

/// A slot: two straight sides joined by two half circles, turned any way, either way round.
pub(crate) fn slot() -> impl Strategy<Value = Shape> {
    (point(), size(), size(), angle(), way()).prop_map(|s| {
        let (centre, length, radius, turn) = (s.0, s.1, s.2, s.3);
        let along = Vec2::at_heading(Angle::radians(turn));
        let across = along.left();
        let half = along * (length / 2.0);
        let a = centre - half - across * radius;
        let b = centre + half - across * radius;
        let c = centre + half + across * radius;
        let d = centre - half + across * radius;
        let start = turn - PI / 2.0;
        let edges = vec![
            Curve::Line(Segment2 { from: a, to: b }),
            Curve::Round(Arc2 {
                centre: centre + half,
                radius,
                start: Angle::radians(start),
                sweep: Sweep::Part(Angle::radians(PI)),
            }),
            Curve::Line(Segment2 { from: c, to: d }),
            Curve::Round(Arc2 {
                centre: centre - half,
                radius,
                start: Angle::radians(start + PI),
                sweep: Sweep::Part(Angle::radians(PI)),
            }),
        ];
        let area = PI * radius * radius + 2.0 * radius * length;
        shape(edges, s.4, area, centre)
    })
}

/// A closed region of any of the kinds above.
pub(crate) fn region() -> impl Strategy<Value = Shape> {
    prop_oneof![star(), rectangle(), disc(), slot()]
}

/// The count `n` as a number of the turn's divisions.
fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// The closed polygon through `corners` (given counter-clockwise), run the way asked.
fn polygon(corners: &[Point2], way: Way, area: f64, inside: Point2) -> Shape {
    let n = corners.len();
    let edges = (0..n).map(|k| Curve::Line(Segment2 { from: corners[k], to: corners[(k + 1) % n] })).collect();
    shape(edges, way, area, inside)
}

/// The closed contour of `edges` (given counter-clockwise), run the way asked, each tagged by its place.
fn shape(edges: Vec<Curve>, way: Way, area: f64, inside: Point2) -> Shape {
    let curves: Vec<Curve> = match way {
        Way::Left => edges,
        Way::Right => edges.iter().rev().map(Curve::reversed).collect(),
    };
    let tagged = curves.into_iter().zip(0_u32..).map(|e| TaggedEdge { curve: e.0, tag: e.1 }).collect();
    Shape { contour: Contour::new(tagged).expect("a closed shape"), area, inside }
}

/// The distance from `p` to the nearest place of any of `curves`.
pub(crate) fn distance_to(curves: &[Curve], p: Point2) -> f64 {
    curves.iter().map(|c| c.nearest(p).point.distance(p)).fold(f64::INFINITY, f64::min)
}

/// `n` places evenly along a curve's parameter, both ends included.
pub(crate) fn places(curve: &Curve, n: u32) -> Vec<f64> {
    let range = curve.range();
    (0..=n).map(|k| range.from + (range.to - range.from) * f64::from(k) / f64::from(n)).collect()
}
