//! TWO CURVES ARE ONE WHERE THEIR NUMBERS ARE: [`same_curve`] over every kind of curve and every number of it moved by the
//! least step there is answers what the lists of their numbers ([`curve_bits`]) do.

use qymcad_math::{Angle, Point2, Vec2};

use super::{Alike, curve_bits, same_curve};
use crate::{Arc2, BSpline, CubicBezier, Curve, EllipseArc2, Segment2, Sweep};

/// `value` with its number `at` moved by one step of its bits, where `at` is the one counted.
fn moved(value: f64, count: &mut usize, at: usize) -> f64 {
    let here = *count == at;
    *count += 1;
    if here { value.next_up() } else { value }
}

/// A curve of every kind, its number `at` moved by one step; none moved past the last.
fn curves(at: usize) -> Vec<Curve> {
    let count = &mut 0;
    let mut n = |value: f64| moved(value, count, at);
    let (from, to) = (Point2 { x: n(1.0), y: n(2.0) }, Point2 { x: n(7.0), y: n(3.5) });
    let centre = Point2 { x: n(-1.0), y: n(4.0) };
    let (radius, start) = (n(2.5), Angle::radians(n(0.3)));
    let sweep = Sweep::Part(Angle::radians(n(1.2)));
    let (major, minor) = (Vec2 { x: n(3.0), y: n(0.5) }, Vec2 { x: n(-0.25), y: n(1.5) });
    let pulls = [Point2 { x: n(2.0), y: n(5.0) }, Point2 { x: n(4.0), y: n(-5.0) }];
    let spline = BSpline::bezier(CubicBezier { start: from, start_pull: pulls[0], end_pull: pulls[1], end: to });
    let round = |sweep| Curve::Round(Arc2 { centre, radius, start, sweep });
    let oval = |sweep| Curve::Oval(EllipseArc2 { centre, major, minor, start, sweep });
    vec![
        Curve::Line(Segment2 { from, to }),
        round(sweep),
        round(Sweep::Whole),
        oval(sweep),
        oval(Sweep::Whole),
        Curve::Spline(spline.clone()),
        Curve::Spline(spline.reversed()),
    ]
}

#[test]
fn two_curves_are_one_where_their_numbers_are() {
    /// The numbers [`curves`] are made of.
    const NUMBERS: usize = 17;
    let bits = |curve: &Curve| {
        let mut out = Vec::new();
        curve_bits(curve, &mut out);
        out
    };
    let stood = curves(NUMBERS);
    let mut told = 0;
    for at in 0..=NUMBERS {
        for (i, one) in stood.iter().enumerate() {
            for (j, other) in curves(at).iter().enumerate() {
                let same = bits(one) == bits(other);
                assert_eq!(
                    same_curve(&Alike { one, other }),
                    same,
                    "number {at}, curves {i} and {j}: {one:?}, {other:?}"
                );
                told += usize::from(i == j && !same);
            }
        }
    }
    // the line, the two splines: 4, 8, 8; the arc and the circle: 5, 4; the ellipse of a part and the whole: 8, 7
    assert_eq!(told, 44, "GUARD: every number of every curve told its curve from the one that stood");
}
