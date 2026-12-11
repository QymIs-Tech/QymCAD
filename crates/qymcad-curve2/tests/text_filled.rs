//! THE LOOPS OF A GLYPH ARE FILLED AS THE FONT FILLS THEM: strokes laid one over the other (a variable font keeps the
//! bars of a "+" and the strokes of a "1" apart) come back as one loop, and a counter cut where no other stroke covers
//! it. Over any strokes and counters drawn: no two loops of the answer cross, and the area it covers is the area the
//! non-zero rule fills, counted on a grid. The font the program carries is laid exactly: its round letters by spans of
//! B-splines, every loop closed, no two loops of a label crossing.

use proptest::prelude::*;
use qymcad_curve2::text::{TextSpec, label, nonzero_filled};
use qymcad_curve2::{Closure, Contour, Curve, Segment2, TaggedEdge};
use qymcad_math::{Length, Point2};

#[path = "common/font.rs"]
mod font;
use font::font;

/// A rectangle of a glyph: its corners and the way it runs, as a font lays a stroke (clockwise, TrueType) or a counter.
#[derive(Clone, Copy, Debug)]
struct Drawn {
    low: Point2,
    high: Point2,
    stroke: Stroke,
}

/// Whether a rectangle is a stroke or a counter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stroke {
    Stroke,
    Counter,
}

impl Drawn {
    /// The loop of the rectangle, clockwise for a stroke and counter-clockwise for a counter.
    fn contour(self) -> Contour<()> {
        let Drawn { low, high, stroke } = self;
        let mut corners = [low, Point2 { x: low.x, y: high.y }, high, Point2 { x: high.x, y: low.y }];
        if stroke == Stroke::Counter {
            corners.reverse();
        }
        let edges = (0..corners.len())
            .map(|at| {
                let from = corners[at];
                let to = corners[(at + 1) % corners.len()];
                TaggedEdge { curve: Curve::Line(Segment2 { from, to }), tag: () }
            })
            .collect();
        Contour::new(edges).expect("a rectangle is a loop")
    }

    /// How the rectangle winds about `p`: -1 inside a stroke, +1 inside a counter, 0 outside.
    fn winding(self, p: Point2) -> i32 {
        let inside = p.x > self.low.x && p.x < self.high.x && p.y > self.low.y && p.y < self.high.y;
        match (inside, self.stroke) {
            (false, _) => 0,
            (true, Stroke::Stroke) => -1,
            (true, Stroke::Counter) => 1,
        }
    }
}

/// A rectangle on the grid of whole units in 0..100, at least 4 a side.
fn rectangle(stroke: Stroke) -> impl Strategy<Value = Drawn> {
    (0u8..90, 0u8..90, 4u8..60, 4u8..60).prop_map(move |(x, y, w, h)| {
        let low = Point2 { x: f64::from(x), y: f64::from(y) };
        let high = Point2 { x: f64::from(x) + f64::from(w), y: f64::from(y) + f64::from(h) };
        Drawn { low, high, stroke }
    })
}

/// A glyph: strokes, and counters each inside the first stroke.
fn glyph() -> impl Strategy<Value = Vec<Drawn>> {
    (prop::collection::vec(rectangle(Stroke::Stroke), 1..5), prop::collection::vec((1u8..40, 1u8..40), 0..2)).prop_map(
        |(mut strokes, holes)| {
            let first = strokes[0];
            for (a, b) in holes {
                let span = |low: f64, high: f64, k: u8| low + (high - low) * f64::from(k) / 100.0;
                let low = Point2 { x: span(first.low.x, first.high.x, a), y: span(first.low.y, first.high.y, b) };
                let high =
                    Point2 { x: span(first.low.x, first.high.x, a + 50), y: span(first.low.y, first.high.y, b + 50) };
                strokes.push(Drawn { low, high, stroke: Stroke::Counter });
            }
            strokes
        },
    )
}

/// The area the non-zero rule fills over `drawn`, counted at the middles of the cells of a grid of quarter units.
fn nonzero_area(drawn: &[Drawn]) -> f64 {
    let mut cells = 0_u32;
    for i in 0..600_u32 {
        for j in 0..600_u32 {
            let p = Point2 { x: (f64::from(i) + 0.5) / 4.0, y: (f64::from(j) + 0.5) / 4.0 };
            if drawn.iter().map(|one| one.winding(p)).sum::<i32>() != 0 {
                cells += 1;
            }
        }
    }
    f64::from(cells) / 16.0
}

/// Two loops of an answer.
#[derive(Clone, Copy)]
struct Two<'a> {
    one: &'a Contour<()>,
    other: &'a Contour<()>,
}

/// Whether two loops cross: neither holds the other whole and some corner of either lies inside both.
fn cross(two: Two<'_>) -> bool {
    let Two { one, other } = two;
    let apart = !one
        .edges()
        .iter()
        .chain(other.edges())
        .any(|edge| edge.curve.ends().is_some_and(|ends| one.contains(ends.start) && other.contains(ends.start)));
    !(one.holds_whole(other) || other.holds_whole(one) || apart)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]
    #[test]
    fn strokes_over_strokes_are_one_loop_and_the_area_is_what_the_font_fills(drawn in glyph()) {
        let loops: Vec<Contour<()>> = drawn.iter().map(|one| one.contour()).collect();
        let filled = nonzero_filled(&loops);
        let area: f64 = filled.iter().map(Contour::signed_area).sum();
        let wanted = nonzero_area(&drawn);
        prop_assert!((area - wanted).abs() <= 0.02 * wanted + 1.0, "filled {area}, the rule fills {wanted}: {drawn:?}");
        for (at, a) in filled.iter().enumerate() {
            for b in &filled[at + 1..] {
                prop_assert!(!cross(Two { one: a, other: b }), "two loops of the answer cross: {drawn:?}");
            }
        }
    }
}

#[test]
fn the_font_the_program_carries_is_laid_exactly_and_no_two_loops_of_a_label_cross() {
    let font = font();
    let text = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+-&@%АБВГДЖЗЮЯ";
    let spec = TextSpec { font: &font, face: 0, text, height: Length::mm(10.0), origin: Point2::ORIGIN };
    let loops = label(&spec).expect("the font writes the text");
    let mut faults = Vec::new();
    let mut contours: Vec<Contour<()>> = Vec::new();
    for lp in &loops {
        let edges = lp.curves.iter().map(|curve| TaggedEdge { curve: curve.clone(), tag: () }).collect();
        match Contour::new(edges) {
            Ok(contour) if contour.closure() == Closure::Closed => contours.push(contour),
            Ok(_) | Err(_) => faults.push(format!("character {}: a loop that does not close", lp.character)),
        }
    }
    let round = loops.iter().flat_map(|lp| &lp.curves).filter(|curve| matches!(curve, Curve::Spline(_))).count();
    if round == 0 {
        faults.push("no round letter is laid by a spline".to_owned());
    }
    for (at, a) in contours.iter().enumerate() {
        for b in &contours[at + 1..] {
            if cross(Two { one: a, other: b }) {
                faults.push(format!("two loops cross near {:?}", a.bounds()));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
