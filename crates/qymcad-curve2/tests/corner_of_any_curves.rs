//! The corner of any two curves is rounded and chamfered: a line, an arc, an open spline and an arc of an ellipse, each
//! arriving at the vertex (0, 0) and each leaving it, every pair. A fillet of radius 2 touches both curves where it
//! meets them; a symmetric chamfer cuts 2 long with its ends as far from the corner, legs of 2 and 3 stand 2 and 3 from
//! it. A symmetric cut of 3 on a right angle has legs of 3 / (2 sin 45 deg) = 2.1213; a leg of 5 at 30 deg leaves a
//! leg of 5 tan 30 deg = 2.887 on the other side, and an angle of 95 deg on a square corner is refused. Two lines at a
//! right angle, the shorter 12, take a fillet up to 12 and a symmetric cut up to 12 sqrt 2, a hundredth past either is
//! refused. A square of 4 rounded at every corner by 1, 1.8 and 2 has the area 16 - (4 - pi) r^2, a circle of 2 at
//! r = 2, the sides consumed whole.

use core::f64::consts::{FRAC_PI_2, PI, SQRT_2, TAU};

use qymcad_curve2::At;
use qymcad_curve2::{
    Arc2, ArmPair, ChamferLegs, Closure, Contour, Curve, EllipseArc2, End, Ends2, RoundingMeasure, Segment2, Sweep,
    TaggedEdge, Winding, chamfer, radius_measuring, rounding,
};
use qymcad_math::{Angle, Length, Point2, Vec2};

#[macro_use]
#[path = "common/line.rs"]
mod line;
#[macro_use]
#[expect(dead_code, reason = "each probe of the curves takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
use kit::spline;

/// The eccentric angle on an ellipse 10 by 5 where a line 6 from its centre across its long axis meets it: cos = -0.6,
/// sin = 0.8.
const CAP: f64 = 2.214_297_435_588_181;

fn arc(centre: Point2, ends: Ends2) -> Curve {
    Curve::Round(Arc2::from_ends(centre, ends, Winding::CounterClockwise).expect("an arc"))
}

/// An arc of an ellipse 10 by 5 about `centre`, its long axis along `major`, from the eccentric angle `CAP` round to
/// `TAU - CAP`: it starts at the vertex.
fn ellipse_arc(centre: Point2, major: Vec2) -> Curve {
    Curve::Oval(EllipseArc2 {
        centre,
        major,
        minor: major.left() * 0.5,
        start: Angle::radians(CAP),
        sweep: Sweep::Part(Angle::radians(TAU - 2.0 * CAP)),
    })
}

const KINDS: [&str; 4] = ["line", "arc", "open spline", "arc of an ellipse"];

/// A curve arriving at the vertex (0, 0) from the left.
fn arriving(kind: &str) -> Curve {
    match kind {
        "line" => line!(p!(-12.0, 0.0) => p!(0.0, 0.0)),
        "arc" => arc(p!(-6.0, 0.0), Ends2 { start: p!(-6.0, -6.0), end: p!(0.0, 0.0) }),
        "open spline" => spline(vec![p!(-12.0, -3.0), p!(-8.0, 1.0), p!(-4.0, -2.0), p!(0.0, 0.0)], Closure::Open),
        // the left end of an ellipse about (6, -4), from the vertex round to (0, -8)
        _ => ellipse_arc(p!(6.0, -4.0), Vec2 { x: 10.0, y: 0.0 }),
    }
}

/// A curve leaving the vertex to the right.
fn leaving(kind: &str) -> Curve {
    match kind {
        "line" => line!(p!(0.0, 0.0) => p!(8.0, 10.0)),
        "arc" => arc(p!(-4.68, 3.72), Ends2 { start: p!(0.0, 0.0), end: p!(0.9, 5.92) }),
        "open spline" => spline(vec![p!(0.0, 0.0), p!(3.0, 5.0), p!(7.0, 6.0), p!(10.0, 11.0)], Closure::Open),
        // the lower end of an upright ellipse about (4, 6), from the vertex down round to (8, 0)
        _ => ellipse_arc(p!(4.0, 6.0), Vec2 { x: 0.0, y: 10.0 }),
    }
}

/// The end of `curve` standing on the vertex.
fn end_at_vertex(curve: &Curve) -> End {
    let ends = curve.ends().expect("an open curve");
    if ends.start.distance(Point2::ORIGIN) < ends.end.distance(Point2::ORIGIN) { End::Start } else { End::Finish }
}

