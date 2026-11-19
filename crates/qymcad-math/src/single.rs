//! A number in single precision: the one f64 -> f32 narrowing of the program. The toolkit lays out, the graphics card
//! and the raster draw, and the binary mesh formats (STL, glTF) store in f32; the released kernel handed its lines out
//! in it, so a place taken from its snapshots is compared in the precision it was written.

/// `value` narrowed to single precision; a value past the `f32` range becomes an infinity.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "the one f64 -> f32 narrowing of the program: std offers no From, and the nearest f32 is the meaning"
)]
#[must_use]
pub fn single(value: f64) -> f32 {
    value as f32
}
