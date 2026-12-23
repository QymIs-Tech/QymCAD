//! `Curve::meet` against the crossings geometry puts there: every pair of curve kinds, crossing, touching, at the seam
//! of a closed curve, and not meeting at all; asked both ways round.

use core::f64::consts::{FRAC_PI_2, PI, TAU};

use qymcad_curve2::{Arc2, BSpline, Closure, Curve, EllipseArc2, MeetReach, Meeting, Segment2, Sweep};
use qymcad_math::{Angle, Length, Point2, Vec2, tol};

#[macro_use]
#[expect(dead_code, reason = "each probe of the curves takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
use kit::circle;

macro_rules! line {
    ($x0:expr, $y0:expr, $x1:expr, $y1:expr) => {
        Curve::Line(Segment2 { from: p!($x0, $y0), to: p!($x1, $y1) })
    };
}

/// An arc of the unit circle about the origin, from a start angle through a signed sweep.
macro_rules! unit_arc {
    ($start:expr, $sweep:expr) => {
        Curve::Round(Arc2 { centre: Point2::ORIGIN, radius: 1.0, start: $start, sweep: Sweep::Part($sweep) })
    };
}

/// The ellipse x^2/4 + y^2 = 1, or an arc of it; its seam (eccentric angle zero) is (2, 0).
fn wide_oval(sweep: Sweep) -> Curve {
    Curve::Oval(EllipseArc2 {
        centre: Point2::ORIGIN,
        major: Vec2 { x: 2.0, y: 0.0 },
        minor: Vec2 { x: 0.0, y: 1.0 },
        start: Angle::ZERO,
        sweep,
    })
}

/// The ellipse x^2 + y^2/4 = 1.
fn tall_oval() -> Curve {
    Curve::Oval(EllipseArc2 {
        centre: Point2::ORIGIN,
        major: Vec2 { x: 0.0, y: 2.0 },
        minor: Vec2 { x: -1.0, y: 0.0 },
        start: Angle::ZERO,
        sweep: Sweep::Whole,
    })
}

/// The cubic Bezier on poles (0, 0), (1, lift), (2, lift), (3, 0): `x = 3 t`, `y = 3 lift t (1 - t)`.
fn arch(lift: f64) -> Curve {
    bezier(vec![p!(0.0, 0.0), p!(1.0, lift), p!(2.0, lift), p!(3.0, 0.0)])
}

/// The open cubic Bezier on four poles.
fn bezier(poles: Vec<Point2>) -> Curve {
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
    Curve::Spline(BSpline::new(knots, poles, Closure::Open).expect("a clamped cubic Bezier"))
}

/// The cubic Bezier on poles (0, 0), (4, 3), (-1, 3), (3, 0): it loops over its own way and crosses itself at
/// (1.5, 1.5), at `t = (1 -+ 1/sqrt 3) / 2`.
fn looped() -> Curve {
    bezier(vec![p!(0.0, 0.0), p!(4.0, 3.0), p!(-1.0, 3.0), p!(3.0, 0.0)])
}

/// The touch distance of a curve as `meet` reads it: for the radius of a segment (0), an arc, the semi-major axis of
/// an ellipse, a circle as long as a spline.
fn radius_of(curve: &Curve) -> f64 {
    match curve {
        Curve::Line(_) => 0.0,
        Curve::Round(arc) => arc.radius,
        Curve::Oval(oval) => oval.major.length(),
        Curve::Spline(_) => curve.length() / TAU,
    }
}

/// One pair of curves and where they must meet.
struct Row {
    name: &'static str,
    first: Curve,
    second: Curve,
    expected: Vec<Point2>,
}

