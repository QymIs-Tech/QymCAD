//! The nearest place of a curve to any point, near or far, against a dense brute-force search: never farther than the
//! best of twenty thousand even places, and the point it names is the curve's point at its parameter; a point of the
//! curve itself, or a hair off it, is found on the curve beside itself. Splines run up to 40 nodes
//! with tight bends and spans of any length.

use core::f64::consts::FRAC_PI_4;

use proptest::prelude::{Just, Strategy, prop_assert, prop_assert_eq, prop_oneof, proptest};
use qymcad_curve2::{
    Arc2, BSpline, Closure, Contour, CubicBezier, Curve, EllipseArc2, Segment2, SplineThrough, Sweep, TaggedEdge,
};
use qymcad_math::{Angle, Point2, Vec2};

use crate::strategies::{config, curve, places, point, spline};
use qymcad_math::tol;

/// The even places of the brute-force search.
const LOOKS: u32 = 20_000;

/// How much farther than the brute force the answer may stand, as a share of the curve's size: the brute force
/// stands on its own even places, the answer polished between them.
const SLACK: f64 = 1e-9;

/// One cubic Bezier through four points anywhere: its even places stand wider and wider apart toward an end.
fn bezier() -> impl Strategy<Value = Curve> {
    (point(), point(), point(), point())
        .prop_filter("a Bezier of some length", |(start, _, _, end)| start.distance(*end) > 0.1)
        .prop_map(|(start, start_pull, end_pull, end)| {
            Curve::Spline(BSpline::bezier(CubicBezier { start, start_pull, end_pull, end }))
        })
}

proptest! {
    #![proptest_config(config(96))]

    #[test]
    fn the_nearest_place_is_never_farther_than_a_dense_search_finds(
        c in prop_oneof![3 => curve(), 1 => spline(40)], p in point(),
    ) {
        let at = c.nearest(p);
        let scale = 1.0_f64.max(c.length()).max(p.to_vec().length());
        prop_assert!(c.at(at.t).distance(at.point) <= 1e-9 * scale, "the point is the curve's at its parameter");
        let best = places(&c, LOOKS).into_iter().map(|t| c.at(t).distance(p)).fold(f64::INFINITY, f64::min);
        let got = at.point.distance(p);
        prop_assert!(got <= best + SLACK * scale, "nearest {got} against the search's {best} for {p:?}");
        let far = Point2 { x: p.x * 1e3, y: p.y * 1e3 };
        let far_at = c.nearest(far);
        let far_best = places(&c, LOOKS).into_iter().map(|t| c.at(t).distance(far)).fold(f64::INFINITY, f64::min);
        prop_assert!(far_at.point.distance(far) <= far_best + SLACK * scale * 1e3, "a far point too");
    }

    #[test]
    fn a_point_of_the_curve_is_found_on_the_curve(
        c in prop_oneof![3 => curve(), 1 => spline(40)], share in 0.0..=1.0_f64,
    ) {
        let range = c.range();
        let p = c.at(range.from + (range.to - range.from) * share);
        let scale = 1.0_f64.max(c.length()).max(p.to_vec().length());
        let off = c.nearest(p).point.distance(p);
        prop_assert!(off <= tol::SAME_POINT.mm * scale, "a point of the curve answered {off} off");
    }

    /// A place of a curve nudged by a hair - read back from a file of twelve digits - is found beside itself, the ends
    /// of the curve first: past an end the longest stretch holds it alone.
    #[test]
    fn a_point_a_hair_off_the_curve_is_found_beside_itself(
        c in prop_oneof![1 => curve(), 3 => bezier()], share in prop_oneof![Just(0.0), Just(1.0), 0.0..=1.0_f64],
    ) {
        let range = c.range();
        let p = c.at(range.from + (range.to - range.from) * share);
        let scale = 1.0_f64.max(c.length()).max(p.to_vec().length());
        // along the way out of the curve at its end, where the bound of its longest stretch is met exactly, and round
        let ahead = p - c.at(range.from + (range.to - range.from) * (share - 1.0 / 64.0).abs());
        for size in [1e-14, 1e-13, 3e-13, 1e-12, 1e-10] {
            for turn in 0..8_u32 {
                let way = Angle::radians(ahead.heading().to_radians() + FRAC_PI_4 * f64::from(turn));
                let hair = Vec2::at_heading(way) * size;
                let off = c.nearest(p + hair).point.distance(p + hair);
                prop_assert!(off <= tol::SAME_POINT.mm * scale, "{size} off the curve, answered {off} off");
            }
        }
    }
}

