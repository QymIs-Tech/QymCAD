//! Fillets and chamfers of generated corners: of two lines at any opening, the fillet's centre stands the radius from
//! both lines and touches each where the half-angle puts it; a chamfer's legs and cut are as long as asked; of a
//! line and an arc, the fillet's arc is the radius from both curves at the places it names on them.

use core::f64::consts::PI;

use proptest::prelude::{Strategy, prop_assert, proptest};
use qymcad_curve2::{Arc2, ArmPair, ChamferLegs, Curve, End, Segment2, Sweep, chamfer, rounding};
use qymcad_math::{Angle, Length, Point2, Vec2};

use crate::strategies::{angle, config, point, size};

/// A corner of two lines leaving one point.
#[derive(Clone, Debug)]
struct Corner {
    at: Point2,
    first: Vec2,
    second: Vec2,
    first_length: f64,
    second_length: f64,
}

impl Corner {
    /// The opening between the two lines, in radians.
    fn opening(&self) -> f64 {
        self.first.dot(self.second).clamp(-1.0, 1.0).acos()
    }

    fn arms(&self) -> [Curve; 2] {
        [
            Curve::Line(Segment2 { from: self.at, to: self.at + self.first * self.first_length }),
            Curve::Line(Segment2 { from: self.at, to: self.at + self.second * self.second_length }),
        ]
    }
}

/// Two lines from one point, opening 5 to 175 deg, either turn.
fn corner() -> impl Strategy<Value = Corner> {
    (point(), angle(), 5.0..175.0_f64, proptest::bool::ANY, size(), size()).prop_map(|c| {
        let opening = c.2.to_radians() * if c.3 { 1.0 } else { -1.0 };
        Corner {
            at: c.0,
            first: Vec2::at_heading(Angle::radians(c.1)),
            second: Vec2::at_heading(Angle::radians(c.1 + opening)),
            first_length: c.4,
            second_length: c.5,
        }
    })
}

fn pair(arms: &[Curve; 2]) -> ArmPair<'_> {
    ArmPair { first: &arms[0], first_end: End::Start, second: &arms[1], second_end: End::Start }
}

/// A whole line: a point of it and its way.
struct WholeLine {
    from: Point2,
    way: Vec2,
}

