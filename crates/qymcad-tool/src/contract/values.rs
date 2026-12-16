//! The values a contract point types into a field, generated from the spec the field is judged by: the numbers of its
//! range that must be taken ([`value_sweep`]) and the texts that must be refused at the field ([`bad_texts`]). The one
//! job owned here: what "every value of a field" and "every bad text" mean is written once, from the field's
//! [`ValueSpec`], so no contract lists them by hand and no field is checked with its typical value alone.

use qymcad_value::{NumberKind, Quantity, ValueSpec, ZeroRule};

use crate::Naming;

/// How far past an end of its range a number typed as refused stands, as a share of the size of that end and at
/// least one whole unit: far enough that the judge's tolerance at the end (`tol::VALUE`) never takes it back in.
const PAST_END: f64 = 0.1;

/// The part of a step between two whole numbers a fraction lands on: half, which no rounding of the judge takes for
/// a whole number.
const HALF: f64 = 0.5;

/// A name no document holds: the text of a name with no value.
pub const NO_SUCH_NAME: &str = "nosuchvalue";

/// The name a field's value is given when its formula reads that same name: the text of a circle.
pub const CIRCLE_NAME: &str = "circlevalue";

/// A number of a field's range that must be taken, and where in the range it stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SweptValue {
    /// The number.
    pub value: f64,
    /// Where it stands.
    pub at: SweepAt,
}

/// Where a number swept stands in its field's range.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SweepAt {
    /// The lowest number taken.
    Low,
    /// The highest number taken.
    High,
    /// Zero, where zero is taken.
    Zero,
    /// A fraction past the typical value, where fractions are taken.
    Fraction,
}

/// THE NUMBERS OF A FIELD'S RANGE THAT MUST BE TAKEN: the low end and the high end where they are finite, zero where
/// zero is taken and lies in the range, and a fraction half a unit past the typical value where fractions are taken
/// and it lies in the range. Every number returned is one the spec's own judge takes, so a number the field refuses
/// is a fault of the field, not of the sweep.
#[must_use]
pub fn value_sweep(spec: &ValueSpec, typical: f64) -> Vec<SweptValue> {
    let mut wanted = vec![
        SweptValue { value: spec.range.min(), at: SweepAt::Low },
        SweptValue { value: spec.range.max(), at: SweepAt::High },
    ];
    if matches!(spec.zero, ZeroRule::Takes | ZeroRule::Point) {
        wanted.push(SweptValue { value: 0.0, at: SweepAt::Zero });
    }
    if spec.number == NumberKind::Real {
        wanted.push(SweptValue { value: typical + HALF, at: SweepAt::Fraction });
    }
    let mut swept: Vec<SweptValue> = Vec::new();
    for one in wanted {
        let Ok(taken) = spec.judge(one.value) else { continue };
        if !swept.iter().any(|kept| kept.value.total_cmp(&taken).is_eq()) {
            swept.push(SweptValue { value: taken, at: one.at });
        }
    }
    swept
}

/// A text that must be refused at its field, and what it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadText {
    /// The text typed.
    pub text: String,
    /// What it is.
    pub kind: BadKind,
    /// The name typed into the field's name row with it (a circle names the value its formula reads); `None` for
    /// every other text.
    pub named: Option<String>,
}

/// What a bad text is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BadKind {
    /// Nothing: Enter says the field waits for a value.
    Empty,
    /// Letters that name nothing.
    Letters,
    /// The words of a number that is none.
    NotANumber,
    /// The word of an infinity: no finite number, as the released contract typed it.
    Infinity,
    /// A number with two points: no number, as the released contract typed it.
    BrokenNumber,
    /// A number with a unit of another quantity than the field's written after it: a degree after a length, a
    /// millimetre after an angle or a count. A unit of the field's own quantity is taken (`40 mm` in a length).
    Unit,
    /// A division by zero: not a finite number.
    DividedByZero,
    /// Below the low end of the range.
    BelowLow,
    /// Above the high end of the range.
    AboveHigh,
    /// Zero, where zero builds nothing.
    Zero,
    /// A fraction, where only whole numbers are taken.
    Fraction,
    /// A name with no value.
    UnknownName,
    /// A formula that reads the very value it gives.
    Circle,
}

/// THE TEXTS A FIELD MUST REFUSE: the ones every number field refuses whatever its range (nothing, letters, the words
/// of no number and of an infinity, a number with two points, a division by zero, a name with no value; a decimal
/// comma is a number, `1,5` is 1.5), then those its spec refuses (a unit of
/// another quantity written after the number, past each finite end, zero where refused, a fraction where only whole
/// numbers are taken), and a circle where the field can be named. `spec` is `None` for a field judged by the operation
/// alone (a joint's drive, a length or an angle by the kind of joint): its quantity and range texts are left out.
#[must_use]
pub fn bad_texts(spec: Option<&ValueSpec>, naming: Naming, typical: f64) -> Vec<BadText> {
    let plain = |text: &str, kind: BadKind| BadText { text: text.to_owned(), kind, named: None };
    let mut texts = vec![
        plain("", BadKind::Empty),
        plain("abc", BadKind::Letters),
        plain("NaN", BadKind::NotANumber),
        plain("inf", BadKind::Infinity),
        plain("1..2", BadKind::BrokenNumber),
        plain("1/0", BadKind::DividedByZero),
        BadText { text: format!("{NO_SUCH_NAME} + 1"), kind: BadKind::UnknownName, named: None },
    ];
    if let Some(spec) = spec {
        let other = match spec.quantity {
            Quantity::Length => "deg",
            Quantity::Angle
            | Quantity::Count
            | Quantity::Ratio
            | Quantity::Share
            | Quantity::Scale
            | Quantity::Feed
            | Quantity::Turns
            | Quantity::Time
            | Quantity::Plain => "mm",
        };
        let typed = shown_text(Some(spec), typical);
        texts.push(BadText { text: format!("{typed} {other}"), kind: BadKind::Unit, named: None });
        let min = spec.range.min();
        let max = spec.range.max();
        let past = |end: f64| (end.abs() * PAST_END).max(1.0);
        if min.is_finite() {
            texts.push(BadText { text: shown_text(Some(spec), min - past(min)), kind: BadKind::BelowLow, named: None });
        }
        if max.is_finite() {
            texts.push(BadText {
                text: shown_text(Some(spec), max + past(max)),
                kind: BadKind::AboveHigh,
                named: None,
            });
        }
        if spec.zero == ZeroRule::Refused && min <= 0.0 && max >= 0.0 {
            texts.push(plain("0", BadKind::Zero));
        }
        if spec.number == NumberKind::Whole {
            texts.push(BadText { text: number_text(typical + HALF), kind: BadKind::Fraction, named: None });
        }
    }
    if naming.has_row() {
        texts.push(BadText {
            text: format!("{CIRCLE_NAME} + 1"),
            kind: BadKind::Circle,
            named: Some(CIRCLE_NAME.to_owned()),
        });
    }
    texts
}

/// The number `value` of a field judged by `spec` as a person types it there: in the unit the field is shown in
/// ([`qymcad_value::shown_per_stored`]), so the share 0.5 is typed `50`; as it is stored where no spec is known.
#[must_use]
pub fn shown_text(spec: Option<&ValueSpec>, value: f64) -> String {
    number_text(value * spec.map_or(1.0, |spec| qymcad_value::shown_per_stored(spec.quantity)))
}

/// A number as a person types it: the shortest text that reads back as the same number.
#[must_use]
pub fn number_text(value: f64) -> String {
    format!("{value}")
}
