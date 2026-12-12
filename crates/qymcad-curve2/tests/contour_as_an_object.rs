//! A contour edited as an object: a square of 10 moved by (5, 3) has its box at (5, 3) .. (15, 13); scaled twice
//! about its centre it is 20 by 20 about the same centre, 400 mm^2; turned 37 deg about its centre it keeps its area;
//! mirrored about its own middle line it keeps its area, about the axis x = 0 its corner (2, 0) goes to (-2, 0).
//!
//! The probe `dogbone_overcuts_point_outward` has no door to call here; `mesh_volume_matches_exact_solids` is no plane
//! geometry.

use qymcad_curve2::{Contour, Curve, Map2, Segment2, TaggedEdge};
use qymcad_math::{Angle, Point2, Span2, Vec2};

#[macro_use]
#[expect(dead_code, reason = "each probe of the curves takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
use kit::corners;

/// The rectangle from the origin to `far`, counter-clockwise.
fn rect(far: Point2) -> Contour<u32> {
    let c = [p!(0.0, 0.0), p!(far.x, 0.0), far, p!(0.0, far.y)];
    let side = |k: usize| Curve::Line(Segment2 { from: c[k], to: c[(k + 1) % 4] });
    Contour::new((0..4_u32).zip(0..4_usize).map(|(tag, k)| TaggedEdge { curve: side(k), tag }).collect())
        .expect("a rectangle")
}

#[test]
fn translate_moves_the_box() {
    let moved = rect(p!(10.0, 10.0)).transformed(Map2::shift(Vec2 { x: 5.0, y: 3.0 }));
    let Span2 { min: low, max: high } = corners(moved.bounds());
    assert!(low.distance(p!(5.0, 3.0)) < 1e-9 && high.distance(p!(15.0, 13.0)) < 1e-9, "{low:?} .. {high:?}");
}

#[test]
fn scale_about_the_centre_doubles_the_size() {
    let square = rect(p!(10.0, 10.0));
    let edges = square
        .edges()
        .iter()
        .map(|e| TaggedEdge { curve: e.curve.scaled(p!(5.0, 5.0), 2.0).expect("a line scales"), tag: e.tag })
        .collect();
    let doubled = Contour::new(edges).expect("the scaled sides still meet");
    let Span2 { min: low, max: high } = corners(doubled.bounds());
    assert!(low.distance(p!(-5.0, -5.0)) < 1e-9 && high.distance(p!(15.0, 15.0)) < 1e-9, "20 x 20 about the centre");
    assert!((doubled.signed_area() - 400.0).abs() < 1e-6, "{}", doubled.signed_area());
}

#[test]
fn rotate_preserves_the_area() {
    let square = rect(p!(10.0, 10.0));
    let turned = square.transformed(Map2::turn(p!(5.0, 5.0), Angle::degrees(37.0)));
    assert!((turned.signed_area() - square.signed_area()).abs() < 1e-6, "a turn changed the area");
}

#[test]
fn mirror_flips_and_preserves_the_area() {
    let square = rect(p!(10.0, 10.0));
    let middle = Map2::mirror(Segment2 { from: p!(5.0, 0.0), to: p!(5.0, 1.0) }).expect("the upright x = 5");
    let flipped = square.transformed(middle);
    assert!((flipped.signed_area().abs() - square.signed_area()).abs() < 1e-6, "a mirror changed the area");
    let axis = Map2::mirror(Segment2 { from: p!(0.0, 0.0), to: p!(0.0, 1.0) }).expect("the upright x = 0");
    let small = rect(p!(2.0, 3.0)).transformed(axis);
    let ends = small.edges().iter().filter_map(|e| e.curve.ends()).collect::<Vec<_>>();
    assert!(ends.iter().any(|e| (e.start.x + 2.0).abs() < 1e-9), "x was not mirrored to -2: {ends:?}");
}

proptest::proptest! {
    /// THE AREA OF A LOOP OF A SPLINE IS EXACT: an arch of a parabola - a quadratic Bezier raised to its cubic, one span
    /// of a spline - closed by its chord holds two thirds of its width times its height, wherever it stands and however
    /// big, within the rounding of the cross products of its points (a part in a million million of their size times the
    /// size of the arch); chords laid along the arch at the least sag lose a part in sixty of a small arch.
    #[test]
    fn a_loop_of_a_spline_holds_its_exact_area(
        width in 0.01_f64..2000.0,
        height in 0.01_f64..2000.0,
        x in -5000.0_f64..5000.0,
        y in -5000.0_f64..5000.0,
    ) {
        let start = Point2 { x, y };
        let end = Point2 { x: x + width, y };
        // the pull of a quadratic Bezier stands at twice the height of the arch over its chord
        let pull = Point2 { x: x + 0.5 * width, y: y + 2.0 * height };
        let arch = qymcad_curve2::BSpline::bezier(qymcad_curve2::CubicBezier::raised(qymcad_curve2::QuadraticBezier {
            start,
            pull,
            end,
        }));
        let edges = vec![
            TaggedEdge { curve: Curve::Spline(arch), tag: 0_u32 },
            TaggedEdge { curve: Curve::Line(Segment2 { from: end, to: start }), tag: 0_u32 },
        ];
        let arch = Contour::new(edges).expect("a closed loop");
        let wanted = 2.0 / 3.0 * width * height;
        let got = arch.signed_area().abs();
        let rounding = 1e-12 * (x.abs() + y.abs() + width + height) * (width + height) + 1e-12 * wanted;
        proptest::prop_assert!((got - wanted).abs() <= rounding, "{got} for {wanted}, within {rounding}");
    }
}
