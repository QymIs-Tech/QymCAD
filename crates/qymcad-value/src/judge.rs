//! What a value field takes, declared once beside the field, and the one judge of a number against it.
//!
//! The field, Apply, the rebuild and the file reader ask the same [`ValueSpec::judge`], so a number refused at one
//! of them is refused at all of them with the same words. Reported behaviour: a pattern count took 2 as its lowest
//! value when the tool was new and 1 when it was reopened; a thickness of -30 was taken by a field whose limits were
//! written at the widget and refused nowhere else.

use std::ops::RangeInclusive;

use qymcad_math::tol;
use qymcad_phrase::{Arg, Measure, Phrase, Precision, Said, Tone, key};
use serde::{Deserialize, Serialize};

/// What a number measures. The unit shown after it and the digits it is shown with follow from this, never from
/// the words of a field's caption.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Quantity {
    /// A length in millimetres.
    Length,
    /// An angle in degrees.
    Angle,
    /// A count of things: instances, sides, starts.
    Count,
    /// A ratio of two quantities of one kind (a gear ratio, the shoulder of a conic).
    Ratio,
    /// A share of a whole, held as 0 to 1 (the place of a point along an edge, the ends of a span of it): shown in per
    /// cent, and typed so with `%` written after the number (`50 %` is 0.5); a bare number is the share itself.
    Share,
    /// A scale factor applied to a size.
    Scale,
    /// A feed in millimetres a minute: how fast a cutter goes through the material.
    Feed,
    /// A speed of a spindle in turns a minute.
    Turns,
    /// A time in seconds.
    Time,
    /// A number with no unit.
    Plain,
}

/// Whether a value takes fractions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NumberKind {
    /// Any number.
    Real,
    /// Whole numbers only (a count).
    Whole,
}

/// Whether zero is a value of a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ZeroRule {
    /// Zero is taken.
    Takes,
    /// Zero is refused: an offset or a thickness of zero builds nothing.
    Refused,
    /// Zero is taken as a point, below the range: a rounding brought to nothing at a vertex; any other number holds
    /// to the range.
    Point,
}

/// An inclusive range of numbers, `min <= max`. The fields are private: every `Range` went through [`Range::new`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    min: f64,
    max: f64,
}

/// What a value field takes: its quantity, its range, whether it is whole, whether zero is a value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ValueSpec {
    /// What the number measures.
    pub quantity: Quantity,
    /// The numbers taken, both ends included.
    pub range: Range,
    /// Whether fractions are taken.
    pub number: NumberKind,
    /// Whether zero is taken.
    pub zero: ZeroRule,
}

/// Why a number is not a value of a field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LimitError {
    /// Below the lowest value taken: the range taken.
    Below(Range),
    /// Above the highest value taken: the range taken.
    Above(Range),
    /// Zero, where zero builds nothing.
    Zero,
    /// A fraction, where only whole numbers are taken.
    NotWhole,
    /// Not a finite number.
    NotFinite,
}

impl Range {
    /// The numbers of `ends`, both included (`min..=max`). None when the start is above the end or either is not a
    /// number; an infinite end is taken, for a field with no bound on that side.
    #[must_use]
    pub fn new(ends: RangeInclusive<f64>) -> Option<Range> {
        let (min, max) = ends.into_inner();
        (min <= max).then_some(Range { min, max })
    }

    /// The lowest value taken.
    #[must_use]
    pub const fn min(self) -> f64 {
        self.min
    }

    /// The highest value taken.
    #[must_use]
    pub const fn max(self) -> f64 {
        self.max
    }
}

impl ZeroRule {
    /// What the rule says of `value` where it is zero within [`tol::VALUE`]: refused, taken as zero, or nothing - the
    /// range judges it - and nothing for any other number.
    fn at_zero(self, value: f64) -> Option<Result<f64, LimitError>> {
        if value.abs() > tol::VALUE {
            return None;
        }
        match self {
            ZeroRule::Refused => Some(Err(LimitError::Zero)),
            ZeroRule::Point => Some(Ok(0.0)),
            ZeroRule::Takes => None,
        }
    }
}

impl ValueSpec {
    /// THE NUMBER `value` HELD TO THIS SPEC, for a gesture that moves a number (a handle dragged, a step of a row):
    /// a number past an end of the range is that end, and zero where zero is a point ([`ZeroRule::Point`]: a radius at
    /// a vertex brought down to nothing) is zero, below the range. What is typed is judged ([`ValueSpec::judge`]), not
    /// held: a number typed past an end is refused in words.
    #[must_use]
    pub fn held(&self, value: f64) -> f64 {
        // zero is a point below the range: a number inside it, or past its upper end, is held to it as any other
        if self.zero == ZeroRule::Point && value <= tol::VALUE && self.range.min > tol::VALUE {
            return 0.0;
        }
        value.clamp(self.range.min, self.range.max)
    }

    /// The number `value` judged against this spec: the value itself when it is taken.
    ///
    /// The checks run in a fixed order, so one number gets one answer: not finite, then zero, then a fraction, then
    /// the range. Zero under [`ZeroRule::Point`] is taken as zero, below the range. Zero, whole numbers and the range
    /// ends are compared within [`tol::VALUE`], so a formula that lands a rounding off its intent (`0.1*30` is 4e-15
    /// off 3) is taken: a whole number is returned rounded, and a number within the tolerance outside an end is
    /// returned as that end.
    ///
    /// # Errors
    ///
    /// The first [`LimitError`] the number meets, in the order above.
    pub fn judge(&self, value: f64) -> Result<f64, LimitError> {
        if !value.is_finite() {
            return Err(LimitError::NotFinite);
        }
        if let Some(said) = self.zero.at_zero(value) {
            return said;
        }
        let value = match self.number {
            NumberKind::Real => value,
            NumberKind::Whole if (value - value.round()).abs() <= tol::VALUE => value.round(),
            NumberKind::Whole => return Err(LimitError::NotWhole),
        };
        if value < self.range.min - tol::VALUE {
            return Err(LimitError::Below(self.range));
        }
        if value > self.range.max + tol::VALUE {
            return Err(LimitError::Above(self.range));
        }
        Ok(value.clamp(self.range.min, self.range.max))
    }
}

/// A bound of a range, as a number argument of a phrase. The bound has no quantity of its own, so it is shown with
/// three digits, enough for every bound the program declares.
fn bound(value: f64) -> Arg {
    Arg::Number(Measure { value, precision: Precision::Thousandths })
}

impl Said for LimitError {
    fn phrase(&self) -> Phrase {
        match *self {
            // past either end of a range with two, the words name both, as the released field said them; a range
            // open at its other end names the one it has
            LimitError::Below(range) | LimitError::Above(range) if range.min.is_finite() && range.max.is_finite() => {
                Phrase::new(key!("cmd-value-out-of-range")).with("lo", bound(range.min)).with("hi", bound(range.max))
            }
            LimitError::Below(range) => Phrase::new(key!("value-below-min")).with("min", bound(range.min)),
            LimitError::Above(range) => Phrase::new(key!("value-above-max")).with("max", bound(range.max)),
            LimitError::Zero => Phrase::new(key!("cmd-value-zero")),
            LimitError::NotWhole => Phrase::new(key!("cmd-value-whole")),
            LimitError::NotFinite => Phrase::new(key!("error-expr-not-a-number")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            LimitError::Below(_)
            | LimitError::Above(_)
            | LimitError::Zero
            | LimitError::NotWhole
            | LimitError::NotFinite => Tone::Refusal,
        }
    }
}