/// The unit way of `curve` at the place `t`.
fn way(curve: &Curve, t: f64) -> Vec2 {
    curve.tangent(t).expect("a tangent").get()
}

/// Where a fillet touches one side of its corner.
struct Touch<'a> {
    curve: &'a Curve,
    at: At,
}

/// A corner of the table: the curve arriving at the vertex and the curve leaving it.
struct Corner {
    first: Curve,
    second: Curve,
}

/// What is wrong with the cuts of the corner.
fn corner_faults(corner: &Corner) -> Vec<String> {
    let first = &corner.first;
    let second = &corner.second;
    let arms = ArmPair { first, first_end: end_at_vertex(first), second, second_end: end_at_vertex(second) };
    let mut out = Vec::new();
    match rounding(arms, Length::mm(2.0)) {
        Some(fillet) => {
            let touches = [Touch { curve: first, at: fillet.first }, Touch { curve: second, at: fillet.second }];
            for touch in touches {
                let radial = touch.at.point - fillet.centre;
                let lean = way(touch.curve, touch.at.t).dot(radial).abs() / radial.length();
                let on = touch.curve.at(touch.at.t).distance(touch.at.point);
                if (radial.length() - 2.0).abs() > 1e-6 || lean > 1e-6 || on > 1e-6 {
                    let off = radial.length();
                    out.push(format!("fillet: {:?} is {off} from the centre, leaning {lean:e}", touch.at));
                }
            }
        }
        None => out.push("fillet of 2 refused".to_string()),
    }
    match chamfer(arms, ChamferLegs::Equal { cut: Length::mm(2.0) }) {
        Some(cut) => {
            let legs = [cut.first.point.to_vec().length(), cut.second.point.to_vec().length()];
            let long = cut.first.point.distance(cut.second.point);
            if (long - 2.0).abs() > 1e-6 || (legs[0] - legs[1]).abs() > 1e-6 {
                out.push(format!("chamfer: {long:.6} long with its ends {legs:?} from the corner"));
            }
        }
        None => out.push("chamfer of 2 refused".to_string()),
    }
    match chamfer(arms, ChamferLegs::Two { first: Length::mm(2.0), second: Length::mm(3.0) }) {
        Some(cut) => {
            let mut legs = [cut.first.point.to_vec().length(), cut.second.point.to_vec().length()];
            legs.sort_by(f64::total_cmp);
            if (legs[0] - 2.0).abs() > 1e-6 || (legs[1] - 3.0).abs() > 1e-6 {
                out.push(format!("chamfer of two legs: {legs:?} from the corner"));
            }
        }
        None => out.push("chamfer of 2 and 3 refused".to_string()),
    }
    out
}

#[test]
fn every_pair_of_kinds_at_a_vertex_is_rounded_and_chamfered() {
    let mut failures = Vec::new();
    for first in KINDS {
        for second in KINDS {
            for fault in corner_faults(&Corner { first: arriving(first), second: leaving(second) }) {
                failures.push(format!("{first} to {second}: {fault}"));
            }
        }
    }
    assert!(failures.is_empty(), "{} of 48:\n{}", failures.len(), failures.join("\n"));
}

/// The square corner of a line from `along` on +X to the origin and a line from the origin `up` along +Y.
#[derive(Clone, Copy)]
struct Square {
    along: f64,
    up: f64,
}

/// The two lines of a square corner at the origin, the first arriving along X, the second leaving up Y.
struct SquareCorner {
    first: Curve,
    second: Curve,
}

impl SquareCorner {
    fn new(size: Square) -> SquareCorner {
        SquareCorner {
            first: line!(p!(size.along, 0.0) => Point2::ORIGIN),
            second: line!(Point2::ORIGIN => p!(0.0, size.up)),
        }
    }

    fn arms(&self) -> ArmPair<'_> {
        ArmPair { first: &self.first, first_end: End::Finish, second: &self.second, second_end: End::Start }
    }
}

