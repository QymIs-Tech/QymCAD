//! The written form of a number over the whole range of every format: the digits read back to the value within half
//! a step of the last decimal, and every choice of the format holds in the text.

use proptest::prelude::*;
use qymcad_post::{DecimalPoint, LeadingZero, MAX_DECIMALS, NumberFormat, NumberSpec, Sign, Zeros};

/// Every format a controller file can ask, with no limit of digits.
fn every_format() -> Vec<NumberFormat> {
    let mut formats = Vec::new();
    for decimals in 0..=MAX_DECIMALS {
        for zeros in [Zeros::Keep, Zeros::Trim] {
            for point in [DecimalPoint::Always, DecimalPoint::WhenFraction] {
                for leading in [LeadingZero::Keep, LeadingZero::Drop] {
                    for sign in [Sign::MinusOnly, Sign::Always] {
                        let spec = NumberSpec { decimals, zeros, point, leading, sign, integer_digits: None };
                        formats.push(NumberFormat::new(spec).expect("a format within the decimals"));
                    }
                }
            }
        }
    }
    formats
}

proptest! {
    #[test]
    fn the_digits_of_any_value_read_back_and_keep_every_choice_of_the_format(value in -1.0e6_f64..1.0e6) {
        for format in every_format() {
            let spec = format.spec();
            let text = format.write(value).expect("a value within the coordinates is written");
            // The digits as a controller reads them; the test's own reading, not a door of the program.
            let read: f64 = text.parse().expect("the digits read as a number");
            let half_step = 0.5 * 10_f64.powi(-i32::from(spec.decimals));
            prop_assert!((read - value).abs() <= half_step * (1.0 + 1e-9) + value.abs() * 1e-15, "{value} -> {text}");
            let decimals = text.split_once('.').map_or("", |parts| parts.1);
            match spec.zeros {
                Zeros::Keep => prop_assert_eq!(decimals.len(), usize::from(spec.decimals), "{}", text),
                Zeros::Trim => prop_assert!(!decimals.ends_with('0'), "{}", text),
            }
            if spec.point == DecimalPoint::Always {
                prop_assert!(text.contains('.'), "{}", text);
            }
            if spec.leading == LeadingZero::Drop {
                // a zero with no decimal left keeps its digit: a point alone is no number
                let digits = text.trim_start_matches(['+', '-']);
                prop_assert!(!digits.starts_with("0.") || digits == "0.", "{}", text);
            }
            match spec.sign {
                Sign::MinusOnly => prop_assert!(!text.starts_with('+'), "{}", text),
                Sign::Always => prop_assert!(text.starts_with('+') || text.starts_with('-'), "{}", text),
            }
            let all_zero = text.chars().all(|character| matches!(character, '0' | '.' | '+' | '-'));
            if all_zero {
                prop_assert!(!text.starts_with('-'), "a value written as zero carries no minus: {}", text);
            }
        }
    }

    #[test]
    fn a_value_with_more_digits_before_the_point_than_the_controller_reads_is_not_written(
        digits in 1_u8..7,
        value in -1.0e6_f64..1.0e6,
    ) {
        let spec = NumberSpec {
            decimals: 0,
            zeros: Zeros::Trim,
            point: DecimalPoint::WhenFraction,
            leading: LeadingZero::Keep,
            sign: Sign::MinusOnly,
            integer_digits: Some(digits),
        };
        let format = NumberFormat::new(spec).expect("a format");
        let whole = format!("{:.0}", value.abs());
        prop_assert_eq!(format.write(value).is_some(), whole.len() <= usize::from(digits), "{} with {} digits", value, digits);
    }
}

/// The forms the three built-in controllers write, by hand.
#[test]
fn the_forms_of_the_built_in_controllers() {
    struct Case {
        spec: NumberSpec,
        value: f64,
        text: &'static str,
    }
    let grbl = NumberSpec {
        decimals: 3,
        zeros: Zeros::Keep,
        point: DecimalPoint::WhenFraction,
        leading: LeadingZero::Keep,
        sign: Sign::MinusOnly,
        integer_digits: None,
    };
    let fanuc = NumberSpec { zeros: Zeros::Trim, point: DecimalPoint::Always, ..grbl };
    let linuxcnc = NumberSpec { decimals: 4, zeros: Zeros::Trim, ..grbl };
    let signed = NumberSpec { sign: Sign::Always, ..grbl };
    let dropped = NumberSpec { leading: LeadingZero::Drop, ..fanuc };
    let cases = [
        Case { spec: grbl, value: 22.0, text: "22.000" },
        Case { spec: grbl, value: -1.746, text: "-1.746" },
        Case { spec: grbl, value: -0.0004, text: "0.000" },
        Case { spec: fanuc, value: 22.0, text: "22." },
        Case { spec: fanuc, value: 0.0, text: "0." },
        Case { spec: fanuc, value: -1.5, text: "-1.5" },
        Case { spec: linuxcnc, value: 22.0, text: "22" },
        Case { spec: linuxcnc, value: 0.86614, text: "0.8661" },
        Case { spec: signed, value: 10.0, text: "+10.000" },
        Case { spec: dropped, value: 0.5, text: ".5" },
        Case { spec: dropped, value: -0.5, text: "-.5" },
    ];
    for case in cases {
        let format = NumberFormat::new(case.spec).expect("a format");
        assert_eq!(format.write(case.value).as_deref(), Some(case.text), "{}", case.value);
    }
    let too_fine = NumberSpec { decimals: MAX_DECIMALS + 1, ..grbl };
    assert!(NumberFormat::new(too_fine).is_none());
    assert!(NumberFormat::new(grbl).is_some_and(|format| format.write(f64::NAN).is_none()));
}