#[expect(clippy::too_many_lines, reason = "one table of every curve-kind pair reads as one piece")]
fn rows() -> Vec<Row> {
    let half = 0.75_f64.sqrt();
    let cross = 2.0 / 5.0_f64.sqrt();
    let arch_x = |t: f64| 3.0 * t;
    let low_root = (1.0 - (1.0 / 3.0_f64).sqrt()) / 2.0;
    vec![
        Row {
            name: "lines cross",
            first: line!(0.0, 0.0, 2.0, 2.0),
            second: line!(0.0, 2.0, 2.0, 0.0),
            expected: vec![p!(1.0, 1.0)],
        },
        Row {
            name: "parallel lines apart",
            first: line!(0.0, 0.0, 2.0, 0.0),
            second: line!(0.0, 1.0, 2.0, 1.0),
            expected: vec![],
        },
        Row {
            name: "collinear lines overlap",
            first: line!(0.0, 0.0, 2.0, 0.0),
            second: line!(1.0, 0.0, 3.0, 0.0),
            expected: vec![p!(1.0, 0.0), p!(2.0, 0.0)],
        },
        Row {
            name: "line ends on a line",
            first: line!(0.0, 0.0, 2.0, 0.0),
            second: line!(1.0, 0.0, 1.0, 1.0),
            expected: vec![p!(1.0, 0.0)],
        },
        Row {
            name: "line stops short of a line",
            first: line!(0.0, 0.0, 1.0, 0.0),
            second: line!(2.0, -1.0, 2.0, 1.0),
            expected: vec![],
        },
        Row {
            name: "line through a circle and its seam",
            first: line!(-2.0, 0.0, 2.0, 0.0),
            second: circle(Point2::ORIGIN, 1.0),
            expected: vec![p!(-1.0, 0.0), p!(1.0, 0.0)],
        },
        Row {
            name: "line crosses a circle just below its seam",
            first: line!(0.5, -0.01, 1.5, -0.01),
            second: circle(Point2::ORIGIN, 1.0),
            expected: vec![p!((1.0_f64 - 0.0001).sqrt(), -0.01)],
        },
        Row {
            name: "line touches a circle",
            first: line!(-2.0, 1.0, 2.0, 1.0),
            second: circle(Point2::ORIGIN, 1.0),
            expected: vec![p!(0.0, 1.0)],
        },
        Row {
            name: "line 5e-4 mm off a circle of 10 mm touches it",
            first: line!(-20.0, 10.0005, 20.0, 10.0005),
            second: circle(Point2::ORIGIN, 10.0),
            expected: vec![p!(0.0, 10.00025)],
        },
        Row {
            name: "line 2e-2 mm off a circle of 10 mm misses it",
            first: line!(-20.0, 10.02, 20.0, 10.02),
            second: circle(Point2::ORIGIN, 10.0),
            expected: vec![],
        },
        Row {
            name: "line misses a circle",
            first: line!(-2.0, 2.0, 2.0, 2.0),
            second: circle(Point2::ORIGIN, 1.0),
            expected: vec![],
        },
        Row {
            name: "line through the upper half arc",
            first: line!(-2.0, 0.5, 2.0, 0.5),
            second: unit_arc!(Angle::ZERO, Angle::HALF_TURN),
            expected: vec![p!(-half, 0.5), p!(half, 0.5)],
        },
        Row {
            name: "line misses the lower half arc",
            first: line!(-2.0, 0.5, 2.0, 0.5),
            second: unit_arc!(Angle::HALF_TURN, Angle::HALF_TURN),
            expected: vec![],
        },
        Row {
            name: "line through a clockwise arc",
            first: line!(-2.0, -0.5, 2.0, -0.5),
            second: unit_arc!(Angle::ZERO, Angle::radians(-PI)),
            expected: vec![p!(-half, -0.5), p!(half, -0.5)],
        },
        Row {
            name: "circles cross",
            first: circle(Point2::ORIGIN, 1.0),
            second: circle(p!(1.0, 0.0), 1.0),
            expected: vec![p!(0.5, half), p!(0.5, -half)],
        },
        Row {
            name: "circles touch from outside",
            first: circle(Point2::ORIGIN, 1.0),
            second: circle(p!(2.0, 0.0), 1.0),
            expected: vec![p!(1.0, 0.0)],
        },
        Row {
            name: "circles touch from inside",
            first: circle(Point2::ORIGIN, 2.0),
            second: circle(p!(1.0, 0.0), 1.0),
            expected: vec![p!(2.0, 0.0)],
        },
        Row {
            name: "circles apart",
            first: circle(Point2::ORIGIN, 1.0),
            second: circle(p!(3.0, 0.0), 1.0),
            expected: vec![],
        },
        Row {
            name: "arcs of one circle overlap",
            first: unit_arc!(Angle::ZERO, Angle::HALF_TURN),
            second: unit_arc!(Angle::radians(FRAC_PI_2), Angle::HALF_TURN),
            expected: vec![p!(0.0, 1.0), p!(-1.0, 0.0)],
        },
        Row {
            name: "line through an ellipse",
            first: line!(-3.0, 0.5, 3.0, 0.5),
            second: wide_oval(Sweep::Whole),
            expected: vec![p!(-3.0_f64.sqrt(), 0.5), p!(3.0_f64.sqrt(), 0.5)],
        },
        Row {
            name: "line ends inside an ellipse across its seam",
            first: line!(0.0, 0.0, 3.0, 0.0),
            second: wide_oval(Sweep::Whole),
            expected: vec![p!(2.0, 0.0)],
        },
        Row {
            name: "line crosses an ellipse just below its seam",
            first: line!(1.5, -0.05, 2.5, -0.05),
            second: wide_oval(Sweep::Whole),
            expected: vec![p!(2.0 * (1.0_f64 - 0.0025).sqrt(), -0.05)],
        },
        Row {
            name: "line touches an ellipse",
            first: line!(-3.0, 1.0, 3.0, 1.0),
            second: wide_oval(Sweep::Whole),
            expected: vec![p!(0.0, 1.0)],
        },
        Row {
            name: "line misses the upper half of an ellipse",
            first: line!(-3.0, -0.5, 3.0, -0.5),
            second: wide_oval(Sweep::Part(Angle::HALF_TURN)),
            expected: vec![],
        },
        Row {
            name: "ellipses cross four times",
            first: wide_oval(Sweep::Whole),
            second: tall_oval(),
            expected: vec![p!(cross, cross), p!(-cross, cross), p!(-cross, -cross), p!(cross, -cross)],
        },
        Row {
            name: "circle crosses an ellipse on both sides of its seam",
            first: wide_oval(Sweep::Whole),
            second: circle(p!(2.0, 0.0), 1.0),
            expected: vec![p!(4.0 / 3.0, 5.0_f64.sqrt() / 3.0), p!(4.0 / 3.0, -(5.0_f64.sqrt()) / 3.0)],
        },
        Row {
            name: "circle touches an ellipse at its seam",
            first: wide_oval(Sweep::Whole),
            second: circle(p!(3.0, 0.0), 1.0),
            expected: vec![p!(2.0, 0.0)],
        },
        Row {
            name: "line crosses a spline twice",
            first: arch(2.0),
            second: line!(-1.0, 1.0, 4.0, 1.0),
            expected: vec![p!(arch_x(low_root), 1.0), p!(arch_x(1.0 - low_root), 1.0)],
        },
        Row {
            name: "line touches a spline at its top",
            first: arch(2.0),
            second: line!(-1.0, 1.5, 4.0, 1.5),
            expected: vec![p!(1.5, 1.5)],
        },
        Row {
            name: "two splines meet at their shared ends",
            first: arch(3.0),
            second: arch(-3.0),
            expected: vec![p!(0.0, 0.0), p!(3.0, 0.0)],
        },
        Row {
            name: "a curve that is not finite meets nothing",
            first: line!(f64::NAN, 0.0, 1.0, 1.0),
            second: line!(0.0, 1.0, 1.0, 0.0),
            expected: vec![],
        },
    ]
}

