//! The written form of a number in a word of G-code: how many decimals, whether trailing zeros stay, whether a whole
//! number carries its point, whether a fraction keeps its leading zero, whether a positive number carries a plus, and
//! how many digits before the point the controller reads.
//!
//! One job: a value in program units -> the digits after the letter of a word. The digits come from the fixed-precision
//! formatting of the standard library, which rounds the exact binary value, so one value gives one text on every
//! machine; the rest is string work on those digits. Not the display of a number to the person (that is
//! `qymcad_value::format_value`): a controller reads these digits, a person reads the others.

use qymcad_math::tol;
use serde::{Deserialize, Serialize};

/// The most decimals any word is written with. Six decimals of a millimetre is a nanometre, three decades under the
/// finest step a controller reads (the finest built-in one asks 3 decimals in mm and 4 in inch).
pub const MAX_DECIMALS: u8 = 6;

/// Whether the zeros at the end of the decimals stay.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Zeros {
    /// Every decimal is written: `22.000`.
    Keep,
    /// Trailing zeros are dropped: `22.5`, `22`.
    Trim,
}

/// Whether a number with no decimals left carries its point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DecimalPoint {
    /// `22.`: a controller that reads a whole number as a count of its least increment needs the point.
    Always,
    /// Only when decimals follow: `22`, `22.5`.
    WhenFraction,
}

/// Whether a number under one keeps the zero before its point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum LeadingZero {
    /// `0.5`.
    Keep,
    /// `.5`.
    Drop,
}

/// Which numbers carry a sign.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Sign {
    /// Only a negative number: `-1.5`, `1.5`.
    MinusOnly,
    /// Every number: `-1.5`, `+1.5`, `+0.000`.
    Always,
}

/// The choices of one number format, as a controller file writes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NumberSpec {
    /// How many decimals the number is rounded to, at most [`MAX_DECIMALS`].
    pub decimals: u8,
    /// Whether trailing zeros stay.
    pub zeros: Zeros,
    /// Whether a whole number carries its point.
    pub point: DecimalPoint,
    /// Whether a number under one keeps its leading zero.
    pub leading: LeadingZero,
    /// Which numbers carry a sign.
    pub sign: Sign,
    /// The most digits before the point the controller reads; none when the file names no limit.
    #[serde(default)]
    pub integer_digits: Option<u8>,
}

/// A checked number format: at most [`MAX_DECIMALS`] decimals and, when limited, at least one digit before the
/// point. Made only by [`NumberFormat::new`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NumberFormat {
    spec: NumberSpec,
}

impl NumberFormat {
    /// The format of `spec`; none when it asks more than [`MAX_DECIMALS`] decimals or a limit of no digits.
    #[must_use]
    pub fn new(spec: NumberSpec) -> Option<NumberFormat> {
        let digits_fit = spec.integer_digits.is_none_or(|digits| digits > 0);
        (spec.decimals <= MAX_DECIMALS && digits_fit).then_some(NumberFormat { spec })
    }

    /// The choices the format was made from.
    #[must_use]
    pub fn spec(self) -> NumberSpec {
        self.spec
    }

    /// The digits of `value` in this format; none when the value is not finite, lies past [`tol::MAX_COORD`], or
    /// has more digits before the point than the controller reads.
    #[must_use]
    pub fn write(self, value: f64) -> Option<String> {
        if !value.is_finite() || value.abs() > tol::MAX_COORD.mm {
            return None;
        }
        let fixed = format!("{:.*}", usize::from(self.spec.decimals), value.abs());
        let (whole, all_decimals) = fixed.split_once('.').unwrap_or((fixed.as_str(), ""));
        if self.spec.integer_digits.is_some_and(|most| whole.len() > usize::from(most)) {
            return None;
        }
        let decimals = match self.spec.zeros {
            Zeros::Keep => all_decimals,
            Zeros::Trim => all_decimals.trim_end_matches('0'),
        };
        // A value that rounds to zero is written without a minus: `-0.000` is the same place and reads as a fault.
        let rounds_to_zero = whole.bytes().chain(all_decimals.bytes()).all(|digit| digit == b'0');
        let sign = if value < 0.0 && !rounds_to_zero {
            "-"
        } else {
            match self.spec.sign {
                Sign::MinusOnly => "",
                Sign::Always => "+",
            }
        };
        let whole =
            if whole == "0" && !decimals.is_empty() && self.spec.leading == LeadingZero::Drop { "" } else { whole };
        let point = if !decimals.is_empty() || self.spec.point == DecimalPoint::Always { "." } else { "" };
        Some(format!("{sign}{whole}{point}{decimals}"))
    }

    /// One unit of the last decimal of the format: the least two places written with different digits stand apart.
    #[must_use]
    pub fn unit(self) -> f64 {
        10_f64.powi(-i32::from(self.spec.decimals))
    }

    /// `value` rounded to the decimals of the format: the place a controller goes to when told the written digits.
    /// The engine keeps this, not the exact value, as where the tool stands, so an increment or an arc centre is
    /// measured from where the controller believes the tool to be.
    #[must_use]
    pub fn rounded(self, value: f64) -> f64 {
        let scale = 10_f64.powi(i32::from(self.spec.decimals));
        (value * scale).round() / scale
    }

    /// Whether the two places of `places` are written with the same digits: the one sameness of two places of a word.
    #[must_use]
    pub fn same_digits(self, places: Places) -> Same {
        if self.write(places.old) == self.write(places.new) { Same::Yes } else { Same::No }
    }
}

/// Two values of one word: where it stood and where it goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Places {
    /// The value written before.
    pub old: f64,
    /// The value to write now.
    pub new: f64,
}

/// Whether two values are written alike.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Same {
    /// The same digits.
    Yes,
    /// Different digits.
    No,
}
