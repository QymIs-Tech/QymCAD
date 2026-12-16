//! Generated numbers over the whole range of a float: the stored text of a number ([`Formula::literal`]) and the shown
//! digits ([`format_value`]) read back within half a unit of their last digit and carry no `-0`; the judge of a
//! number against generated limits ([`ValueSpec::judge`]) gives the first refusal in its order, and what it takes
//! lies in the range, near what was typed, and is taken again unchanged. A share is shown in per cent and typed back
//! with its sign as the same share.

use proptest::prelude::*;
use qymcad_math::tol;
use qymcad_value::{
    Decimals, Formula, LimitError, NumberKind, NumberStyle, Quantity, ValueSpec, ZeroRule, format_value,
};

use crate::strategies::{Limits, any_finite, any_float, config, limits};

/// Every quantity.
const QUANTITIES: [Quantity; 10] = [
    Quantity::Length,
    Quantity::Angle,
    Quantity::Count,
    Quantity::Ratio,
    Quantity::Share,
    Quantity::Scale,
    Quantity::Feed,
    Quantity::Turns,
    Quantity::Time,
    Quantity::Plain,
];

/// The most decimals a quantity is shown with in `style`, and the value shown in the unit of `style`.
fn decimals(style: NumberStyle, quantity: Quantity) -> i32 {
    match quantity {
        Quantity::Length => i32::from(style.length_decimals.count()),
        Quantity::Angle => i32::from(style.angle_decimals.count()),
        Quantity::Count => 0,
        Quantity::Ratio => 2,
        Quantity::Share | Quantity::Feed | Quantity::Turns | Quantity::Time => 1,
        Quantity::Scale | Quantity::Plain => 3,
    }
}

/// A style with generated decimals.
fn any_style() -> impl Strategy<Value = NumberStyle> {
    (0..=Decimals::MOST, 0..=Decimals::MOST).prop_map(|parts| NumberStyle {
        length_decimals: Decimals::new(parts.0).unwrap(),
        angle_decimals: Decimals::new(parts.1).unwrap(),
    })
}

/// The digits after the point of `text`.
fn after_point(text: &str) -> usize {
    text.split_once('.').map_or(0, |parts| parts.1.len())
}

/// The number shown `digits` say as it is kept, and the decimals it is kept to: a share's per cent read with its point
/// moved two places left in the text, the rest as it reads.
fn kept_of(digits: &str, quantity: Quantity, places: i32) -> Kept {
    if quantity != Quantity::Share {
        return Kept { value: digits.parse().unwrap(), places };
    }
    let sign = if digits.starts_with('-') { "-" } else { "" };
    let magnitude = digits.trim_start_matches('-');
    let point = magnitude.find('.').unwrap_or(magnitude.len());
    let padded = format!("{:0>3}", &magnitude[..point]);
    let cut = padded.len() - 2;
    let part = magnitude.get(point + 1..).unwrap_or("");
    Kept { value: format!("{sign}{}.{}{part}", &padded[..cut], &padded[cut..]).parse().unwrap(), places: places + 2 }
}

/// A number as it is kept, and the decimals it is kept to.
struct Kept {
    value: f64,
    places: i32,
}

/// Half a unit of the last of `decimals` digits, widened by the float's own spacing at `x`.
fn half_unit(decimals: i32, x: f64) -> f64 {
    0.5 * 10f64.powi(-decimals) + x.abs() * f64::EPSILON
}

/// A spec of the limits for a quantity.
fn spec(limits: Limits, quantity: Quantity) -> ValueSpec {
    ValueSpec { quantity, range: limits.range, number: limits.number, zero: limits.zero }
}

/// A number near the ends of `limits`, near zero, near a whole number, or anywhere.
fn near(limits: Limits) -> impl Strategy<Value = f64> {
    let ends = [limits.range.min(), limits.range.max()];
    let offsets = prop_oneof![
        Just(0.0),
        Just(tol::VALUE * 0.5),
        Just(-tol::VALUE * 0.5),
        Just(tol::VALUE * 2.0),
        Just(-tol::VALUE * 2.0),
        -1.0..1.0_f64
    ];
    prop_oneof![
        (proptest::sample::select(ends.to_vec()), offsets.clone()).prop_map(|parts| parts.0 + parts.1),
        offsets.clone(),
        ((-50..50_i32).prop_map(f64::from), offsets).prop_map(|parts| parts.0 + parts.1),
        any_float(),
    ]
}