#[test]
fn a_symmetric_chamfer_is_sized_by_its_cut_and_two_legs_from_the_corner() {
    let corner = SquareCorner::new(Square { along: 20.0, up: 20.0 });
    let cut = chamfer(corner.arms(), ChamferLegs::Equal { cut: Length::mm(3.0) }).expect("a cut of 3 fits");
    let long = cut.first.point.distance(cut.second.point);
    let leg = 3.0 / (2.0 * (PI / 4.0).sin());
    assert!((long - 3.0).abs() < 1e-9, "the cut of 3 is {long} long");
    for at in [cut.first, cut.second] {
        assert!((at.point.to_vec().length() - leg).abs() < 1e-9, "a leg of the cut of 3 is {at:?}, not {leg}");
    }
    let two = chamfer(corner.arms(), ChamferLegs::Two { first: Length::mm(3.0), second: Length::mm(3.0) })
        .expect("legs of 3 fit");
    for at in [two.first, two.second] {
        assert!((at.point.to_vec().length() - 3.0).abs() < 1e-9, "legs of 3 are cut at {at:?}");
    }
}

#[test]
fn a_chamfer_by_two_legs_or_a_leg_and_an_angle() {
    let corner = SquareCorner::new(Square { along: 30.0, up: 30.0 });
    let mut failures = Vec::new();
    match chamfer(corner.arms(), ChamferLegs::Two { first: Length::mm(5.0), second: Length::mm(3.0) }) {
        Some(cut)
            if cut.first.point.distance(p!(5.0, 0.0)) < 1e-9 && cut.second.point.distance(p!(0.0, 3.0)) < 1e-9 => {}
        other => failures.push(format!("two legs of 5 and 3: {other:?}")),
    }
    let second = 5.0 * Angle::degrees(30.0).sin() / Angle::degrees(30.0).cos();
    let at_30 = ChamferLegs::LengthAngle { length: Length::mm(5.0), angle: Angle::degrees(30.0) };
    match chamfer(corner.arms(), at_30) {
        Some(cut)
            if cut.first.point.distance(p!(5.0, 0.0)) < 1e-9 && cut.second.point.distance(p!(0.0, second)) < 1e-9 => {}
        other => failures.push(format!("a leg of 5 at 30 deg: {other:?}, not 5 along and {second:.3} up")),
    }
    let at_45 = ChamferLegs::LengthAngle { length: Length::mm(5.0), angle: Angle::degrees(45.0) };
    match chamfer(corner.arms(), at_45) {
        Some(cut) if cut.second.point.distance(p!(0.0, 5.0)) < 1e-9 => {}
        other => failures.push(format!("a leg of 5 at 45 deg: {other:?}, the other end not at 5")),
    }
    let at_95 = ChamferLegs::LengthAngle { length: Length::mm(5.0), angle: Angle::degrees(95.0) };
    if let Some(cut) = chamfer(corner.arms(), at_95) {
        failures.push(format!("an angle of 95 deg on a square corner leaves no triangle, and {cut:?} was cut"));
    }
    if let Some(cut) = chamfer(corner.arms(), ChamferLegs::Two { first: Length::mm(5.0), second: Length::mm(40.0) }) {
        failures.push(format!("a leg of 40 on a line of 30 was cut: {cut:?}"));
    }
    match rounding(corner.arms(), Length::mm(5.0)) {
        Some(fillet) if fillet.centre.distance(p!(5.0, 5.0)) < 1e-9 => {}
        other => failures.push(format!("a fillet of 5: {other:?}")),
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_limit_of_a_corner_of_two_lines_is_the_one_of_their_angle_and_the_shorter_line() {
    // a fillet up to 12 tan 45 deg, a symmetric cut up to 12 x 2 sin 45 deg, legs up to the shorter line
    let corner = SquareCorner::new(Square { along: 20.0, up: 12.0 });
    let fillet = |r: f64| rounding(corner.arms(), Length::mm(r)).is_some();
    let cut = |c: f64| chamfer(corner.arms(), ChamferLegs::Equal { cut: Length::mm(c) }).is_some();
    let legs = |l: f64| {
        let two = ChamferLegs::Two { first: Length::mm(l), second: Length::mm(l) };
        chamfer(corner.arms(), two).is_some()
    };
    let mut failures = Vec::new();
    if !fillet(12.0 * 0.999) || fillet(12.0 * 1.01) {
        failures.push(format!("fillet: under 12 laid {}, past it laid {}", fillet(12.0 * 0.999), fillet(12.0 * 1.01)));
    }
    let limit = 12.0 * SQRT_2;
    if !cut(limit * 0.999) || cut(limit * 1.01) {
        let under = cut(limit * 0.999);
        let past = cut(limit * 1.01);
        failures.push(format!("symmetric cut: under {limit} laid {under}, past it laid {past}"));
    }
    if !legs(12.0 * 0.999) || legs(12.0 * 1.01) {
        failures.push(format!("two legs: under 12 laid {}, past it laid {}", legs(12.0 * 0.999), legs(12.0 * 1.01)));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The contour of the square [0, 4] x [0, 4] with every corner rounded by `r`, the sides between the fillets left out
/// where nothing of them is left.
fn rounded_square(r: f64) -> Result<Contour<usize>, String> {
    let c = [p!(0.0, 0.0), p!(4.0, 0.0), p!(4.0, 4.0), p!(0.0, 4.0)];
    let sides: Vec<Curve> = (0..4).map(|k| line!(c[k] => c[(k + 1) % 4])).collect();
    let mut arcs = Vec::new();
    for (k, side) in sides.iter().enumerate() {
        let before = &sides[(k + 3) % 4];
        let pair = ArmPair { first: before, first_end: End::Finish, second: side, second_end: End::Start };
        let fillet = rounding(pair, Length::mm(r)).ok_or_else(|| format!("corner {k} refused at {r}"))?;
        let ends = Ends2 { start: fillet.first.point, end: fillet.second.point };
        arcs.push(Arc2::from_ends(fillet.centre, ends, Winding::CounterClockwise).ok_or("no arc")?);
    }
    let mut edges = Vec::new();
    for (k, round) in arcs.iter().enumerate() {
        let arc = Curve::Round(*round);
        let from = arc.ends().ok_or("an arc with no ends")?.end;
        edges.push(TaggedEdge { curve: arc, tag: k });
        let to = Curve::Round(arcs[(k + 1) % 4]).ends().ok_or("an arc with no ends")?.start;
        if from.distance(to) > 1e-9 {
            edges.push(TaggedEdge { curve: line!(from => to), tag: 4 + k });
        }
    }
    Contour::new(edges).map_err(|refusal| format!("{refusal:?}"))
}

#[test]
fn a_square_rounded_at_every_corner_by_half_its_side_is_a_circle() {
    let mut failures = Vec::new();
    for r in [1.0, 1.8, 2.0] {
        let want = 16.0 - (4.0 - PI) * r * r;
        match rounded_square(r) {
            Ok(contour) => {
                let area = contour.signed_area();
                if ((area - want) / want).abs() > 0.02 {
                    failures.push(format!("r = {r}: area {area:.3}, not {want:.3}"));
                }
                if r >= 2.0 {
                    let circle = contour.as_circle();
                    let true_circle =
                        circle.is_some_and(|c| (c.radius - 2.0).abs() < 1e-9 && c.centre.distance(p!(2.0, 2.0)) < 1e-9);
                    if !true_circle {
                        failures.push(format!("r = 2: not the circle of 2 about (2, 2) but {circle:?}"));
                    }
                }
            }
            Err(why) => failures.push(format!("r = {r}: {why}")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    // the quarter turn each fillet of a square corner makes
    let corner = SquareCorner::new(Square { along: 4.0, up: 4.0 });
    let turn = corner.arms().turn().expect("a turn");
    assert!((turn.to_radians() - FRAC_PI_2).abs() < 1e-9, "a square corner turns {turn:?}");
}

/// A FILLET GIVEN BACK BY ITS CHORD AND BY ITS ARC: of every pair of curves and radius that takes a fillet, the radius
/// that gives the chord, or the length of the arc, that fillet measures is its own. Reported behaviour: a line square to
/// an arc of R20 given a chord of 5 got one of 4.609.
#[test]
fn the_radius_that_gives_the_chord_or_the_arc_of_a_fillet_is_its_own() {
    let mut faults = Vec::new();
    let mut taken = 0;
    for first in KINDS {
        for second in KINDS {
            let (one, other) = (arriving(first), leaving(second));
            let arms = ArmPair {
                first: &one,
                first_end: end_at_vertex(&one),
                second: &other,
                second_end: end_at_vertex(&other),
            };
            for radius in [0.2, 1.0, 2.0] {
                let Some(fillet) = rounding(arms, Length::mm(radius)) else { continue };
                taken += 1;
                for measure in [RoundingMeasure::Chord, RoundingMeasure::Arc] {
                    let size = fillet.measured(measure);
                    let back = radius_measuring(arms, measure, size);
                    if back.is_none_or(|back| (back.mm - radius).abs() > 1e-6) {
                        faults.push(format!("{first} and {second}, R{radius}, {measure:?} {size:?}: {back:?}"));
                    }
                }
            }
        }
    }
    assert!(taken >= 40, "GUARD: {taken} fillets of 48 taken");
    assert!(faults.is_empty(), "{faults:#?}");
}
