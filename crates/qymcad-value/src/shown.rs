//! THE display of a number: the digits and the unit key of a value of a quantity, as the person set them, and the
//! units a typed number may carry.
//!
//! Lengths are stored in millimetres and angles in degrees whatever the person shows them in. [`NumberStyle`] is
//! what the person sets (the unit of a length, the decimals of a length and of an angle); [`format_value`] is the
//! one place that turns a value into the digits a person reads, and [`plain_digits`] the same body for a number of
//! no quantity (a count in a message, a volume). Trailing zeros are left out as the released program left them out:
//! 40, 12.5, 12.75 at two decimals. The stored text of a number is a different job: [`crate::Formula::literal`].

use qymcad_phrase::{Key, Precision, key};
use serde::{Deserialize, Serialize};

use crate::Quantity;

/// A unit a length may be typed with right after its number (`1in`, `2.5cm`), read into millimetres; a length is shown
/// in millimetres whatever it was typed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LengthUnit {
    /// Millimetres.
    Millimetre,
    /// Centimetres.
    Centimetre,
    /// Metres.
    Metre,
    /// Inches.
    Inch,
}

impl LengthUnit {
    /// Every unit.
    pub const ALL: [LengthUnit; 4] =
        [LengthUnit::Millimetre, LengthUnit::Centimetre, LengthUnit::Metre, LengthUnit::Inch];

    /// The millimetres in one of this unit.
    #[must_use]
    pub const fn millimetres(self) -> f64 {
        match self {
            LengthUnit::Millimetre => 1.0,
            LengthUnit::Centimetre => 10.0,
            LengthUnit::Metre => 1000.0,
            LengthUnit::Inch => 25.4,
        }
    }

    /// The word typed right after a number to give it this unit (`25.4mm`, `1in`); the same in every language, as a
    /// formula is.
    #[must_use]
    pub const fn typed(self) -> &'static str {
        match self {
            LengthUnit::Millimetre => "mm",
            LengthUnit::Centimetre => "cm",
            LengthUnit::Metre => "m",
            LengthUnit::Inch => "in",
        }
    }
}

/// How many digits after the point a shown number may have, at most [`Decimals::MOST`]; trailing zeros are left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct Decimals(u8);

impl Decimals {
    /// The most decimals a number is shown with: a micrometre of a millimetre value and a hundredth of an arc second
    /// of a degree, finer than any machine a part is made on.
    pub const MOST: u8 = 6;

    /// The factory decimals of a length and of an angle.
    pub const FACTORY: Decimals = Decimals(2);

    /// `count` decimals; none above [`Decimals::MOST`].
    #[must_use]
    pub const fn new(count: u8) -> Option<Decimals> {
        if count <= Decimals::MOST { Some(Decimals(count)) } else { None }
    }

    /// The count of decimals.
    #[must_use]
    pub const fn count(self) -> u8 {
        self.0
    }
}

impl Default for Decimals {
    fn default() -> Decimals {
        Decimals::FACTORY
    }
}

impl TryFrom<u8> for Decimals {
    type Error = DecimalsError;

    fn try_from(count: u8) -> Result<Decimals, DecimalsError> {
        Decimals::new(count).ok_or(DecimalsError::TooMany { count })
    }
}

impl From<Decimals> for u8 {
    fn from(decimals: Decimals) -> u8 {
        decimals.0
    }
}

/// Why a count of decimals is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecimalsError {
    /// More than [`Decimals::MOST`].
    TooMany {
        /// The count asked.
        count: u8,
    },
}

impl std::fmt::Display for DecimalsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DecimalsError::TooMany { count } => write!(f, "{count} decimals, more than {}", Decimals::MOST),
        }
    }
}

/// How the person reads numbers: the decimals of a length and of an angle. A length is shown and typed in
/// millimetres and an angle in degrees, as the released program read them: the program has no unit of its own to
/// switch to. The factory value is two decimals of each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct NumberStyle {
    /// The decimals of a length, in millimetres.
    pub length_decimals: Decimals,
    /// The decimals of an angle, in degrees.
    pub angle_decimals: Decimals,
}

/// The catalogue key of the unit written after a number of `quantity` (millimetres, degrees); none for a number with
/// no unit.
#[must_use]
pub const fn unit_key(quantity: Quantity) -> Option<Key> {
    match quantity {
        Quantity::Length => Some(key!("unit-mm-suffix")),
        Quantity::Angle => Some(key!("unit-deg-suffix")),
        Quantity::Share => Some(key!("unit-percent-suffix")),
        Quantity::Feed => Some(key!("unit-feed-suffix")),
        Quantity::Turns => Some(key!("unit-turns-suffix")),
        Quantity::Time => Some(key!("unit-seconds-suffix")),
        Quantity::Count | Quantity::Ratio | Quantity::Scale | Quantity::Plain => None,
    }
}

/// How many of the units a number of `quantity` is shown in one stored unit holds: a hundred per cent in a whole share,
/// one for every other quantity.
#[must_use]
pub const fn shown_per_stored(quantity: Quantity) -> f64 {
    match quantity {
        Quantity::Share => 100.0,
        Quantity::Length
        | Quantity::Angle
        | Quantity::Count
        | Quantity::Ratio
        | Quantity::Scale
        | Quantity::Feed
        | Quantity::Turns
        | Quantity::Time
        | Quantity::Plain => 1.0,
    }
}

/// A number as it is shown: the digits, and the catalogue key of the unit written after them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayNumber {
    /// The digits, with a point and a sign where they belong, never `-0`, no trailing zero after the point.
    pub digits: String,
    /// The unit written after the digits; none for a number with no unit.
    pub unit_key: Option<Key>,
}

