//! The bulge door of a contour (`Contour::of_bulges`, `Contour::bulges`), the offset of a chain with its line joints
//! rounded (`Contour::offset_joined`), and a boolean answered as laid (`boolean2::apply_as_laid`): the forms the free
//! contours and the copies of a sketch take.

use qymcad_curve2::boolean2::{Op, Operands, apply, apply_as_laid};
use qymcad_curve2::{Bulge, Closure, Contour, Curve, LineJoints, Offset, OffsetSide, Sweep};
use qymcad_math::{Length, Point2};

#[macro_use]
#[expect(dead_code, reason = "each probe of the curves takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
use kit::left;

fn at([x, y]: [f64; 2]) -> Point2 {
    Point2 { x, y }
}

fn line(xy: [f64; 2]) -> Bulge {
    Bulge { at: at(xy), bulge: 0.0 }
}

/// A slot of 20 mm by 2 x 5 mm: two lines and two half turns.
fn slot() -> Vec<Bulge> {
    vec![
        line([0.0, 0.0]),
        Bulge { at: at([20.0, 0.0]), bulge: 1.0 },
        line([20.0, 10.0]),
        Bulge { at: at([0.0, 10.0]), bulge: 1.0 },
    ]
}

/// A tongue: a line, an arc of 270 deg back to the line's start.
fn tongue() -> Vec<Bulge> {
    // the arc from (10, 0) to (0, 0) of 270 deg counter-clockwise about (5, 5)
    let bulge = (3.0 * core::f64::consts::PI / 8.0).tan();
    vec![line([0.0, 0.0]), Bulge { at: at([10.0, 0.0]), bulge }]
}

#[test]
fn a_bulge_polyline_comes_back_as_it_went_in() {
    for (verts, closure) in [(slot(), Closure::Closed), (tongue(), Closure::Closed)] {
        let chain = Contour::of_bulges(&verts, closure).expect("a contour");
        let back = chain.bulges();
        assert_eq!(back.len(), verts.len(), "{back:?}");
        for (one, other) in verts.iter().zip(&back) {
            assert!(
                one.at.distance(other.at) < 1e-12 && (one.bulge - other.bulge).abs() < 1e-12,
                "{one:?} -> {other:?}"
            );
        }
    }
    let open = vec![line([0.0, 0.0]), line([10.0, 0.0]), line([10.0, 10.0])];
    let back = Contour::of_bulges(&open, Closure::Open).expect("a chain").bulges();
    assert_eq!(back.len(), 3, "an open chain ends with a vertex at its end: {back:?}");
}

#[test]
fn an_open_chain_whose_ends_meet_stays_open() {
    let open = vec![line([0.0, 0.0]), line([10.0, 0.0]), line([10.0, 10.0]), line([0.0, 0.0])];
    let chain = Contour::of_bulges(&open, Closure::Open).expect("a chain");
    assert_eq!(chain.closure(), Closure::Open);
    assert_eq!(chain.bulges().len(), 4);
}

#[test]
fn an_arc_past_a_half_turn_is_offset_as_one_arc() {
    let chain = Contour::of_bulges(&tongue(), Closure::Closed).expect("a contour");
    for distance in [1.0, -1.0] {
        let out = chain.offset(left(distance)).expect("an offset");
        let arcs: Vec<f64> = out
            .iter()
            .flat_map(Contour::edges)
            .filter_map(|e| match e.curve {
                Curve::Round(a) => match a.sweep {
                    Sweep::Part(s) => Some(s.to_degrees()),
                    Sweep::Whole => None,
                },
                Curve::Line(_) | Curve::Oval(_) | Curve::Spline(_) => None,
            })
            .filter(|s| s.abs() > 200.0)
            .collect();
        assert_eq!(arcs.len(), 1, "the arc of 270 deg comes back as one arc at {distance}: {out:?}");
    }
}

#[test]
fn the_line_joints_of_a_rounded_offset_are_arcs_about_the_corners() {
    let square = vec![line([0.0, 0.0]), line([10.0, 0.0]), line([10.0, 10.0]), line([0.0, 10.0])];
    let chain = Contour::of_bulges(&square, Closure::Closed).expect("a contour");
    // the square runs counter-clockwise: its outside is on its right
    let outward = Offset { distance: Length::mm(2.0), side: OffsetSide::Right };
    let sharp = chain.offset(outward).expect("an offset");
    let round = chain.offset_joined(outward, LineJoints::Rounded).expect("an offset");
    let count =
        |c: &[Contour<usize>]| c.iter().flat_map(Contour::edges).filter(|e| matches!(e.curve, Curve::Round(_))).count();
    assert_eq!(count(&sharp), 0);
    assert_eq!(count(&round), 4);
    let area: f64 = round.iter().map(|c| c.signed_area().abs()).sum();
    let want = 14.0 * 14.0 - 16.0 + 4.0 * core::f64::consts::PI;
    assert!((area - want).abs() < 1e-9, "{area} against {want}");
}

#[test]
fn a_boolean_as_laid_keeps_the_way_the_backend_laid_its_loops() {
    let square = |[x, y]: [f64; 2]| {
        let verts = [line([x, y]), line([x + 10.0, y]), line([x + 10.0, y + 10.0]), line([x, y + 10.0])];
        Contour::of_bulges(&verts, Closure::Closed).expect("a square")
    };
    let (first, second) = (square([0.0, 0.0]), square([5.0, 5.0]));
    let operands = Operands { first: std::slice::from_ref(&first), second: std::slice::from_ref(&second) };
    let turned = apply(operands, Op::Subtract);
    let laid = apply_as_laid(operands, Op::Subtract);
    assert_eq!(turned.len(), 1);
    assert_eq!(laid.len(), 1);
    assert!(turned[0].signed_area() > 0.0);
    assert!((laid[0].signed_area().abs() - 75.0).abs() < 1e-9);
    // the backend lays the answer of two counter-clockwise squares clockwise, as the released program kept it
    assert!(laid[0].signed_area() < 0.0, "{laid:?}");
}
