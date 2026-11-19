//! A line of text baked into a picture of coverage. The one job owned here: lay the glyphs of a face along one line
//! and say how much of each pixel they cover, so the interface can stretch the picture over a face of the view cube
//! and the caption turns and squeezes exactly as the face it lies on.

use ab_glyph::{Font, FontRef, ScaleFont, point};
use qymcad_value::{CellSide, grid_cell};

/// The margin round the letters, as a share of the height in pixels: a quarter, so a bilinear stretch of the picture
/// does not cut the outermost pixels of a stroke.
const PAD_SHARE: f32 = 0.25;

/// A line of text baked into coverage: `width x height` pixels, row after row from the top left, 0 nothing and 255
/// whole. Only the coverage is baked: the colour is the drawer's, so one picture serves a dark caption on a light
/// ground and the other way round alike.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BakedLine {
    width: usize,
    height: usize,
    coverage: Vec<u8>,
}

impl BakedLine {
    /// The width in pixels.
    #[must_use]
    pub fn width(&self) -> usize {
        self.width
    }

    /// The height in pixels.
    #[must_use]
    pub fn height(&self) -> usize {
        self.height
    }

    /// The coverage, row after row.
    #[must_use]
    pub fn coverage(&self) -> &[u8] {
        &self.coverage
    }
}

/// The line `text` in the face `face` at `px` pixels of height; `None` when the bytes do not read as a face or the
/// height is not a number above zero.
///
/// The width comes from the advances of the glyphs themselves, not from the number of letters: a picture of a fixed
/// width would stretch a short caption and squeeze a long one. Where two glyphs overlap the larger coverage is kept,
/// not the sum: a sum leaves dark patches at the joins.
#[must_use]
pub fn bake_line(face: &[u8], px: f32, text: &str) -> Option<BakedLine> {
    if !px.is_finite() || px <= 0.0 {
        return None;
    }
    let parsed = FontRef::try_from_slice(face).ok()?;
    let scaled = parsed.as_scaled(px);
    let glyphs: Vec<_> = text.chars().map(|c| parsed.glyph_id(c)).collect();
    let advance: f32 = glyphs.iter().map(|g| scaled.h_advance(*g)).sum();
    let pad = px * PAD_SHARE;
    let width = whole(advance + pad * 2.0)?.max(1);
    let height = whole(scaled.height() + pad)?.max(1);
    let mut coverage = vec![0_u8; width * height];
    let mut pen = pad;
    let baseline = pad * 0.5 + scaled.ascent();
    for glyph in &glyphs {
        let placed = glyph.with_scale_and_position(px, point(pen, baseline));
        if let Some(outline) = parsed.outline_glyph(placed) {
            let bounds = outline.px_bounds();
            let left = signed(bounds.min.x);
            let top = signed(bounds.min.y);
            outline.draw(|gx, gy, c| {
                let x = left + i64::from(gx);
                let y = top + i64::from(gy);
                let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else { return };
                if x < width && y < height {
                    let cell = &mut coverage[y * width + x];
                    *cell = (*cell).max(share_to_byte(c));
                }
            });
        }
        pen += scaled.h_advance(*glyph);
    }
    Some(BakedLine { width, height, coverage })
}

/// The pixels a length of `points` takes, rounded up; `None` past what a picture holds.
fn whole(points: f32) -> Option<usize> {
    grid_cell(f64::from(points).ceil(), CellSide::UNIT).and_then(|n| usize::try_from(n).ok())
}

/// The pixel a coordinate falls in.
fn signed(at: f32) -> i64 {
    grid_cell(f64::from(at), CellSide::UNIT).unwrap_or(0)
}

/// A coverage share `0..=1` as a byte.
fn share_to_byte(share: f32) -> u8 {
    let scaled = f64::from(share.clamp(0.0, 1.0)) * f64::from(u8::MAX);
    grid_cell(scaled.round(), CellSide::UNIT).and_then(|n| u8::try_from(n).ok()).unwrap_or(u8::MAX)
}
