//! The judge of a number against a value spec, by one table that reaches every [`LimitError`], and the display of a
//! number by its quantity.

use std::collections::BTreeSet;

use qymcad_phrase::{Key, MessageKey, Said, Tone};
use qymcad_value::{
    Decimals, DisplayNumber, LimitError, NumberKind, NumberStyle, Quantity, Range, ValueSpec, ZeroRule, format_value,
};

/// A spec of a field as a row writes it.
struct Spec {
    quantity: Quantity,
    min: f64,
    max: f64,
    number: NumberKind,
    zero: ZeroRule,
}

/// The thickness of a shell: a length from 0.1 to 1000 mm, never zero.
const THICKNESS: Spec =
    Spec { quantity: Quantity::Length, min: 0.1, max: 1000.0, number: NumberKind::Real, zero: ZeroRule::Refused };

/// An offset: either side, zero refused.
const OFFSET: Spec =
    Spec { quantity: Quantity::Length, min: -500.0, max: 500.0, number: NumberKind::Real, zero: ZeroRule::Refused };

/// A pattern count: whole, from 2 to the instance limit.
const COUNT: Spec =
    Spec { quantity: Quantity::Count, min: 2.0, max: 10_000.0, number: NumberKind::Whole, zero: ZeroRule::Takes };

/// A turn: any angle of a whole turn either way, zero taken.
const TURN: Spec =
    Spec { quantity: Quantity::Angle, min: -360.0, max: 360.0, number: NumberKind::Real, zero: ZeroRule::Takes };

/// A limit of travel below and none above: from 0.1 up, as a joint slot with its lower limit alone.
const AT_LEAST: Spec =
    Spec { quantity: Quantity::Length, min: 0.1, max: f64::INFINITY, number: NumberKind::Real, zero: ZeroRule::Takes };

/// A limit of travel above and none below: up to 100.
const AT_MOST: Spec = Spec {
    quantity: Quantity::Length,
    min: f64::NEG_INFINITY,
    max: 100.0,
    number: NumberKind::Real,
    zero: ZeroRule::Takes,
};

/// The outcome a row wants: the value taken, past the low or the high end of its spec (the refusal carries the
/// spec's range), or another refusal.
enum Want {
    Taken(f64),
    Below,
    Above,
    Is(LimitError),
}

/// A number judged by a spec, and the outcome.
struct Row {
    spec: &'static Spec,
    value: f64,
    want: Want,
}

/// The judge's answer a row wants of the spec `spec`.
fn wanted(row: &Row, spec: &ValueSpec) -> Result<f64, LimitError> {
    match row.want {
        Want::Taken(value) => Ok(value),
        Want::Below => Err(LimitError::Below(spec.range)),
        Want::Above => Err(LimitError::Above(spec.range)),
        Want::Is(error) => Err(error),
    }
}

