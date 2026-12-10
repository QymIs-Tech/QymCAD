//! THE ELLIPSE OF TWO CONJUGATE SEMI-DIAMETERS ([`qymcad_curve2::EllipseArc2::of_conjugate`]) over generated pairs:
//! its major axis is the longer, square to the minor, and every point of the pair at `t` is the point of the ellipse
//! at the eccentric angle `t` moves to - from any pair, whichever of the two is the longer.

use proptest::prelude::{Strategy, prop_assert, proptest};
use qymcad_curve2::{Conjugate, EllipseArc2, Sweep};
use qymcad_math::{Angle, Point2, Vec2};

use crate::strategies::config;

/// A semi-diameter of 0.5 to 50 mm at any heading.
fn semi_diameter() -> impl Strategy<Value = Vec2> {
    (0.5_f64..50.0, 0.0_f64..std::f64::consts::TAU)
        .prop_map(|(length, heading)| Vec2 { x: length * heading.cos(), y: length * heading.sin() })
}

/// How far a point of the ellipse may stand off the point of the pair, mm: rounding of sums of 50 mm terms.
const WITHIN: f64 = 1e-9;

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn the_ellipse_of_two_conjugate_semi_diameters_holds_every_point_of_the_pair_its_longer_axis_first(
        along in semi_diameter(),
        across in semi_diameter(),
        start in 0.0_f64..std::f64::consts::TAU,
        t in 0.0_f64..std::f64::consts::TAU,
    ) {
        let centre = Point2 { x: 3.0, y: -7.0 };
        let pair = Conjugate { centre, along, across };
        // a pair along one line makes no ellipse
        let flat = along.cross(across).abs() <= 1e-9 * along.length() * across.length();
        let Some(oval) = EllipseArc2::of_conjugate(pair, Angle::radians(start), Sweep::Whole) else {
            prop_assert!(flat, "no ellipse of {along:?} and {across:?}");
            return Ok(());
        };
        prop_assert!(oval.major.length() >= oval.minor.length(), "the minor is the longer: {oval:?}");
        let square = oval.major.dot(oval.minor).abs() / (oval.major.length() * oval.minor.length());
        prop_assert!(square < 1e-9, "the axes are not square: {oval:?}");
        let of_pair = centre + along * (start + t).cos() + across * (start + t).sin();
        let s = oval.start.to_radians() + t;
        let of_oval = centre + oval.major * s.cos() + oval.minor * s.sin();
        prop_assert!(of_pair.distance(of_oval) < WITHIN, "at t {t}: {of_pair:?} of the pair, {of_oval:?} of {oval:?}");
    }
}
