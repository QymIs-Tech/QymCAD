//! The nearest place of a curve to any point, near or far, against a dense brute-force search: never farther than the
//! best of twenty thousand even places, and the point it names is the curve's point at its parameter; a point of the
//! curve itself, or a hair off it, is found on the curve beside itself. Splines run up to 40 nodes
//! with tight bends and spans of any length.

use core::f64::consts::FRAC_PI_4;

use proptest::prelude::{Just, Strategy, prop_assert, prop_oneof, proptest};
use qymcad_curve2::{BSpline, CubicBezier, Curve};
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