const ROWS: &[Row] = &[
    Row { spec: &THICKNESS, value: 2.0, want: Want::Taken(2.0) },
    Row { spec: &THICKNESS, value: 0.1, want: Want::Taken(0.1) },
    Row { spec: &THICKNESS, value: 1000.0, want: Want::Taken(1000.0) },
    Row { spec: &THICKNESS, value: -30.0, want: Want::Below },
    Row { spec: &THICKNESS, value: 0.05, want: Want::Below },
    Row { spec: &THICKNESS, value: 1000.5, want: Want::Above },
    Row { spec: &THICKNESS, value: 0.0, want: Want::Is(LimitError::Zero) },
    Row { spec: &THICKNESS, value: -0.0, want: Want::Is(LimitError::Zero) },
    Row { spec: &THICKNESS, value: f64::NAN, want: Want::Is(LimitError::NotFinite) },
    Row { spec: &THICKNESS, value: f64::INFINITY, want: Want::Is(LimitError::NotFinite) },
    Row { spec: &OFFSET, value: -5.0, want: Want::Taken(-5.0) },
    Row { spec: &OFFSET, value: 0.0, want: Want::Is(LimitError::Zero) },
    Row { spec: &OFFSET, value: f64::NEG_INFINITY, want: Want::Is(LimitError::NotFinite) },
    Row { spec: &AT_LEAST, value: 1e6, want: Want::Taken(1e6) },
    Row { spec: &AT_LEAST, value: 0.05, want: Want::Below },
    Row { spec: &AT_MOST, value: -1e6, want: Want::Taken(-1e6) },
    Row { spec: &AT_MOST, value: 100.5, want: Want::Above },
    Row { spec: &COUNT, value: 2.0, want: Want::Taken(2.0) },
    Row { spec: &COUNT, value: 1.0, want: Want::Below },
    Row { spec: &COUNT, value: 0.0, want: Want::Below },
    Row { spec: &COUNT, value: 2.5, want: Want::Is(LimitError::NotWhole) },
    // within tol::VALUE of the intent: a formula's rounding is not a refusal
    Row { spec: &COUNT, value: 0.1 * 30.0, want: Want::Taken(3.0) },
    Row { spec: &COUNT, value: 3.000_000_000_1, want: Want::Taken(3.0) },
    Row { spec: &COUNT, value: 3.000_001, want: Want::Is(LimitError::NotWhole) },
    Row { spec: &THICKNESS, value: 1e-12, want: Want::Is(LimitError::Zero) },
    Row { spec: &THICKNESS, value: 1_000.000_000_000_1, want: Want::Taken(1000.0) },
    Row { spec: &THICKNESS, value: 1_000.000_001, want: Want::Above },
    Row { spec: &OFFSET, value: -500.000_000_000_1, want: Want::Taken(-500.0) },
    Row { spec: &COUNT, value: 10_000.0, want: Want::Taken(10_000.0) },
    Row { spec: &COUNT, value: 10_001.0, want: Want::Above },
    Row { spec: &TURN, value: 0.0, want: Want::Taken(0.0) },
    Row { spec: &TURN, value: -360.0, want: Want::Taken(-360.0) },
    Row { spec: &TURN, value: 400.0, want: Want::Above },
];

/// The name of a variant; the match lists every variant, so a new one does not compile until a row reaches it.
fn variant(error: &LimitError) -> &'static str {
    match error {
        LimitError::Below(_) => "Below",
        LimitError::Above(_) => "Above",
        LimitError::Zero => "Zero",
        LimitError::NotWhole => "NotWhole",
        LimitError::NotFinite => "NotFinite",
    }
}

/// The value spec a row writes.
fn spec_of(spec: &Spec) -> Option<ValueSpec> {
    let range = Range::new(spec.min..=spec.max)?;
    Some(ValueSpec { quantity: spec.quantity, range, number: spec.number, zero: spec.zero })
}

#[test]
fn every_row_of_the_judge_table_gives_its_outcome_and_every_limit_error_is_reached() {
    let mut reached = BTreeSet::new();
    for row in ROWS {
        let spec = spec_of(row.spec).unwrap();
        let got = spec.judge(row.value);
        assert_eq!(got, wanted(row, &spec), "{} judged by {spec:?}", row.value);
        if let Err(error) = got {
            reached.insert(variant(&error));
        }
    }
    assert_eq!(reached, BTreeSet::from(["Below", "Above", "Zero", "NotWhole", "NotFinite"]));
}

#[test]
fn every_limit_error_is_said_as_a_refusal_with_its_own_key() {
    let mut keys = BTreeSet::new();
    for row in ROWS {
        let Err(error) = wanted(row, &spec_of(row.spec).unwrap()) else { continue };
        assert_eq!(error.tone(), Tone::Refusal, "{error:?}");
        let MessageKey::Builtin(key) = error.phrase().key else { panic!("{error:?} is said by a plugin key") };
        keys.insert(key.as_str());
    }
    assert_eq!(
        keys,
        BTreeSet::from([
            "cmd-value-out-of-range",
            "cmd-value-zero",
            "cmd-value-whole",
            "error-expr-not-a-number",
            "value-above-max",
            "value-below-min",
        ])
    );
}