/// The distance from `p` to the whole line.
fn off_line(p: Point2, line: &WholeLine) -> f64 {
    line.way.cross(p - line.from).abs()
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn a_fillet_of_two_lines_touches_each_where_the_half_angle_puts_it(c in corner(), share in 0.01..0.95_f64) {
        let half = c.opening() / 2.0;
        let room = c.first_length.min(c.second_length);
        let radius = share * room * half.tan();
        let arms = c.arms();
        let found = rounding(pair(&arms), Length::mm(radius));
        prop_assert!(found.is_some(), "a radius that fits is laid");
        let Some(fillet) = found else { return Ok(()) };
        let scale = 1.0_f64.max(c.at.to_vec().length()).max(room);
        let near = 1e-7 * scale;
        let from_first = off_line(fillet.centre, &WholeLine { from: c.at, way: c.first });
        let from_second = off_line(fillet.centre, &WholeLine { from: c.at, way: c.second });
        prop_assert!((from_first - radius).abs() <= near, "the radius from the first");
        prop_assert!((from_second - radius).abs() <= near, "the radius from the second");
        let reach = radius / half.tan();
        prop_assert!((fillet.first.point.distance(c.at) - reach).abs() <= near, "touches the first at the reach");
        prop_assert!((fillet.second.point.distance(c.at) - reach).abs() <= near, "touches the second at the reach");
        prop_assert!((fillet.centre.distance(fillet.first.point) - radius).abs() <= near);
        prop_assert!(arms[0].at(fillet.first.t).distance(fillet.first.point) <= near);
    }

    #[test]
    fn a_radius_past_the_room_of_the_lines_is_not_laid(c in corner(), share in 1.01..10.0_f64) {
        let half = c.opening() / 2.0;
        let radius = share * c.first_length.min(c.second_length) * half.tan();
        let arms = c.arms();
        prop_assert!(rounding(pair(&arms), Length::mm(radius)).is_none());
    }

    #[test]
    fn a_chamfer_of_two_lines_cuts_its_legs_and_its_cut_as_long_as_asked(
        c in corner(), first in 0.01..0.99_f64, second in 0.01..0.99_f64, turn in 5.0..85.0_f64,
    ) {
        let arms = c.arms();
        let scale = 1.0_f64.max(c.at.to_vec().length()).max(c.first_length).max(c.second_length);
        let near = 1e-7 * scale;
        let a = first * c.first_length;
        let b = second * c.second_length;
        let two = chamfer(pair(&arms), ChamferLegs::Two { first: Length::mm(a), second: Length::mm(b) });
        prop_assert!(two.is_some());
        if let Some(cut) = two {
            prop_assert!(cut.first.point.distance(c.at + c.first * a) <= near, "the first leg");
            prop_assert!(cut.second.point.distance(c.at + c.second * b) <= near, "the second leg");
        }
        let leg = a.min(b);
        let length = 2.0 * leg * (c.opening() / 2.0).sin();
        if let Some(cut) = chamfer(pair(&arms), ChamferLegs::Equal { cut: Length::mm(length) }) {
            prop_assert!((cut.first.point.distance(cut.second.point) - length).abs() <= near, "the cut");
            let legs = cut.first.point.distance(c.at) - cut.second.point.distance(c.at);
            prop_assert!(legs.abs() <= near, "equal legs");
        } else {
            prop_assert!(false, "an equal chamfer that fits is laid");
        }
        let angled = ChamferLegs::LengthAngle { length: Length::mm(a), angle: Angle::degrees(turn) };
        if let Some(cut) = chamfer(pair(&arms), angled) {
            prop_assert!(cut.first.point.distance(c.at + c.first * a) <= near, "the leg of an angled chamfer");
            let back = c.at - cut.first.point;
            let across = cut.second.point - cut.first.point;
            let got = (back.dot(across) / (back.length() * across.length())).clamp(-1.0, 1.0).acos();
            prop_assert!((got - turn.to_radians()).abs() <= 1e-6, "the cut at {got} rad, asked {turn} deg");
        }
    }

    #[test]
    fn a_fillet_of_a_line_and_an_arc_stands_the_radius_from_both(
        c in corner(), bend in 10.0..170.0_f64, radius_share in 0.01..0.5_f64,
    ) {
        // The arc leaves the corner along the second way, bending to the side of the first line.
        let turn_sign = -c.first.cross(c.second).signum();
        let arc_radius = c.second_length;
        let centre = c.at + c.second.left() * (arc_radius * -turn_sign);
        let start = (c.at - centre).heading().to_radians();
        let arc = Curve::Round(Arc2 {
            centre,
            radius: arc_radius,
            start: Angle::radians(start),
            sweep: Sweep::Part(Angle::radians(turn_sign * bend.to_radians().min(PI))),
        });
        let line = Curve::Line(Segment2 { from: c.at, to: c.at + c.first * c.first_length });
        let arms = [line, arc];
        let radius = radius_share * c.first_length.min(arc_radius);
        if let Some(fillet) = rounding(pair(&arms), Length::mm(radius)) {
            let scale = 1.0_f64.max(c.at.to_vec().length()).max(arc_radius).max(c.first_length);
            let near = 1e-6 * scale;
            for (curve, at) in [(&arms[0], fillet.first), (&arms[1], fillet.second)] {
                prop_assert!(curve.at(at.t).distance(at.point) <= near, "the touch lies on its curve");
                prop_assert!((fillet.centre.distance(at.point) - radius).abs() <= near, "the touch is the radius off");
                let nearest = curve.nearest(fillet.centre).point.distance(fillet.centre);
                prop_assert!((nearest - radius).abs() <= near, "the curve passes the radius from the centre");
            }
        }
    }
}