/// What an edge of a chain is.
#[derive(Clone, Copy, Debug)]
enum Kind {
    Line,
    HalfRound,
    HalfOval,
    Spline,
}

/// An edge of `kind` from `from` to `to`, bowed aside by a share of its length where it is bowed.
fn edge(kind: Kind, ends: Segment2) -> Curve {
    let Segment2 { from, to } = ends;
    let half = (to - from) * 0.5;
    let centre = from + half;
    let turned = Sweep::Part(Angle::degrees(180.0));
    match kind {
        Kind::Line => Curve::Line(ends),
        Kind::HalfRound => {
            Curve::Round(Arc2 { centre, radius: half.length(), start: (half * -1.0).heading(), sweep: turned })
        }
        Kind::HalfOval => Curve::Oval(EllipseArc2 {
            centre,
            major: half * -1.0,
            minor: half.left() * -1.7,
            start: Angle::ZERO,
            sweep: turned,
        }),
        Kind::Spline => {
            let nodes = vec![from, centre + half.left() * 0.9, centre + half * 0.4 - half.left() * 0.6, to];
            let through = SplineThrough { nodes, handles: Vec::new(), closure: Closure::Open };
            Curve::Spline(BSpline::through(&through).expect("a spline through four points apart"))
        }
    }
}

/// A chain of 70 to 160 edges of every kind, each a step from the one before: more than a contour goes through one by
/// one when it is asked how far a place stands.
fn chain() -> impl Strategy<Value = Contour<u32>> {
    let kind = prop_oneof![Just(Kind::Line), Just(Kind::HalfRound), Just(Kind::HalfOval), Just(Kind::Spline)];
    proptest::collection::vec((kind, -1.2..1.2_f64, 0.5..12.0_f64), 70..160).prop_map(|steps| {
        let mut from = Point2::ORIGIN;
        let mut heading = 0.0;
        let mut edges = Vec::new();
        for (tag, step) in (0..).zip(steps) {
            heading += step.1;
            let to = from + Vec2::at_heading(Angle::radians(heading)) * step.2;
            edges.push(TaggedEdge { curve: edge(step.0, Segment2 { from, to }), tag });
            from = to;
        }
        Contour::new(edges).expect("each edge begins where the one before it ends")
    })
}

proptest! {
    #![proptest_config(config(48))]

    /// How far a place stands from a contour of many edges is how far it stands from the nearest of them, each asked.
    #[test]
    fn a_contour_of_many_edges_stands_as_far_as_the_nearest_of_them(
        chain in chain(),
        spots in proptest::collection::vec((0.0..1.0_f64, -15.0..15.0_f64, -15.0..15.0_f64), 24),
    ) {
        let count = f64::from(u32::try_from(chain.edges().len()).expect("a small count"));
        for spot in spots {
            // about the chain, so the nearest edge is among those beside it and not the one at its end
            let along = qymcad_value::grid_cell(spot.0 * (count - 1.0), qymcad_value::CellSide::UNIT).expect("a place");
            let beside = &chain.edges()[usize::try_from(along).expect("a place")].curve;
            let p = beside.at(beside.range().from) + Vec2 { x: spot.1, y: spot.2 };
            let each = chain.edges().iter().map(|edge| edge.curve.nearest(p).point.distance(p));
            prop_assert_eq!(chain.distance_to(p), each.reduce(f64::min), "from {:?}", p);
        }
    }
}