/// Two ends of a range, and whether they make one.
struct Ends {
    min: f64,
    max: f64,
    makes_range: bool,
}

const ENDS: &[Ends] = &[
    Ends { min: 0.0, max: 1.0, makes_range: true },
    Ends { min: 1.0, max: 1.0, makes_range: true },
    Ends { min: f64::NEG_INFINITY, max: 0.0, makes_range: true },
    Ends { min: 2.0, max: 1.0, makes_range: false },
    Ends { min: f64::NAN, max: 1.0, makes_range: false },
    Ends { min: 0.0, max: f64::NAN, makes_range: false },
];

#[test]
fn a_range_is_made_only_of_ordered_ends() {
    for ends in ENDS {
        assert_eq!(Range::new(ends.min..=ends.max).is_some(), ends.makes_range, "{} .. {}", ends.min, ends.max);
    }
}

/// A number of a quantity in a style, and how it is shown.
struct Shown {
    style: NumberStyle,
    quantity: Quantity,
    value: f64,
    digits: Option<&'static str>,
    unit: Option<&'static str>,
}

/// `count` decimals.
const fn decimals(count: u8) -> Decimals {
    match Decimals::new(count) {
        Some(decimals) => decimals,
        None => panic!("decimals out of range"),
    }
}

/// The factory style: two decimals of each.
const MM2: NumberStyle = NumberStyle { length_decimals: decimals(2), angle_decimals: decimals(2) };

const SHOWN: &[Shown] = &[
    // Trailing zeros are left out, as the released program left them: 40, 12.5, 12.75 at two decimals.
    Shown { style: MM2, quantity: Quantity::Length, value: 40.0, digits: Some("40"), unit: Some("unit-mm-suffix") },
    Shown { style: MM2, quantity: Quantity::Length, value: 12.5, digits: Some("12.5"), unit: Some("unit-mm-suffix") },
    Shown { style: MM2, quantity: Quantity::Length, value: 12.75, digits: Some("12.75"), unit: Some("unit-mm-suffix") },
    Shown {
        style: MM2,
        quantity: Quantity::Length,
        value: 12.345,
        digits: Some("12.35"),
        unit: Some("unit-mm-suffix"),
    },
    Shown { style: MM2, quantity: Quantity::Length, value: -0.004, digits: Some("0"), unit: Some("unit-mm-suffix") },
    Shown {
        style: NumberStyle { length_decimals: decimals(0), angle_decimals: decimals(2) },
        quantity: Quantity::Length,
        value: 12.5,
        digits: Some("12"),
        unit: Some("unit-mm-suffix"),
    },
    // a length is shown in millimetres in every style, as the released program showed it
    Shown {
        style: NumberStyle { length_decimals: decimals(3), angle_decimals: decimals(2) },
        quantity: Quantity::Length,
        value: 25.4,
        digits: Some("25.4"),
        unit: Some("unit-mm-suffix"),
    },
    Shown { style: MM2, quantity: Quantity::Angle, value: 22.5, digits: Some("22.5"), unit: Some("unit-deg-suffix") },
    Shown {
        style: NumberStyle { length_decimals: decimals(2), angle_decimals: decimals(0) },
        quantity: Quantity::Angle,
        value: 45.6,
        digits: Some("46"),
        unit: Some("unit-deg-suffix"),
    },
    Shown { style: MM2, quantity: Quantity::Angle, value: -90.0, digits: Some("-90"), unit: Some("unit-deg-suffix") },
    Shown { style: MM2, quantity: Quantity::Count, value: 6.0, digits: Some("6"), unit: None },
    Shown { style: MM2, quantity: Quantity::Ratio, value: 1.0 / 3.0, digits: Some("0.33"), unit: None },
    Shown { style: MM2, quantity: Quantity::Scale, value: 25.4, digits: Some("25.4"), unit: None },
    Shown { style: MM2, quantity: Quantity::Feed, value: 750.0, digits: Some("750"), unit: Some("unit-feed-suffix") },
    Shown {
        style: MM2,
        quantity: Quantity::Turns,
        value: 12.25e3,
        digits: Some("12250"),
        unit: Some("unit-turns-suffix"),
    },
    Shown {
        style: MM2,
        quantity: Quantity::Time,
        value: 83.46,
        digits: Some("83.5"),
        unit: Some("unit-seconds-suffix"),
    },
    Shown { style: MM2, quantity: Quantity::Plain, value: -0.0001, digits: Some("0"), unit: None },
    Shown { style: MM2, quantity: Quantity::Plain, value: f64::NAN, digits: None, unit: None },
    Shown { style: MM2, quantity: Quantity::Length, value: f64::INFINITY, digits: None, unit: None },
];

