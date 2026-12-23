//! A TAPERED BALL NOSE IS A CUTTER OF THE LIBRARY: its bottom is the ball, then the cone, with no step and no bend
//! where the two meet; sizes that make no such cutter are refused; it cuts lines and surfaces and no upright wall; its
//! rates are read at the diameter of its ball.

use proptest::prelude::*;
use qymcad_math::{Angle, Length};
use qymcad_toolpath::{CutterClass, CutterShape, CutterUse, InputRefusal, TaperedBallSize};

fn sized(ball: f64, taper: Angle) -> TaperedBallSize {
    TaperedBallSize {
        ball: Length::mm(ball),
        diameter: Length::mm(6.0),
        taper,
        flutes: 2,
        flute_length: Length::mm(30.0),
    }
}

proptest! {
    #[test]
    fn its_bottom_is_the_ball_and_then_the_cone(ball in 0.2..5.0f64, taper in 0.5..45.0f64, share in 0.0..1.0f64) {
        let size = sized(ball, Angle::degrees(taper));
        prop_assume!(size.refused().is_none());
        let swept = CutterShape::TaperedBall(size).swept();
        let (r, lean) = (ball / 2.0, Angle::degrees(taper).to_radians());
        // the cone touches the ball where the ball leans as the cone does
        let foot = r * lean.cos();
        let off = share * 3.0;
        let said = if off <= foot {
            r - (r * r - off * off).sqrt()
        } else {
            r * (1.0 - lean.sin()) + (off - foot) / lean.tan()
        };
        prop_assert!((swept.over(off) - said).abs() < 1e-9 * said.max(1.0), "{} over, {} said", swept.over(off), said);
        prop_assert!((swept.radius.mm - 3.0).abs() < 1e-12);
    }
}

#[test]
fn sizes_that_make_no_tapered_ball_are_refused() {
    assert_eq!(sized(1.0, Angle::degrees(5.0)).refused(), None);
    for none in [
        sized(1.0, Angle::degrees(0.0)),
        sized(1.0, Angle::degrees(90.0)),
        sized(1.0, Angle::degrees(-5.0)),
        sized(7.0, Angle::degrees(5.0)),
    ] {
        assert!(matches!(none.refused(), Some(InputRefusal::TaperOutOfRange { .. })), "{none:?}");
    }
    assert!(
        sized(0.0, Angle::degrees(5.0)).refused().is_some() && sized(f64::NAN, Angle::degrees(5.0)).refused().is_some()
    );
}

#[test]
fn it_cuts_lines_and_no_wall_and_is_rated_by_its_ball() {
    let shape = CutterShape::TaperedBall(sized(1.0, Angle::degrees(5.0)));
    assert_eq!(shape.class(), CutterClass::Ball);
    assert!(shape.serves(CutterUse::Engrave) && !shape.serves(CutterUse::Wall) && !shape.serves(CutterUse::Floor));
    assert!((shape.rated_diameter().mm - 1.0).abs() < 1e-12 && (shape.diameter().mm - 6.0).abs() < 1e-12);
}
