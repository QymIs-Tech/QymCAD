//! The number conversions of the readers and writers, each checked: a vertex index read as a float, and a colour
//! channel. A coordinate written in single precision is `qymcad_math::single`.

use qymcad_value::{CountRange, count_of};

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
