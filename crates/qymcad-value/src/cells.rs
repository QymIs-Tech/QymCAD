//! The checked float -> integer casts of the program: a cell of a coordinate grid ([`grid_cell`]) and a count
//! typed as a formula ([`count_of`]).
//!
//! A float cast with `as` saturates silently: NaN becomes 0 and 1e300 becomes `i64::MAX`, and a neighbour of that
//! cell (`cell + 1`) overflows. Reported behaviour: a grid of a mesh took `floor() as i64` and then walked
//! `cell - 1 ..= cell + 1`, which overflowed for coordinates past about 1e15; a grid over an empty contour box,
//! whose corners were infinite, overflowed the same way. Every float -> integer conversion goes through
//! one of these two doors, which refuse what has no integer.

use qymcad_math::tol;

/// The largest integer below which every integer is a float (2^53). A cell index within it is exact, and its
/// neighbours stay three decades away from overflowing an `i64`.
const EXACT_INTEGER: f64 = 9_007_199_254_740_992.0;

/// The side of a cell of a coordinate grid: a finite size above zero. The fields are private: every `CellSide` went
/// through [`CellSide::new`], so [`grid_cell`] never divides by zero, by a negative size or by NaN.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct CellSide {
    size: f64,
}

impl CellSide {
    /// The cell of side one: the whole numbers, for a float -> integer conversion.
    pub const UNIT: CellSide = CellSide { size: 1.0 };

    /// A cell of side `size`. None when the size is not a finite number above zero.
    #[must_use]
    pub const fn new(size: f64) -> Option<CellSide> {
        if size.is_finite() && size > 0.0 { Some(CellSide { size }) } else { None }
    }

    /// The size of the side.
    #[must_use]
    pub const fn size(self) -> f64 {
        self.size
    }
}

/// The index of the cell of side `cell` that holds `coordinate`: `floor(coordinate / cell)`.
///
/// None when the coordinate is not finite or lies past [`tol::MAX_COORD`] (no geometry of the program does), or when
/// the index is past 2^53, where floats stop counting whole numbers one by one.
#[must_use]
pub fn grid_cell(coordinate: f64, cell: CellSide) -> Option<i64> {
    if !coordinate.is_finite() || coordinate.abs() > tol::MAX_COORD.mm {
        return None;
    }
    let index = (coordinate / cell.size).floor();
    (index.abs() <= EXACT_INTEGER).then(|| whole_to_i64(index))
}

/// A whole float within 2^53 as an integer.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "the one float -> integer cast of the program: the caller passes a whole number within 2^53, which an \
              i64 holds exactly; std offers no TryFrom<f64> for i64"
)]
fn whole_to_i64(whole: f64) -> i64 {
    whole as i64
}

/// A count as a float, for a mean, a share or a step: THE one conversion of a count into a number. A count past
/// `u32::MAX` is taken as `u32::MAX`; counts of the program (vertices, triangles, pieces, letters, sides) stay far
/// under it.
#[must_use]
pub fn real(count: usize) -> f64 {
    u32::try_from(count).map_or(f64::from(u32::MAX), f64::from)
}

/// A count or a place as a `u32`, held at `u32::MAX` past it: THE one narrowing of a count for a record, a report or a
/// buffer of the graphics card, whose counts are `u32`.
#[must_use]
pub fn count32<T>(count: T) -> u32
where
    u32: TryFrom<T>,
{
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// The counts a field takes, both ends included: pattern copies, polygon sides, thread starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CountRange {
    /// The fewest taken.
    pub min: u32,
    /// The most taken.
    pub max: u32,
}

/// The count a formula's value stands for: the nearest whole number, halves away from zero.
///
/// None when the value is not finite or its nearest whole number lies outside `range`. A count is never clamped
/// into the range: a pattern of 4,000,000,000 copies is refused, not built with the most copies taken.
#[must_use]
pub fn count_of(value: f64, range: CountRange) -> Option<u32> {
    if !value.is_finite() {
        return None;
    }
    let nearest = value.round();
    let inside = nearest >= f64::from(range.min) && nearest <= f64::from(range.max);
    inside.then(|| whole_to_u32(nearest))
}

/// A span taken a step at a time: a depth in passes, a sweep in pieces of an arc.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stride {
    /// How far it runs in all.
    pub span: f64,
    /// The widest one step may be, above zero.
    pub step: f64,
}

/// THE FEWEST STEPS NO WIDER THAN `stride.step` THAT COVER `stride.span`: `ceil(span / step)`, at least one. A span a
/// whole number of steps to within [`tol::VALUE`] of the ratio takes that number: 6 mm at 2 mm is three, not four with
/// the last of 1e-15 mm.
///
/// None for a step not above zero, a number not finite, or more steps than `range` takes.
#[must_use]
pub fn steps_of(stride: Stride, range: CountRange) -> Option<u32> {
    if stride.step.is_nan() || stride.step <= 0.0 {
        return None;
    }
    let whole = (stride.span / stride.step - tol::VALUE).ceil().max(1.0);
    count_of(whole, range)
}

/// A whole float within the range of `u32` as an integer.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the checked float -> count cast: the caller passes a whole number between two u32 values, which a u32 \
              holds exactly; std offers no TryFrom<f64> for u32"
)]
fn whole_to_u32(whole: f64) -> u32 {
    whole as u32
}