/// Two curves asked to meet, in the order asked.
struct Asked<'a> {
    first: &'a Curve,
    second: &'a Curve,
}

/// What is wrong with the meetings of the asked pair as against the points `expected`.
fn faults(asked: &Asked<'_>, expected: &[Point2]) -> Vec<String> {
    let first = asked.first;
    let second = asked.second;
    let met: Vec<Meeting> = first.meet(second, MeetReach::Touch);
    // a touch is placed half way between the two curves, up to the touch distance apart
    let near = tol::touch_for_radius(Length::mm(radius_of(first).max(radius_of(second)))).mm;
    let mut out = Vec::new();
    if met.len() != expected.len() {
        out.push(format!("{} meetings, {} expected: {met:?}", met.len(), expected.len()));
    }
    for want in expected {
        if !met.iter().any(|m| m.at.distance(*want) <= near) {
            out.push(format!("no meeting at {want:?}: {met:?}"));
        }
    }
    for m in &met {
        let on_first = first.at(m.on_first).distance(m.at);
        let on_second = second.at(m.on_second).distance(m.at);
        if on_first > near || on_second > near {
            out.push(format!("parameters off the point: {m:?} ({on_first:e}, {on_second:e})"));
        }
    }
    if met.windows(2).any(|pair| matches!(pair, [a, b] if a.on_first > b.on_first)) {
        out.push(format!("not in the order of the first curve: {met:?}"));
    }
    out
}

