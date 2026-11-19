//! The corner of two curves: where a fillet of a radius touches them, where a chamfer of its legs cuts them, the turn a
//! fillet makes, the centres of circles touching two curves and the halves a crossing cuts a curve into.

use core::f64::consts::FRAC_PI_2;

use qymcad_curve2::{Arc2, ArmPair, ChamferLegs, Curve, End, Segment2, Sweep, chamfer, rounding, rounding_within};
use qymcad_math::{Angle, Length, Point2, tol};

#[macro_use]
#[path = "common/line.rs"]
mod line;
#[macro_use]
#[expect(dead_code, reason = "each probe of the curves takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

/// True when two points agree within `tol::WELD`.
macro_rules! near {
    ($got:expr, $want:expr) => {
        $got.distance($want) <= tol::WELD.mm
    };
}

/// The two curves of a corner.
struct Corner {
    first: Curve,
    second: Curve,
}

/// A square corner at the origin: one arm along +X of length `along`, the other along +Y, both leaving it.
fn square_corner(along: f64) -> Corner {
    Corner { first: line!(p!(0.0, 0.0) => p!(along, 0.0)), second: line!(p!(0.0, along) => p!(0.0, 0.0)) }
}

/// The arms of a corner: the first leaves it from its start, the second from its end.
fn arms(corner: &Corner) -> ArmPair<'_> {
    ArmPair { first: &corner.first, first_end: End::Start, second: &corner.second, second_end: End::Finish }
}

/// What a corner must give.
enum Want {
    /// A fillet touching the two arms at these points.
    Fillet { first: Point2, second: Point2 },
    /// A chamfer cutting the two arms at these points.
    Cut { first: Point2, second: Point2 },
    /// Nothing: the size does not fit.
    Nothing,
}

/// What is asked of the corner.
enum Ask {
    Round(f64),
    Chamfer(ChamferLegs),
}

struct Case {
    name: &'static str,
    side: f64,
    ask: Ask,
    want: Want,
}

fn cases() -> Vec<Case> {
    let mm = Length::mm;
    let half = 16.0 / 2.0_f64.sqrt();
    vec![
        Case {
            name: "fillet of 2 in a square corner",
            side: 10.0,
            ask: Ask::Round(2.0),
            want: Want::Fillet { first: p!(2.0, 0.0), second: p!(0.0, 2.0) },
        },
        Case { name: "fillet longer than the arms", side: 1.0, ask: Ask::Round(5.0), want: Want::Nothing },
        Case { name: "fillet of no radius", side: 10.0, ask: Ask::Round(0.0), want: Want::Nothing },
        Case {
            name: "chamfer of two legs",
            side: 10.0,
            ask: Ask::Chamfer(ChamferLegs::Two { first: mm(3.0), second: mm(4.0) }),
            want: Want::Cut { first: p!(3.0, 0.0), second: p!(0.0, 4.0) },
        },
        Case {
            name: "equal chamfer whose cut is longer than the arms: legs of 11.3 on sides of 12",
            side: 12.0,
            ask: Ask::Chamfer(ChamferLegs::Equal { cut: mm(16.0) }),
            want: Want::Cut { first: p!(half, 0.0), second: p!(0.0, half) },
        },
        Case {
            name: "chamfer of a leg and 45 deg",
            side: 10.0,
            ask: Ask::Chamfer(ChamferLegs::LengthAngle { length: mm(3.0), angle: Angle::degrees(45.0) }),
            want: Want::Cut { first: p!(3.0, 0.0), second: p!(0.0, 3.0) },
        },
        Case {
            name: "chamfer leg past the arm",
            side: 10.0,
            ask: Ask::Chamfer(ChamferLegs::Two { first: mm(11.0), second: mm(1.0) }),
            want: Want::Nothing,
        },
        Case {
            name: "chamfer at a flat angle",
            side: 10.0,
            ask: Ask::Chamfer(ChamferLegs::LengthAngle { length: mm(3.0), angle: Angle::degrees(180.0) }),
            want: Want::Nothing,
        },
        Case {
            name: "equal chamfer whose cut the arms cannot hold",
            side: 2.0,
            ask: Ask::Chamfer(ChamferLegs::Equal { cut: mm(5.0) }),
            want: Want::Nothing,
        },
    ]
}