/// Limits with a number to judge against them.
fn judged() -> impl Strategy<Value = JudgeCase> {
    (limits(), proptest::sample::select(&QUANTITIES[..]))
        .prop_flat_map(|parts| (Just(parts.0), Just(parts.1), near(parts.0)))
        .prop_map(|parts| JudgeCase { limits: parts.0, quantity: parts.1, value: parts.2 })
}

#[derive(Clone, Debug)]
struct JudgeCase {
    limits: Limits,
    quantity: Quantity,
    value: f64,
}

proptest! {
    #![proptest_config(config(2048))]

    #[test]
    fn the_stored_text_of_every_number_has_four_decimals_at_most_and_reads_back_within_half_of_the_last(
        x in any_float(),
    ) {
        let Some(formula) = Formula::literal(x) else {
            prop_assert!(!x.is_finite());
            return Ok(());
        };
        prop_assert!(x.is_finite());
        let text = formula.text();
        prop_assert!(after_point(text) <= 4, "{}", text);
        prop_assert!(!text.ends_with('.'), "{}", text);
        prop_assert!(!(text.contains('.') && text.ends_with('0')), "{}", text);
        prop_assert!(text != "-0", "{}", text);
        let back = formula.as_literal();
        prop_assert!(back.is_some(), "{}", text);
        let back = back.unwrap();
        prop_assert!((back - x).abs() <= half_unit(4, x), "{} for {}", text, x);
        prop_assert_eq!(Formula::literal(back).map(|again| again.text().to_owned()), Some(text.to_owned()));
    }

    #[test]
    fn the_shown_digits_of_every_number_keep_the_precision_of_its_quantity(
        x in any_finite(),
        quantity in proptest::sample::select(&QUANTITIES[..]),
        style in any_style(),
    ) {
        let shown = format_value(&style, quantity, x).unwrap();
        let places = decimals(style, quantity);
        prop_assert!(after_point(&shown.digits) <= usize::try_from(places).unwrap(), "{}", shown.digits);
        prop_assert!(!shown.digits.contains('.') || !shown.digits.ends_with('0'), "{}", shown.digits);
        prop_assert_eq!(shown.unit_key, qymcad_value::unit_key(quantity));
        // the digits stand in the unit shown: a share in per cent, read back as kept by its point moved in the text
        let back = kept_of(&shown.digits, quantity, places);
        prop_assert!((back.value - x).abs() <= half_unit(back.places, x), "{} for {}", shown.digits, x);
        if back.value == 0.0 {
            prop_assert!(!shown.digits.starts_with('-'), "{}", shown.digits);
        }
    }

    #[test]
    fn every_number_rounded_as_shown_shows_as_it_did_and_stands_within_half_its_last_digit(
        x in any_finite(),
        quantity in proptest::sample::select(&QUANTITIES[..]),
        style in any_style(),
    ) {
        let rounded = qymcad_value::shown_value(&style, quantity, x);
        let places = decimals(style, quantity);
        // the number itself has no more decimals than it is shown with: what it shows is what it is
        let kept = kept_of(&format_value(&style, quantity, x).unwrap().digits, quantity, places);
        prop_assert_eq!(rounded.to_bits(), kept.value.to_bits(), "{} for {}", rounded, x);
        prop_assert_eq!(format_value(&style, quantity, rounded), format_value(&style, quantity, x));
        prop_assert!((rounded - x).abs() <= half_unit(kept.places, x), "{} for {}", rounded, x);
        // rounded once it stays: what a field holds is what it shows
        prop_assert_eq!(qymcad_value::shown_value(&style, quantity, rounded).to_bits(), rounded.to_bits());
    }

    #[test]
    fn every_number_held_to_a_spec_stands_in_its_range_or_at_a_zero_point_and_stays_where_it_was_inside(
        case in judged(),
    ) {
        let spec = spec(case.limits, case.quantity);
        prop_assume!(case.value.is_finite());
        let held = spec.held(case.value);
        let range = spec.range;
        // zero is a point below the range only
        let at_zero_point = spec.zero == ZeroRule::Point && case.value <= tol::VALUE && range.min() > tol::VALUE;
        if at_zero_point {
            prop_assert_eq!(held.to_bits(), 0.0_f64.to_bits());
        } else {
            prop_assert!(held >= range.min() && held <= range.max(), "{} held to {}", case.value, held);
            if case.value >= range.min() && case.value <= range.max() {
                prop_assert_eq!(held.to_bits(), case.value.to_bits());
            }
        }
        // held once it stays: a number held again does not move
        prop_assert_eq!(spec.held(held).to_bits(), held.to_bits());
    }

    #[test]
    fn a_number_that_is_not_finite_has_no_digits_and_no_stored_text(
        quantity in proptest::sample::select(&QUANTITIES[..]),
        x in proptest::sample::select(&[f64::NAN, f64::INFINITY, f64::NEG_INFINITY][..]),
    ) {
        prop_assert!(format_value(&NumberStyle::default(), quantity, x).is_none());
        prop_assert!(Formula::literal(x).is_none());
    }

    #[test]
    fn the_judge_gives_the_first_refusal_in_its_order_and_takes_a_number_into_the_range(case in judged()) {
        let spec = spec(case.limits, case.quantity);
        let (min, max) = (case.limits.range.min(), case.limits.range.max());
        let x = case.value;
        match spec.judge(x) {
            Ok(taken) => {
                prop_assert!(taken.is_finite());
                let point = case.limits.zero == ZeroRule::Point && taken == 0.0 && x.abs() <= tol::VALUE;
                prop_assert!(point || (min <= taken && taken <= max), "{} not in {}..={}", taken, min, max);
                prop_assert!((taken - x).abs() <= tol::VALUE * 2.0 + x.abs() * f64::EPSILON, "{} for {}", taken, x);
                if case.limits.number == NumberKind::Whole && max - min >= 1.0 {
                    let at_an_end = taken.to_bits() == min.to_bits() || taken.to_bits() == max.to_bits();
                    prop_assert!(taken.fract() == 0.0 || at_an_end, "{}", taken);
                }
                if case.limits.zero == ZeroRule::Refused {
                    prop_assert!(x.abs() > tol::VALUE);
                }
                prop_assert_eq!(spec.judge(taken), Ok(taken));
            }
            Err(LimitError::NotFinite) => prop_assert!(!x.is_finite()),
            Err(LimitError::Zero) => {
                prop_assert!(x.is_finite() && case.limits.zero == ZeroRule::Refused && x.abs() <= tol::VALUE);
            }
            Err(LimitError::NotWhole) => {
                prop_assert!(x.is_finite() && case.limits.number == NumberKind::Whole);
                prop_assert!((x - x.round()).abs() > tol::VALUE);
            }
            Err(LimitError::Below(said)) => {
                prop_assert!(!(case.limits.zero == ZeroRule::Point && x.abs() <= tol::VALUE), "zero refused as a point");
                prop_assert_eq!(said.min().to_bits(), min.to_bits());
                prop_assert!(x.is_finite() && x.round().min(x) < min);
            }
            Err(LimitError::Above(said)) => {
                prop_assert_eq!(said.max().to_bits(), max.to_bits());
                prop_assert!(x.is_finite() && x.round().max(x) > max);
            }
        }
    }

    #[test]
    fn a_number_well_inside_the_limits_is_taken_as_it_is(case in judged()) {
        let spec = spec(case.limits, case.quantity);
        let x = case.value;
        let (min, max) = (case.limits.range.min(), case.limits.range.max());
        let inside = x.is_finite() && x > min + tol::VALUE && x < max - tol::VALUE;
        let not_zero = case.limits.zero == ZeroRule::Takes || x.abs() > tol::VALUE;
        let whole = case.limits.number == NumberKind::Real || x.fract() == 0.0;
        if inside && not_zero && whole {
            prop_assert_eq!(spec.judge(x), Ok(x));
        }
    }

    #[test]
    fn a_share_is_shown_in_per_cent_and_typed_back_with_its_sign_as_the_same_share(s in 0.0..=1.0_f64) {
        // shown in per cent to a tenth, with the per cent sign after it
        let shown = format_value(&NumberStyle::default(), Quantity::Share, s).unwrap();
        prop_assert_eq!(shown.unit_key, qymcad_value::unit_key(Quantity::Share));
        let percent: f64 = shown.digits.parse().unwrap();
        prop_assert!((percent - s * 100.0).abs() <= 0.05 + f64::EPSILON * 100.0, "{} for {}", shown.digits, s);
        // typed back with the sign it is read as the share it shows, and a share takes its sign
        let typed = Formula::parse(&format!("{} %", shown.digits)).unwrap();
        prop_assert!(typed.units_fit(Quantity::Share).is_ok());
        let read = typed.as_literal().unwrap();
        prop_assert!((read - percent / 100.0).abs() <= f64::EPSILON, "{} read {}", shown.digits, read);
        // a per cent typed for a length, and a length typed for a share, are of another quantity
        prop_assert!(typed.units_fit(Quantity::Length).is_err());
        let millimetres = Formula::parse(&format!("{} mm", shown.digits)).unwrap();
        prop_assert!(millimetres.units_fit(Quantity::Share).is_err());
    }
}
