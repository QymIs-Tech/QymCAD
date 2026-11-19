//! A loop of a text traced for a height of 1 mm at its own origin, written where the text stands: every kind of curve
//! scaled by the height, turned by the turn and moved to the start, and a piece of no length left out.

use qymcad_curve2::text::{TextPlace, placed_loop};
use qymcad_curve2::{Arc2, BSpline, CubicBezier, Curve, EllipseArc2, Segment2, Sweep};
use qymcad_math::{Angle, Length, Point2, Vec2};

/// A curve of the traced loop and the ends it must have once written.
struct Row {
    name: &'static str,
    traced: Curve,
    start: Point2,
    end: Point2,
}

/// How far apart two points may stand and still be one: a nanometre.
const SAME: f64 = 1e-6;

#[test]
fn a_loop_traced_at_one_millimetre_is_scaled_turned_and_moved_where_the_text_stands() {
    // Height 10, turned a quarter turn, written at (5, 5): a traced (x, y) lands at (5 - 10 y, 5 + 10 x).
    let place = TextPlace { height: Length::mm(10.0), turn: Angle::degrees(90.0), at: Point2 { x: 5.0, y: 5.0 } };
    let rows = vec![
        Row {
            name: "line",
            traced: Curve::Line(Segment2 { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 1.0, y: 0.0 } }),
            start: Point2 { x: 5.0, y: 5.0 },
            end: Point2 { x: 5.0, y: 15.0 },
        },
        Row {
            name: "arc",
            traced: Curve::Round(Arc2 {
                centre: Point2 { x: 0.5, y: 0.0 },
                radius: 0.5,
                start: Angle::ZERO,
                sweep: Sweep::Part(Angle::degrees(180.0)),
            }),
            start: Point2 { x: 5.0, y: 15.0 },
            end: Point2 { x: 5.0, y: 5.0 },
        },
        Row {
            name: "arc of an ellipse",
            traced: Curve::Oval(EllipseArc2 {
                centre: Point2 { x: 0.0, y: 0.0 },
                major: Vec2 { x: 1.0, y: 0.0 },
                minor: Vec2 { x: 0.0, y: 0.5 },
                start: Angle::ZERO,
                sweep: Sweep::Part(Angle::degrees(90.0)),
            }),
            start: Point2 { x: 5.0, y: 15.0 },
            end: Point2 { x: 0.0, y: 5.0 },
        },
        Row {
            name: "spline",
            traced: Curve::Spline(BSpline::bezier(CubicBezier {
                start: Point2 { x: 0.0, y: 0.0 },
                start_pull: Point2 { x: 0.0, y: 1.0 },
                end_pull: Point2 { x: 1.0, y: 1.0 },
                end: Point2 { x: 1.0, y: 0.0 },
            })),
            start: Point2 { x: 5.0, y: 5.0 },
            end: Point2 { x: 5.0, y: 15.0 },
        },
    ];
    let mut failures = Vec::new();
    for row in &rows {
        let written = placed_loop(core::slice::from_ref(&row.traced), place);
        let ends = written.first().and_then(Curve::ends);
        let fine = written.len() == 1
            && ends.is_some_and(|e| e.start.distance(row.start) < SAME && e.end.distance(row.end) < SAME);
        if !fine {
            failures.push(format!("{}: {written:?}", row.name));
        }
    }
    let point = Point2 { x: 0.25, y: 0.25 };
    let nothing = placed_loop(&[Curve::Line(Segment2 { from: point, to: point })], place);
    if !nothing.is_empty() {
        failures.push(format!("a piece of no length is written: {nothing:?}"));
    }
    assert!(failures.is_empty(), "rows that did not hold:\n{}", failures.join("\n"));
}