#[test]
fn every_corner_case_cuts_where_the_table_says() {
    let mut failures = Vec::new();
    for case in cases() {
        let curves = square_corner(case.side);
        let pair = arms(&curves);
        let ok = match (&case.ask, &case.want) {
            (Ask::Round(r), Want::Fillet { first, second }) => rounding(pair, Length::mm(*r)).is_some_and(|f| {
                near!(f.first.point, *first) && near!(f.second.point, *second) && near!(f.centre, p!(first.x, second.y))
            }),
            (Ask::Chamfer(legs), Want::Cut { first, second }) => {
                chamfer(pair, *legs).is_some_and(|c| near!(c.first.point, *first) && near!(c.second.point, *second))
            }
            (Ask::Round(r), Want::Nothing) => rounding(pair, Length::mm(*r)).is_none(),
            (Ask::Chamfer(legs), Want::Nothing) => chamfer(pair, *legs).is_none(),
            (Ask::Round(_), Want::Cut { .. }) | (Ask::Chamfer(_), Want::Fillet { .. }) => false,
        };
        if !ok {
            failures.push(case.name);
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
fn a_fillet_between_a_line_and_an_arc_touches_both_at_its_radius() {
    // A line along +X from the origin, and a quarter arc of radius 10 about (-10, 0) leaving the origin upwards and
    // bending away to the left. A fillet of 2 inside the corner stands 2 above the line and 12 from (-10, 0).
    let arc = Curve::Round(Arc2 {
        centre: p!(-10.0, 0.0),
        radius: 10.0,
        start: Angle::ZERO,
        sweep: Sweep::Part(Angle::radians(FRAC_PI_2)),
    });
    let floor = line!(p!(0.0, 0.0) => p!(30.0, 0.0));
    let pair = ArmPair { first: &floor, first_end: End::Start, second: &arc, second_end: End::Start };
    let fillet = rounding(pair, Length::mm(2.0)).expect("a fillet of 2 fits");
    let want = p!(140.0_f64.sqrt() - 10.0, 2.0);
    assert!(near!(fillet.centre, want), "{:?} against {want:?}", fillet.centre);
    let to_line = fillet.centre.distance(fillet.first.point);
    let to_arc = fillet.centre.distance(fillet.second.point);
    assert!((to_line - 2.0).abs() <= tol::WELD.mm, "{to_line}");
    assert!((to_arc - 2.0).abs() <= tol::WELD.mm, "{to_arc}");
    assert!(near!(fillet.second.point, arc.at(fillet.second.t)), "the touch is a place of the arc");
}

#[test]
fn the_turn_of_a_corner_is_a_half_turn_less_its_opening() {
    let curves = square_corner(10.0);
    let turn = arms(&curves).turn().expect("lines have directions");
    assert!((turn.to_radians() - FRAC_PI_2).abs() <= tol::PARALLEL.to_radians());
    let wide = Corner { first: line!(p!(0.0, 0.0) => p!(10.0, 0.0)), second: line!(p!(-10.0, 0.1) => p!(0.0, 0.0)) };
    let nearly_straight = arms(&wide).turn().expect("lines have directions");
    assert!(nearly_straight.to_degrees() < 1.0, "{}", nearly_straight.to_degrees());
}

#[test]
fn every_centre_touching_a_line_and_a_circle_stands_at_the_radius_from_both() {
    let floor = line!(p!(-20.0, 0.0) => p!(20.0, 0.0));
    let ring = Curve::Round(Arc2 { centre: p!(0.0, 5.0), radius: 1.0, start: Angle::ZERO, sweep: Sweep::Whole });
    let centres = floor.centres_touching(&ring, Length::mm(2.0));
    let none: [Point2; 0] = [];
    assert_ne!(centres, none);
    for c in centres {
        let to_floor = floor.nearest(c).point.distance(c);
        let to_ring = ring.nearest(c).point.distance(c);
        assert!((to_floor - 2.0).abs() <= tol::WELD.mm, "{c:?} stands {to_floor} from the line");
        assert!((to_ring - 2.0).abs() <= tol::WELD.mm, "{c:?} stands {to_ring} from the circle");
    }
}

#[test]
fn the_halves_at_a_crossing_start_there_and_run_to_the_ends_or_the_next_meetings() {
    let bar = line!(p!(0.0, 0.0) => p!(10.0, 0.0));
    let post = line!(p!(4.0, -1.0) => p!(4.0, 1.0));
    let halves = bar.halves_at(&post, p!(4.0, 0.0));
    let ends: Vec<Point2> = halves.iter().filter_map(Curve::ends).map(|e| e.end).collect();
    assert_eq!(halves.len(), 2);
    assert!(halves.iter().filter_map(Curve::ends).all(|e| near!(e.start, p!(4.0, 0.0))));
    assert!(ends.iter().any(|e| near!(*e, p!(10.0, 0.0))) && ends.iter().any(|e| near!(*e, p!(0.0, 0.0))));

    let ring = Curve::Round(Arc2 { centre: Point2::ORIGIN, radius: 3.0, start: Angle::ZERO, sweep: Sweep::Whole });
    let through = line!(p!(0.0, -5.0) => p!(0.0, 5.0));
    let halves = ring.halves_at(&through, p!(0.0, 3.0));
    assert_eq!(halves.len(), 2);
    for half in &halves {
        let ends = half.ends().expect("a half of a circle has ends");
        assert!(near!(ends.start, p!(0.0, 3.0)) && near!(ends.end, p!(0.0, -3.0)), "{ends:?}");
        assert!((half.length() - 3.0 * core::f64::consts::PI).abs() <= tol::WELD.mm, "{}", half.length());
    }
}

/// A radius asked and how far along each line it touches.
struct Fit {
    asked: f64,
    along: f64,
}

/// A ROUNDING HELD WITHIN A SHARE OF EACH LINE (`rounding_within`): on a square corner of lines 40 and 30 long a
/// radius of 8 touches 8 along each; a radius of 100 is held to the largest that touches within 98 % of the shorter
/// line, 29.4 (the released re-seat of a rounding whose size changed).
#[test]
fn a_rounding_held_within_a_share_of_each_line_takes_the_largest_radius_that_touches_there() {
    let long = Curve::Line(Segment2 { from: Point2::ORIGIN, to: Point2 { x: 40.0, y: 0.0 } });
    let short = Curve::Line(Segment2 { from: Point2::ORIGIN, to: Point2 { x: 0.0, y: 30.0 } });
    let pair = ArmPair { first: &long, first_end: End::Start, second: &short, second_end: End::Start };
    let mut faults = Vec::new();
    for Fit { asked, along } in [Fit { asked: 8.0, along: 8.0 }, Fit { asked: 100.0, along: 29.4 }] {
        let found = rounding_within(pair, Length::mm(asked), 0.98);
        let wanted = Point2 { x: along, y: along };
        if found.is_none_or(|f| {
            f.centre.distance(wanted) > 1e-9 || f.first.point.distance(Point2 { x: along, y: 0.0 }) > 1e-9
        }) {
            faults.push(format!("radius {asked}: {found:?}, want the centre at {wanted:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
