//! An angle read back from the radians a file holds, or from the degrees a person writes by hand. `Angle::signed`:
//! the one wrap of an angle into [-pi, pi), which the fitted turns, the corner arcs of a sketch and the arc of an angle
//! dimension read. The angle between two displacements and the turn from one to the other (`Vec2::turn_to`,
//! `Vec2::angle_to`, `Vec3::angle_to`, `Vec3::turn_about`).

use core::f64::consts::{PI, TAU};

use qymcad_math::{Angle, Vec2, Vec3};

/// An angle asked and the signed angle it is.
struct Row {
    asked: f64,
    signed: f64,
}

#[test]
fn an_angle_signed_is_the_short_way_round_a_half_turn_counted_clockwise() {
    let rows = [
        Row { asked: 0.0, signed: 0.0 },
        Row { asked: 0.5, signed: 0.5 },
        Row { asked: TAU - 0.5, signed: -0.5 },
        Row { asked: -TAU - 0.5, signed: -0.5 },
        Row { asked: 3.0 * TAU + 1.0, signed: 1.0 },
        Row { asked: PI, signed: -PI },
        Row { asked: -PI, signed: -PI },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let got = Angle::radians(row.asked).signed().to_radians();
        if (got - row.signed).abs() > 1e-12 {
            faults.push(format!("{}: {got}, want {}", row.asked, row.signed));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Two displacements in the plane and the turn from the first to the second, radians.
struct Turn2 {
    from: Vec2,
    to: Vec2,
    turn: f64,
}

#[test]
fn the_turn_between_two_displacements_in_the_plane_is_counter_clockwise_positive() {
    let x = Vec2 { x: 2.0, y: 0.0 };
    let rows = [
        Turn2 { from: x, to: Vec2 { x: 0.0, y: 5.0 }, turn: PI / 2.0 },
        Turn2 { from: x, to: Vec2 { x: 0.0, y: -5.0 }, turn: -PI / 2.0 },
        Turn2 { from: x, to: Vec2 { x: -1.0, y: 0.0 }, turn: PI },
        Turn2 { from: x, to: Vec2 { x: 1.0, y: 1.0 }, turn: PI / 4.0 },
        Turn2 { from: x, to: x, turn: 0.0 },
        Turn2 { from: x, to: Vec2 { x: 0.0, y: 0.0 }, turn: 0.0 },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let turn = row.from.turn_to(row.to).to_radians();
        let angle = row.from.angle_to(row.to).to_radians();
        if (turn - row.turn).abs() > 1e-12 || (angle - row.turn.abs()).abs() > 1e-12 {
            faults.push(format!("{:?} -> {:?}: turn {turn}, angle {angle}, want {}", row.from, row.to, row.turn));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn the_angle_between_two_displacements_in_space_keeps_its_digits_near_zero() {
    // Two directions 1e-9 rad apart: the cosine is 1 - 5e-19, which rounds to 1, so acos of the dot product gives 0;
    // atan2 of the cross and the dot keeps the 1e-9.
    let tiny = 1e-9_f64;
    let one = Vec3 { x: 1.0, y: 0.0, z: 0.0 };
    let near = Vec3 { x: tiny.cos(), y: tiny.sin(), z: 0.0 };
    let got = one.angle_to(near).to_radians();
    assert!((got - tiny).abs() < 1e-18, "the angle near zero read {got}, want {tiny}");
    let square = one.angle_to(Vec3 { x: 0.0, y: 0.0, z: 3.0 }).to_radians();
    assert!((square - PI / 2.0).abs() < 1e-12, "a square angle read {square}");
    let back = one.angle_to(Vec3 { x: -4.0, y: 0.0, z: 0.0 }).to_radians();
    assert!((back - PI).abs() < 1e-12, "the opposite read {back}");
}

#[test]
fn the_turn_about_an_axis_follows_the_right_hand_rule() {
    let z = Vec3 { x: 0.0, y: 0.0, z: 1.0 }.unit().expect("a direction");
    let one = Vec3 { x: 1.0, y: 0.0, z: 0.0 };
    let other = Vec3 { x: 0.0, y: 1.0, z: 0.0 };
    let about_z = one.turn_about(other, z).to_radians();
    let about_minus_z = one.turn_about(other, z.reversed()).to_radians();
    assert!((about_z - PI / 2.0).abs() < 1e-12, "X to Y about +Z read {about_z}");
    assert!((about_minus_z + PI / 2.0).abs() < 1e-12, "X to Y about -Z read {about_minus_z}");
}

proptest::proptest! {
    #[test]
    fn an_angle_written_reads_back_and_one_written_in_degrees_reads_as_the_same_angle(degrees in -720.0_f64..720.0) {
        let angle = Angle::degrees(degrees);
        let written = ron::to_string(&angle).expect("an angle is written");
        proptest::prop_assert!(written.contains("radians"), "{written}");
        proptest::prop_assert_eq!(ron::from_str::<Angle>(&written).expect("the angle written reads"), angle);
        let by_hand: Angle = ron::from_str(&format!("(degrees: {degrees:?})")).expect("an angle in degrees reads");
        proptest::prop_assert!((by_hand.to_radians() - angle.to_radians()).abs() < 1e-12);
    }
}

#[test]
fn an_angle_of_no_unit_of_another_or_of_both_is_refused() {
    for text in ["(turns: 1.0)", "()", "(radians: \"one\")", "(radians: 1.0, degrees: 60.0)"] {
        assert!(ron::from_str::<Angle>(text).is_err(), "{text} reads");
    }
}
