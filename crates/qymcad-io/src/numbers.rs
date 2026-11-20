//! The number conversions of the readers and writers, each checked: a vertex index read as a float, a colour
//! channel, and the three numbers of a line of a text file. A coordinate written in single precision is `qymcad_math::single`.

use std::str::{FromStr, SplitWhitespace};

use qymcad_value::{CountRange, count_of};

use crate::format::FormatId;
use crate::refusal::{FileRefusal, FileSpot};

/// The vertex index a file writes as a number: `None` unless it is a whole number from 0 to `u32::MAX`.
///
/// Reported behaviour: an index cast with `as` turned `-1` into 0 and `1.7` into 1, and the range check after it
/// passed; a fraction and a negative number name no vertex and are refused here.
pub(crate) fn whole_index(value: f64) -> Option<u32> {
    if !value.is_finite() || value.fract() != 0.0 {
        return None;
    }
    count_of(value, CountRange { min: 0, max: u32::MAX })
}

/// A place in a list as a `u32` index, `None` past it.
pub(crate) fn index_u32(place: usize) -> Option<u32> {
    u32::try_from(place).ok()
}

/// A `u32` read from a file as a place in a list (`usize` holds every `u32` on the platforms the program runs on).
pub(crate) fn place_of(index: u32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}

/// A colour channel given as a share of full (0..1, sRGB) as a byte: rounded, clamped.
pub(crate) fn channel_of_share(share: f64) -> u8 {
    let scaled = (share.clamp(0.0, 1.0) * 255.0).round();
    // A whole number in 0..=255: the conversion cannot fail; NaN clamps to NaN and gives none.
    count_of(scaled, CountRange { min: 0, max: 255 }).and_then(|v| u8::try_from(v).ok()).unwrap_or(0)
}

/// A byte as a share of full.
pub(crate) fn share_of_channel(byte: u8) -> f64 {
    f64::from(byte) / 255.0
}

/// A number a text file writes as a word: read from it, and finite or not (`NaN` and `inf` parse, and "1e39"
/// overflows a single-precision number into an infinity).
pub(crate) trait WordNumber: FromStr + Copy {
    /// Whether the number is finite.
    fn finite(self) -> bool;
}

impl WordNumber for f32 {
    fn finite(self) -> bool {
        self.is_finite()
    }
}

impl WordNumber for f64 {
    fn finite(self) -> bool {
        self.is_finite()
    }
}

/// The three numbers of a line of a text file, in the order written.
pub(crate) struct Xyz<T> {
    /// The first.
    pub(crate) x: T,
    /// The second.
    pub(crate) y: T,
    /// The third.
    pub(crate) z: T,
}

/// A number of a text file: its word and its value.
struct ReadNumber<'t, T> {
    word: &'t str,
    value: T,
}

/// The next three numbers of a line of `format` at `at`, all three read before any is judged, as the released
/// readers did: a word missing or no number is a broken line even where an earlier one is `nan`; a number that is
/// not finite is refused with its word.
pub(crate) fn xyz<T: WordNumber>(
    words: &mut SplitWhitespace<'_>,
    at: &FileSpot,
    format: FormatId,
) -> Result<Xyz<T>, FileRefusal> {
    let broken = || FileRefusal::Broken { format, at: at.clone() };
    let mut read: Vec<ReadNumber<'_, T>> = Vec::with_capacity(3);
    for _ in 0..3 {
        let word = words.next().ok_or_else(broken)?;
        let value: T = word.parse().map_err(|_| broken())?;
        read.push(ReadNumber { word, value });
    }
    if let Some(bad) = read.iter().find(|n| !n.value.finite()) {
        return Err(FileRefusal::NotFinite { format, at: at.clone(), read: bad.word.to_owned() });
    }
    let [x, y, z] = read.as_slice() else { return Err(broken()) };
    Ok(Xyz { x: x.value, y: y.value, z: z.value })
}
