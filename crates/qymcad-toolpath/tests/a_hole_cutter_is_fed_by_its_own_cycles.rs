//! THE CUTTERS OF A HOLE BY THEIR RULES: the one table of the cycles each is fed by ([`HoleCutter::takes`]) over every
//! cutter and every cycle; a tap fed a pitch a turn at any speed ([`Tap::feed`]); a cone fed as deep as it must go to
//! stand as wide as asked at the face, over its whole flank and refused past it ([`ConeSize::point_under`]); the hole
//! each is meant for where none is drawn ([`HoleCutter::hole_meant`]): a tap of every row of the table in the hole of
//! its thread, a cone standing as wide as it on its flank, the rest as wide as themselves.

use std::time::Duration;

use proptest::prelude::*;
use qymcad_curve2::thread::{Hand, StandardSize, iso_261_rows};
use qymcad_math::{Angle, Length};
use qymcad_toolpath::{
    ConeSize, Dwell, EndMill, FlatEndMillSize, HoleCutter, InputRefusal, Peck, SpindleSpeed, Tap, TapSize, TwistDrill,
    TwistDrillSize,
};

/// A tap M6 x 1 of `hand`.
fn tap(hand: Hand) -> Tap {
    let size =
        TapSize { diameter: Length::mm(6.0), pitch: Length::mm(1.0), hand, flute_length: Length::mm(20.0), flutes: 3 };
    Tap::new(size).expect("a tap")
}

/// A flat end mill of 8 mm.
fn mill() -> EndMill {
    EndMill::new(FlatEndMillSize { diameter: Length::mm(8.0), flutes: 2, flute_length: Length::mm(20.0) })
        .expect("an end mill")
}

/// A spot drill of 10 mm, `included` at its point, with a flat of `tip` there.
fn cone(tip: Length, included: Angle) -> ConeSize {
    ConeSize { diameter: Length::mm(10.0), included, tip, flutes: 2 }
}

/// Every cutter of a hole, by name.
fn cutters() -> Vec<HoleCutter> {
    let drill = TwistDrill::new(TwistDrillSize {
        diameter: Length::mm(5.0),
        tip_angle: Angle::degrees(118.0),
        flute_length: Length::mm(30.0),
    })
    .expect("a drill");
    vec![
        HoleCutter::Twist(drill),
        HoleCutter::Cone(cone(Length::mm(0.0), Angle::degrees(90.0))),
        HoleCutter::Tap(tap(Hand::Right)),
        HoleCutter::Tap(tap(Hand::Left)),
        HoleCutter::Reamer(mill()),
        HoleCutter::Counterbore(mill()),
    ]
}

/// Every cycle.
fn pecks() -> Vec<Peck> {
    let dwell = Dwell::new(Duration::from_millis(500)).expect("a pause");
    vec![
        Peck::Whole,
        Peck::WholeDwell { dwell },
        Peck::Steps { step: Length::mm(2.0) },
        Peck::ChipBreak { step: Length::mm(2.0) },
        Peck::Tapped { hand: Hand::Right },
        Peck::Tapped { hand: Hand::Left },
        Peck::FedOut { dwell: None },
        Peck::FedOut { dwell: Some(dwell) },
    ]
}

/// The table written out: whether `cutter` is fed by `peck`.
fn fed(cutter: HoleCutter, peck: Peck) -> bool {
    let out_at_a_rapid = matches!(peck, Peck::Whole | Peck::WholeDwell { .. });
    match cutter {
        HoleCutter::Twist(_) => out_at_a_rapid || matches!(peck, Peck::Steps { .. } | Peck::ChipBreak { .. }),
        HoleCutter::Cone(_) => out_at_a_rapid,
        HoleCutter::Tap(tap) => peck == Peck::Tapped { hand: tap.size().hand },
        HoleCutter::Reamer(_) => matches!(peck, Peck::FedOut { .. }),
        HoleCutter::Counterbore(_) => out_at_a_rapid || matches!(peck, Peck::FedOut { .. }),
    }
}

#[test]
fn every_cutter_of_a_hole_is_fed_by_its_own_cycles_and_refused_the_others() {
    for cutter in cutters() {
        for peck in pecks() {
            let wanted = if fed(cutter, peck) { Ok(()) } else { Err(InputRefusal::CycleNotOfCutter) };
            assert_eq!(cutter.takes(peck), wanted, "{cutter:?} by {peck:?}");
        }
    }
}

proptest! {
    #[test]
    fn a_tap_goes_down_a_pitch_a_turn_at_any_speed(rpm in 10.0..24_000.0f64) {
        let speed = SpindleSpeed::new(rpm).expect("a speed");
        let feed = tap(Hand::Right).feed(speed).expect("a feed");
        prop_assert!((feed.mm_per_min() - rpm).abs() < 1e-9, "{} mm/min at {rpm} rpm", feed.mm_per_min());
    }

    #[test]
    fn a_cone_goes_as_deep_as_its_flank_asks_to_stand_as_wide_as_asked(
        tip in 0.0..2.0f64,
        included in 60.0..120.0f64,
        share in 0.01..1.0f64,
    ) {
        let cone = cone(Length::mm(tip), Angle::degrees(included));
        let across = tip + share * (10.0 - tip);
        let under = cone.point_under(Length::mm(across)).expect("a width on the flank");
        let half = (included / 2.0).to_radians();
        let wide = tip + 2.0 * under.mm * half.tan();
        prop_assert!((wide - across).abs() < 1e-9, "{} deep stands {wide} wide, not {across}", under.mm);
    }

    #[test]
    fn a_cone_is_refused_a_width_off_its_flank(tip in 0.5..2.0f64, past in 0.01..5.0f64) {
        let cone = cone(Length::mm(tip), Angle::degrees(90.0));
        for across in [tip - past.min(tip), 10.0 + past] {
            let refused = cone.point_under(Length::mm(across));
            let wanted = InputRefusal::AcrossOutOfCone { across: Length::mm(across), diameter: Length::mm(10.0) };
            prop_assert_eq!(refused, Err(wanted), "{} across", across);
        }
    }
}

#[test]
fn a_lone_point_is_the_hole_its_cutter_is_meant_for() {
    for row in iso_261_rows() {
        let size = TapSize {
            diameter: row.nominal,
            pitch: row.pitch,
            hand: Hand::Right,
            flute_length: Length::mm(20.0),
            flutes: 3,
        };
        let Ok(tap) = Tap::new(size) else { continue };
        let hole = HoleCutter::Tap(tap).hole_meant();
        assert!(StandardSize { nominal: row.nominal, pitch: row.pitch }.drilled_by(hole), "{row:?}: {hole:?}");
    }
    for cutter in cutters() {
        let hole = cutter.hole_meant();
        match cutter {
            HoleCutter::Cone(cone) => {
                assert!(cone.point_under(hole).is_ok(), "{cone:?}: a hole of {hole:?} off its flank");
            }
            HoleCutter::Twist(_) | HoleCutter::Reamer(_) | HoleCutter::Counterbore(_) => {
                assert_eq!(hole, cutter.diameter(), "{cutter:?}");
            }
            HoleCutter::Tap(_) => assert!(hole.mm < cutter.diameter().mm, "{cutter:?}"),
        }
    }
}
