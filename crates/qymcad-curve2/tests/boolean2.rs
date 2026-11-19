//! `boolean2::apply` on squares and circles: the area of every answer, the winding of its outer loops and holes, and
//! every edge of an answer lying on the input edge whose tag it carries.

use core::f64::consts::PI;

use qymcad_curve2::boolean2::{Op, Operands, apply};
use qymcad_curve2::{Arc2, Contour, Curve, Segment2, Sweep, TaggedEdge};
use qymcad_math::{Angle, Point2, tol};

#[macro_use]
#[expect(dead_code, reason = "each probe of the curves takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

/// Where an edge came from: the side of the boolean and its place in that contour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Tag {
    side: char,
    edge: u32,
}

/// The lower-left corner and the size of an axis-aligned square.
struct Square {
    corner: Point2,
    size: f64,
}

/// A square, counter-clockwise, its sides tagged 0 to 3 on `side`.
fn square(at: &Square, side: char) -> Contour<Tag> {
    let Square { corner: c, size } = *at;
    let corners = [c, p!(c.x + size, c.y), p!(c.x + size, c.y + size), p!(c.x, c.y + size)];
    let edges = (0..4_u32)
        .zip(corners.iter().zip(corners.iter().cycle().skip(1)))
        .map(|(edge, (from, to))| TaggedEdge {
            curve: Curve::Line(Segment2 { from: *from, to: *to }),
            tag: Tag { side, edge },
        })
        .collect();
    Contour::new(edges).expect("a square")
}

/// A whole circle of radius 5, tagged 0 on `side`.
fn disc(centre: Point2, side: char) -> Contour<Tag> {
    let curve = Curve::Round(Arc2 { centre, radius: 5.0, start: Angle::ZERO, sweep: Sweep::Whole });
    Contour::new(vec![TaggedEdge { curve, tag: Tag { side, edge: 0 } }]).expect("a disc")
}

/// The signed areas of an answer: outer loops positive, holes negative, sorted.
fn areas(answer: &[Contour<Tag>]) -> Vec<f64> {
    let mut all: Vec<f64> = answer.iter().map(Contour::signed_area).collect();
    all.sort_by(f64::total_cmp);
    all
}

/// An answer of a combination and the inputs it came from.
#[derive(Clone, Copy)]
struct Answer<'a> {
    contours: &'a [Contour<Tag>],
    inputs: &'a [Contour<Tag>],
}

/// True when every edge of the answer lies on the input edge its tag names, read at five places.
fn traced(answer: Answer<'_>) -> bool {
    let Answer { contours: answer, inputs } = answer;
    answer.iter().flat_map(Contour::edges).all(|edge| {
        let Some(source) = inputs.iter().flat_map(Contour::edges).find(|e| e.tag == edge.tag) else { return false };
        let range = edge.curve.range();
        (0..=4).all(|k| {
            let q = edge.curve.at(range.from + f64::from(k) / 4.0 * (range.to - range.from));
            source.curve.nearest(q).point.distance(q) <= tol::WELD.mm
        })
    })
}

struct Case {
    name: &'static str,
    op: Op,
    a: Vec<Contour<Tag>>,
    b: Vec<Contour<Tag>>,
    areas: Vec<f64>,
}

fn lens() -> f64 {
    // Two circles of radius 5 with centres 6 apart overlap in a lens of 2 r^2 acos(d / 2r) - (d / 2) sqrt(4 r^2 - d^2).
    50.0 * (0.6_f64).acos() - 3.0 * 64.0_f64.sqrt()
}

fn cases() -> Vec<Case> {
    let low = || vec![square(&Square { corner: p!(0.0, 0.0), size: 10.0 }, 'a')];
    let high = || vec![square(&Square { corner: p!(5.0, 5.0), size: 10.0 }, 'b')];
    let left_disc = || vec![disc(p!(0.0, 0.0), 'a')];
    let right_disc = || vec![disc(p!(6.0, 0.0), 'b')];
    let inner = || vec![square(&Square { corner: p!(4.0, 4.0), size: 2.0 }, 'b')];
    let circle = 25.0 * PI;
    vec![
        Case { name: "square minus square", op: Op::Subtract, a: low(), b: high(), areas: vec![75.0] },
        Case { name: "square or square", op: Op::Union, a: low(), b: high(), areas: vec![175.0] },
        Case { name: "square and square", op: Op::Intersect, a: low(), b: high(), areas: vec![25.0] },
        Case { name: "square xor square", op: Op::Exclusive, a: low(), b: high(), areas: vec![75.0, 75.0] },
        Case { name: "square with a hole cut", op: Op::Subtract, a: low(), b: inner(), areas: vec![-4.0, 100.0] },
        Case { name: "disc and disc", op: Op::Intersect, a: left_disc(), b: right_disc(), areas: vec![lens()] },
        Case {
            name: "disc or disc",
            op: Op::Union,
            a: left_disc(),
            b: right_disc(),
            areas: vec![2.0 * circle - lens()],
        },
        Case {
            name: "disc minus disc",
            op: Op::Subtract,
            a: left_disc(),
            b: right_disc(),
            areas: vec![circle - lens()],
        },
    ]
}

#[test]
fn every_boolean_case_has_the_areas_and_the_tags_the_table_says() {
    let mut failures = Vec::new();
    for case in cases() {
        let answer = apply(Operands { first: &case.a, second: &case.b }, case.op);
        let got = areas(&answer);
        let same = got.len() == case.areas.len()
            && got.iter().zip(&case.areas).all(|(g, w)| (g - w).abs() <= tol::WELD.mm * (1.0 + w.abs()));
        let inputs: Vec<Contour<Tag>> = case.a.iter().chain(&case.b).cloned().collect();
        if !same || !traced(Answer { contours: &answer, inputs: &inputs }) {
            failures.push(format!(
                "{}: areas {got:?}, traced {}",
                case.name,
                traced(Answer { contours: &answer, inputs: &inputs })
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_answer_of_two_discs_is_made_of_their_own_arcs() {
    let answer =
        apply(Operands { first: &[disc(p!(0.0, 0.0), 'a')], second: &[disc(p!(6.0, 0.0), 'b')] }, Op::Intersect);
    let [lens] = answer.as_slice() else { panic!("one lens, got {answer:?}") };
    for edge in lens.edges() {
        match &edge.curve {
            Curve::Round(arc) => assert!((arc.radius - 5.0).abs() <= tol::SAME_POINT.mm, "radius {}", arc.radius),
            other @ (Curve::Line(_) | Curve::Oval(_) | Curve::Spline(_)) => panic!("a lens edge is {other:?}"),
        }
    }
    let sides: Vec<char> = lens.edges().iter().map(|e| e.tag.side).collect();
    assert!(sides.contains(&'a') && sides.contains(&'b'), "{sides:?}");
}

#[test]
fn an_open_contour_takes_no_part_in_a_boolean() {
    let open = Contour::new(vec![TaggedEdge {
        curve: Curve::Line(Segment2 { from: p!(0.0, 0.0), to: p!(10.0, 10.0) }),
        tag: Tag { side: 'b', edge: 0 },
    }])
    .expect("a line");
    let answer = apply(
        Operands { first: &[square(&Square { corner: p!(0.0, 0.0), size: 10.0 }, 'a')], second: &[open] },
        Op::Subtract,
    );
    assert_eq!(areas(&answer).len(), 1);
    assert!((areas(&answer)[0] - 100.0).abs() <= tol::WELD.mm);
}