/// THE display of the number `value` of `quantity` (a length in millimetres, an angle in degrees) as `style` sets
/// it. None for a value that is not finite: every evaluated value is finite, and one that is not has no digits.
#[must_use]
pub fn format_value(style: &NumberStyle, quantity: Quantity, value: f64) -> Option<DisplayNumber> {
    if !value.is_finite() {
        return None;
    }
    let digits = match quantity {
        Quantity::Length => digits(value, style.length_decimals.count()),
        Quantity::Angle => digits(value, style.angle_decimals.count()),
        Quantity::Share => per_cent_digits(value),
        Quantity::Count
        | Quantity::Ratio
        | Quantity::Scale
        | Quantity::Feed
        | Quantity::Turns
        | Quantity::Time
        | Quantity::Plain => plain_digits(value, own_precision(quantity)),
    };
    Some(DisplayNumber { digits, unit_key: unit_key(quantity) })
}

/// THE NUMBER `value` OF `quantity` AS IT IS SHOWN: rounded to the decimals `style` gives it, by the rounding of
/// [`format_value`], so a number written into a field (a handle dragged) reads what it holds. `value` itself where it
/// is not finite.
#[must_use]
pub fn shown_value(style: &NumberStyle, quantity: Quantity, value: f64) -> f64 {
    if !value.is_finite() {
        return value;
    }
    // a share read from its own digits, not from the per cent divided back: the largest share has no per cent in a
    // float (f64::MAX x 100 is inf)
    let stored = match quantity {
        Quantity::Share => digits(value, SHARE_DECIMALS),
        Quantity::Length
        | Quantity::Angle
        | Quantity::Count
        | Quantity::Ratio
        | Quantity::Scale
        | Quantity::Feed
        | Quantity::Turns
        | Quantity::Time
        | Quantity::Plain => format_value(style, quantity, value).map(|shown| shown.digits).unwrap_or_default(),
    };
    stored.parse::<f64>().unwrap_or(value)
}

/// The decimals of a share as it is kept: its own digits to a thousandth, which is the tenth of a per cent it is shown
/// to (the share's row of `own_precision`).
const SHARE_DECIMALS: u8 = 3;

/// THE DIGITS OF A SHARE IN PER CENT: the share's own digits to a thousandth with the point moved two places right
/// in the text, not the share multiplied by 100 in a float - a share near the largest number has digits, where
/// `f64::MAX` x 100 is inf.
fn per_cent_digits(share: f64) -> String {
    let own = digits(share, SHARE_DECIMALS);
    let negative = own.starts_with('-');
    let magnitude = own.trim_start_matches('-');
    let point = magnitude.find('.').unwrap_or(magnitude.len());
    let whole = &magnitude[..point];
    let part = magnitude.get(point + 1..).unwrap_or("");
    let padded = format!("{part:0<2}");
    let integer = format!("{whole}{}", &padded[..2]);
    let integer = integer.trim_start_matches('0');
    let integer = if integer.is_empty() { "0" } else { integer };
    let fraction = padded[2..].trim_end_matches('0');
    let sign = if negative { "-" } else { "" };
    if fraction.is_empty() { format!("{sign}{integer}") } else { format!("{sign}{integer}.{fraction}") }
}

/// The digits of a number of no quantity (a count in a message, a volume, a scale factor) with `precision` digits at
/// most; the same rounding and the same trimming as [`format_value`].
#[must_use]
pub fn plain_digits(value: f64, precision: Precision) -> String {
    let decimals = match precision {
        Precision::Whole => 0,
        Precision::Tenths => 1,
        Precision::Hundredths => 2,
        Precision::Thousandths => 3,
    };
    digits(value, decimals)
}

/// A TIME OF THE CLOCK in digits: minutes and seconds, the hours before them past the first (`0:07`, `1:23`,
/// `1:02:05`), the second not over yet not counted.
#[must_use]
pub fn clock_digits(time: std::time::Duration) -> String {
    let whole = time.as_secs();
    let (hours, minutes, seconds) = (whole / 3600, whole / 60 % 60, whole % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes}:{seconds:02}") }
}

/// The digits a quantity with no setting of its own is shown with: a count whole, a ratio to two digits, a share in
/// per cent to one (laid by `per_cent_digits` from the share's own [`SHARE_DECIMALS`]), a feed, a speed and a time to
/// one, a scale and a plain number to three.
const fn own_precision(quantity: Quantity) -> Precision {
    match quantity {
        Quantity::Count => Precision::Whole,
        Quantity::Ratio => Precision::Hundredths,
        Quantity::Share | Quantity::Feed | Quantity::Turns | Quantity::Time => Precision::Tenths,
        Quantity::Length | Quantity::Angle | Quantity::Scale | Quantity::Plain => Precision::Thousandths,
    }
}

/// `value` rounded to `decimals`, trailing zeros after the point and a lone point left out, never `-0`.
fn digits(value: f64, decimals: u8) -> String {
    let places = usize::from(decimals);
    let fixed = format!("{value:.places$}");
    let trimmed = if fixed.contains('.') { fixed.trim_end_matches('0').trim_end_matches('.') } else { fixed.as_str() };
    // A minus sign on a number that rounds to zero comes from the sign of a quantity the rounding took away, and
    // reads as a fault.
    match trimmed.strip_prefix('-') {
        Some(magnitude) if magnitude.chars().all(|c| c == '0' || c == '.') => magnitude.to_owned(),
        Some(_) | None => trimmed.to_owned(),
    }
}