#[test]
fn format_value_shows_digits_and_unit_by_quantity_in_every_style() {
    for row in SHOWN {
        let got = format_value(&row.style, row.quantity, row.value);
        let want =
            row.digits.map(|digits| DisplayNumber { digits: digits.to_owned(), unit_key: row.unit.map(Key::new) });
        assert_eq!(got, want, "{:?} {:?} {}", row.style, row.quantity, row.value);
    }
}

/// A time and the digits of the clock it is shown in.
struct Clock {
    seconds: f64,
    digits: &'static str,
}

#[test]
fn a_time_of_the_clock_is_minutes_and_seconds_with_the_hours_before_them() {
    let rows = [
        Clock { seconds: 0.0, digits: "0:00" },
        Clock { seconds: 7.99, digits: "0:07" },
        Clock { seconds: 59.999, digits: "0:59" },
        Clock { seconds: 60.0, digits: "1:00" },
        Clock { seconds: 3599.0, digits: "59:59" },
        Clock { seconds: 3725.0, digits: "1:02:05" },
        Clock { seconds: 360_000.0, digits: "100:00:00" },
    ];
    for row in rows {
        let time = std::time::Duration::from_secs_f64(row.seconds);
        assert_eq!(qymcad_value::clock_digits(time), row.digits, "{} s", row.seconds);
    }
}

/// A typed text and the number it comes to, in the stored unit.
struct Typed {
    text: &'static str,
    value: f64,
}

const TYPED: &[Typed] = &[
    Typed { text: "1in", value: 25.4 },
    Typed { text: "25.4mm", value: 25.4 },
    Typed { text: "2.5cm", value: 25.0 },
    Typed { text: "0.1m", value: 100.0 },
    Typed { text: "1 in", value: 25.4 },
    Typed { text: "1in + 1mm", value: 26.4 },
    Typed { text: "2*1in", value: 50.8 },
    Typed { text: "-(1in)", value: -25.4 },
    Typed { text: "30deg", value: 30.0 },
    Typed { text: "30\u{b0}", value: 30.0 },
    Typed { text: "12", value: 12.0 },
];

#[test]
fn a_typed_number_with_a_unit_comes_to_the_stored_unit() {
    let none: std::collections::BTreeMap<qymcad_value::Ident, f64> = std::collections::BTreeMap::new();
    for row in TYPED {
        let formula = qymcad_value::Formula::parse(row.text).unwrap_or_else(|e| panic!("{}: {e:?}", row.text));
        let got = formula.eval(&none).unwrap_or_else(|e| panic!("{}: {e:?}", row.text));
        assert!((got - row.value).abs() < 1e-9, "{} -> {got}, want {}", row.text, row.value);
    }
}

#[test]
fn a_word_after_a_number_that_is_no_unit_is_still_refused() {
    for text in ["1 foo", "2 mm1", "3inch"] {
        assert!(qymcad_value::Formula::parse(text).is_err(), "{text}");
    }
}
