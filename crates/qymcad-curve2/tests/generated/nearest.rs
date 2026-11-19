//! The nearest place of a curve to any point, near or far, against a dense brute-force search: never farther than the
//! best of twenty thousand even places, and the point it names is the curve's point at its parameter; a point of the
//! curve itself is found on the curve. Splines run up to 40 nodes with tight bends and spans of any length.

use proptest::prelude::{prop_assert, prop_oneof, proptest};
use qymcad_math::Point2;

use crate::strategies::{config, curve, places, point, spline};
use qymcad_math::tol;

/// The even places of the brute-force search.
const LOOKS: u32 = 20_000;

/// How much farther than the brute force the answer may stand, as a share of the curve's size: the brute force
/// stands on its own even places, the answer polished between them.
const SLACK: f64 = 1e-9;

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
}
