//! THE CURVES LYING OVER EACH OTHER: a side of a rectangle drawn against another lies over the side of that one, and
//! the right button lists both so a person can name the one meant. Curves of any kind lie over each other the same
//! way: an ellipse drawn twice, a spline drawn twice, two arcs of one circle sharing a stretch. A line on the same
//! straight with nothing in common, a line only touching at an end, two sides meeting at a corner, a circle or an
//! ellipse of other sizes round the same centre - none of them lies over.
//!
//! The list itself is the menu of the sketch (`qymcad-sketch`, `lying_here`), which takes a curve as lying over the
//! one picked when either lies along the other ([`Curve::lies_along`]); this check holds that question over every
//! pair the released probes drew, each pair asked both ways round.

use qymcad_curve2::{Arc2, BSpline, Closure, Curve, EllipseArc2, Segment2, SplineThrough, Sweep};
use qymcad_math::{Angle, Point2, Vec2};

/// Whether two curves lie over each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Over {
    /// Listed together.
    Lies,
    /// Each listed alone.
    Apart,
}

/// Two curves drawn and whether they lie over each other.
struct Pair {
    what: &'static str,
    one: Curve,
    other: Curve,
    over: Over,
}

/// One way of asking a pair: the curve picked and the one beside it.
struct Asked<'c> {
    order: &'static str,
    picked: &'c Curve,
    beside: &'c Curve,
}

/// An ellipse round the zero of the sketch, its major half-axis `major` mm along X and its minor 5 mm along Y.
fn ellipse(major: f64) -> Curve {
    Curve::Oval(EllipseArc2 {
        centre: Point2::ORIGIN,
        major: Vec2 { x: major, y: 0.0 },
        minor: Vec2 { x: 0.0, y: 5.0 },
        start: Angle::ZERO,
        sweep: Sweep::Whole,
    })
}

/// The spline drawn through (30, 0), (40, 8) and (50, 0).
fn spline() -> Curve {
    let nodes = vec![p!(30.0, 0.0), p!(40.0, 8.0), p!(50.0, 0.0)];
    let through = SplineThrough { nodes, handles: Vec::new(), closure: Closure::Open };
    Curve::Spline(BSpline::through(&through).expect("a spline through three nodes"))
}

/// An arc of the circle of radius 10 about (0, 40) from `start` round `sweep` counter-clockwise.
fn arc_of_one_circle(start: Angle, sweep: Sweep) -> Curve {
    Curve::Round(Arc2 { centre: p!(0.0, 40.0), radius: 10.0, start, sweep })
}

/// A whole circle about (100, 0).
fn circle(radius: f64) -> Curve {
    Curve::Round(Arc2 { centre: p!(100.0, 0.0), radius, start: Angle::ZERO, sweep: Sweep::Whole })
}

#[test]
fn the_curves_drawn_over_each_other_are_listed_and_nothing_else() {
    // two rectangles side by side, (0, 0)-(20, 60) and (20, 0)-(40, 60): the right side of the left one runs up, the
    // left side of the right one down, as a rectangle lays its sides round
    let shared = Curve::Line(Segment2 { from: p!(20.0, 0.0), to: p!(20.0, 60.0) });
    let left_top = Curve::Line(Segment2 { from: p!(0.0, 60.0), to: p!(20.0, 60.0) });
    let pairs = [
        Pair {
            what: "the side two rectangles share",
            one: shared.clone(),
            other: Curve::Line(Segment2 { from: p!(20.0, 60.0), to: p!(20.0, 0.0) }),
            over: Over::Lies,
        },
        Pair {
            what: "a line on the straight of the shared side, above it with nothing in common",
            one: shared.clone(),
            other: Curve::Line(Segment2 { from: p!(20.0, 70.0), to: p!(20.0, 90.0) }),
            over: Over::Apart,
        },
        Pair {
            what: "a line touching the shared side at its top end",
            one: shared.clone(),
            other: Curve::Line(Segment2 { from: p!(20.0, 60.0), to: p!(20.0, 65.0) }),
            over: Over::Apart,
        },
        Pair {
            what: "the top of the left rectangle and the top of the right one, meeting at a corner",
            one: left_top.clone(),
            other: Curve::Line(Segment2 { from: p!(20.0, 60.0), to: p!(40.0, 60.0) }),
            over: Over::Apart,
        },
        Pair {
            what: "the top of the left rectangle and the shared side, meeting at a corner",
            one: left_top,
            other: shared,
            over: Over::Apart,
        },
        Pair {
            what: "a circle and one of another radius round the same centre",
            one: circle(10.0),
            other: circle(12.0),
            over: Over::Apart,
        },
        Pair { what: "an ellipse drawn twice", one: ellipse(10.0), other: ellipse(10.0), over: Over::Lies },
        Pair {
            what: "an ellipse and one of other axes round the same centre",
            one: ellipse(10.0),
            other: ellipse(12.0),
            over: Over::Apart,
        },
        Pair { what: "a spline drawn twice", one: spline(), other: spline(), over: Over::Lies },
        Pair {
            what: "two arcs of one circle sharing a stretch, 0..90 deg and 45..180 deg",
            one: arc_of_one_circle(Angle::ZERO, Sweep::Part(Angle::degrees(90.0))),
            other: arc_of_one_circle(Angle::degrees(45.0), Sweep::Part(Angle::degrees(135.0))),
            over: Over::Lies,
        },
    ];
    let mut faults = Vec::new();
    for pair in &pairs {
        let ways = [
            Asked { order: "as drawn", picked: &pair.one, beside: &pair.other },
            Asked { order: "turned round", picked: &pair.other, beside: &pair.one },
        ];
        for asked in ways {
            let lies = asked.picked.lies_along(asked.beside) || asked.beside.lies_along(asked.picked);
            let got = if lies { Over::Lies } else { Over::Apart };
            if got != pair.over {
                faults.push(format!("{} ({}): {got:?}, want {:?}", pair.what, asked.order, pair.over));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