#[test]
fn every_pair_of_curve_kinds_meets_where_geometry_puts_the_crossing() {
    let mut failures = Vec::new();
    for row in rows() {
        for fault in faults(&Asked { first: &row.first, second: &row.second }, &row.expected) {
            failures.push(format!("{} (first, second): {fault}", row.name));
        }
        for fault in faults(&Asked { first: &row.second, second: &row.first }, &row.expected) {
            failures.push(format!("{} (second, first): {fault}", row.name));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn a_crossing_is_settled_to_the_same_point_precision() {
    let first = wide_oval(Sweep::Whole);
    let second = tall_oval();
    for m in first.meet(&second, MeetReach::Touch) {
        let apart = first.at(m.on_first).distance(second.at(m.on_second));
        assert!(apart <= tol::SAME_POINT.mm, "{m:?}: the two curves stand {apart:e} mm apart");
    }
}

#[test]
fn a_line_stopping_within_the_touch_distance_of_a_circle_meets_it() {
    let touch = tol::touch_for_radius(Length::mm(1.0)).mm;
    let line = line!(-2.0, 0.0, -1.0 - 0.5 * touch, 0.0);
    let met = line.meet(&circle(Point2::ORIGIN, 1.0), MeetReach::Touch);
    assert_eq!(met.len(), 1, "{met:?}");
    let line = line!(-2.0, 0.0, -1.0 - 2.0 * touch, 0.0);
    let none: [Meeting; 0] = [];
    assert_eq!(line.meet(&circle(Point2::ORIGIN, 1.0), MeetReach::Touch), none);
}

#[test]
fn every_curve_kind_meets_itself_only_where_it_loops() {
    let low = (1.0 - (1.0 / 3.0_f64).sqrt()) / 2.0;
    let looped = looped();
    let met = looped.meet_itself();
    assert_eq!(met.len(), 1, "{met:?}");
    let crossing = met[0];
    assert!(crossing.at.distance(p!(1.5, 1.5)) <= tol::WELD.mm, "{crossing:?}");
    assert!((crossing.on_first - low).abs() <= tol::WELD.mm, "{crossing:?}");
    assert!((crossing.on_second - (1.0 - low)).abs() <= tol::WELD.mm, "{crossing:?}");
    assert!(looped.at(crossing.on_first).distance(looped.at(crossing.on_second)) <= tol::SAME_POINT.mm);
    let plain = [
        line!(0.0, 0.0, 1.0, 1.0),
        circle(Point2::ORIGIN, 1.0),
        unit_arc!(Angle::ZERO, Angle::HALF_TURN),
        wide_oval(Sweep::Whole),
        arch(2.0),
    ];
    for curve in &plain {
        assert!(curve.meet_itself().is_empty(), "{curve:?}");
    }
}

#[test]
fn a_line_crossing_a_wide_circle_far_from_its_nearest_place_meets_it_where_it_crosses() {
    // A circle of 48.5 m (touch distance 48.5 mm) whose lowest point dips 0.05 mm under a sloping 20.7 mm side: the
    // whole line of the side comes nearest the centre 1.75 m away, inside the touch distance of the rim.
    let wide = circle(p!(0.0, 48_444.587_010_440_07), 48_500.497_560_703_68);
    let side = line!(-10.729_991_674_611_757, -55.470_218_998_683_734, 9.983_123_140_940_105, -56.217_087_532_355_386);
    let met = side.meet(&wide, MeetReach::Touch);
    assert_eq!(met.len(), 1, "{met:?}");
    let crossing = met[0];
    assert!(crossing.at.distance(p!(1.4812, -55.9105)) <= 1e-3, "{crossing:?}");
    assert!(side.at(crossing.on_first).distance(wide.at(crossing.on_second)) <= tol::SAME_POINT.mm, "{crossing:?}");
}

/// TWO STROKES RUNNING SIDE BY SIDE ARE SEARCHED FOR NO MEETING where they stand apart by more than they bow: a thin
/// stroke of a drawing, its two sides 3 sags apart, and the same sides crossed by a third curve, which are met there.
#[test]
fn two_strokes_side_by_side_are_searched_for_no_meeting() {
    use qymcad_math::work::{WorkKind, counted};
    for lift in [0.2, 0.5, 1.0] {
        let stroke = arch(lift);
        let apart = 3.0 * tol::sag_for_radius(Length::mm(stroke.length() / TAU)).mm;
        let beside = stroke.mapped(qymcad_curve2::Map2::shift(Vec2 { x: 0.0, y: apart }));
        for reach in [MeetReach::Touch, MeetReach::Stitch] {
            let met = counted(|| stroke.meet(&beside, reach));
            let settled = met.work.of(WorkKind::StartSettled);
            assert!(settled <= 4, "{lift}, {reach:?}: {settled} starts settled along a stroke {apart} wide");
            let across = arch(-lift).mapped(qymcad_curve2::Map2::shift(Vec2 { x: 0.0, y: 0.6 * lift }));
            assert_eq!(across.meet(&stroke, reach).len(), 2, "{lift}, {reach:?}: the third crosses each side twice");
            assert_eq!(across.meet(&beside, reach).len(), 2, "{lift}, {reach:?}: the third crosses each side twice");
        }
    }
}
