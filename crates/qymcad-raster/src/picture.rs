//! THE PICTURE: pixels of a known size, its PNG both ways and its one downscale rule. The one job owned here is "a
//! picture as bytes", so the thumbnail of a part, a picture of the view, the report's screenshot and every check read
//! and write one shape.
//!
//! Pixels are standard RGB with alpha, PREMULTIPLIED: a pixel half covered by black over nothing is `(0, 0, 0, 128)`,
//! and laying one picture over another is `top + under * (1 - top_alpha)`. A PNG stores straight alpha; the
//! conversion is made at the file's edge, both ways.

use image::{ExtendedColorType, ImageEncoder, ImageFormat};
use qymcad_value::{CellSide, grid_cell};

use crate::PictureRefused;

/// The most pixels a picture holds: 16 million, a 4K frame drawn twice over, about 64 MB of colour and as much of
/// depth. A larger ask is a mistake of the caller and is refused before anything is allocated.
pub const MAX_PIXELS: u64 = 16_000_000;

/// The size of a picture in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PixelSize {
    /// Pixels across.
    pub width: u32,
    /// Pixels down.
    pub height: u32,
}

impl PixelSize {
    /// How many pixels the picture holds.
    #[must_use]
    pub fn pixels(self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }

    /// The size as counts, when it holds at least one pixel and no more than [`MAX_PIXELS`].
    ///
    /// # Errors
    /// [`PictureRefused::Empty`] for a side of no pixels, [`PictureRefused::TooLarge`] past [`MAX_PIXELS`].
    pub fn checked(self) -> Result<Counted, PictureRefused> {
        if self.width == 0 || self.height == 0 {
            return Err(PictureRefused::Empty { size: self });
        }
        if self.pixels() > MAX_PIXELS {
            return Err(PictureRefused::TooLarge { size: self, most: MAX_PIXELS });
        }
        let width =
            usize::try_from(self.width).map_err(|_| PictureRefused::TooLarge { size: self, most: MAX_PIXELS })?;
        let height =
            usize::try_from(self.height).map_err(|_| PictureRefused::TooLarge { size: self, most: MAX_PIXELS })?;
        Ok(Counted { width, height })
    }

    /// The size [`checked`](Self::checked) and holding `given` values, one a pixel.
    ///
    /// # Errors
    /// The refusals of [`checked`](Self::checked), and [`PictureRefused::Mismatch`] when `given` is not one a pixel.
    pub(crate) fn holds(self, given: usize) -> Result<(), PictureRefused> {
        if given != self.checked()?.all() {
            return Err(PictureRefused::Mismatch { size: self, given });
        }
        Ok(())
    }

    /// The size `factor` times larger on each side, held at the largest `u32`.
    #[must_use]
    pub fn times(self, factor: Factor) -> PixelSize {
        PixelSize { width: self.width.saturating_mul(factor.get()), height: self.height.saturating_mul(factor.get()) }
    }
}

/// A picture's size as counts of the memory it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counted {
    /// Pixels across.
    pub width: usize,
    /// Pixels down.
    pub height: usize,
}

impl Counted {
    /// Every pixel.
    #[must_use]
    pub fn all(self) -> usize {
        self.width.saturating_mul(self.height)
    }
}

/// One pixel: standard RGB bytes and alpha, the colour premultiplied by the alpha.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Rgba8 {
    /// Red, premultiplied.
    pub r: u8,
    /// Green, premultiplied.
    pub g: u8,
    /// Blue, premultiplied.
    pub b: u8,
    /// Coverage: 0 nothing, 255 whole.
    pub a: u8,
}

impl Rgba8 {
    /// Nothing at all.
    pub const CLEAR: Rgba8 = Rgba8 { r: 0, g: 0, b: 0, a: 0 };

    /// An opaque colour.
    #[must_use]
    pub fn opaque(colour: qymcad_math::Rgb) -> Rgba8 {
        Rgba8 { r: colour.r, g: colour.g, b: colour.b, a: u8::MAX }
    }

    /// The colour without its alpha, as a file stores it: each channel divided by the coverage, rounded.
    #[must_use]
    pub fn straight(self) -> qymcad_math::Rgb {
        if self.a == 0 {
            return qymcad_math::Rgb { r: 0, g: 0, b: 0 };
        }
        let undo = |channel: u8| byte(f64::from(channel) * 255.0 / f64::from(self.a));
        qymcad_math::Rgb { r: undo(self.r), g: undo(self.g), b: undo(self.b) }
    }
}

/// A whole factor of a downscale: every `factor x factor` pixels become one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Factor {
    k: u32,
}

impl Factor {
    /// No change.
    pub const ONE: Factor = Factor { k: 1 };

    /// The factor `k`; `None` for zero, which divides nothing.
    #[must_use]
    pub fn new(k: u32) -> Option<Factor> {
        (k > 0).then_some(Factor { k })
    }

    /// The factor as a number.
    #[must_use]
    pub fn get(self) -> u32 {
        self.k
    }
}

/// A pixel of a picture: its column and its row, counted from the top left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelAt {
    /// The column, 0 at the left.
    pub column: u32,
    /// The row, 0 at the top.
    pub row: u32,
}

/// A picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    size: PixelSize,
    pixels: Vec<Rgba8>,
}

impl Picture {
    /// The picture of `size` holding `pixels`, row after row from the top left.
    ///
    /// # Errors
    /// [`PictureRefused::Empty`] or [`PictureRefused::TooLarge`] for the size, [`PictureRefused::Mismatch`] when the
    /// pixels are not one per place.
    pub fn new(size: PixelSize, pixels: Vec<Rgba8>) -> Result<Picture, PictureRefused> {
        size.holds(pixels.len())?;
        Ok(Picture { size, pixels })
    }

    /// The picture of `size` filled with one colour.
    ///
    /// # Errors
    /// As [`Picture::new`].
    pub fn filled(size: PixelSize, colour: Rgba8) -> Result<Picture, PictureRefused> {
        let counted = size.checked()?;
        Ok(Picture { size, pixels: vec![colour; counted.all()] })
    }

    /// The size.
    #[must_use]
    pub fn size(&self) -> PixelSize {
        self.size
    }

    /// The pixels, row after row from the top left.
    #[must_use]
    pub fn pixels(&self) -> &[Rgba8] {
        &self.pixels
    }

    /// The pixel at a place from the top left; `None` outside.
    #[must_use]
    pub fn at(&self, pixel: PixelAt) -> Option<Rgba8> {
        let PixelAt { column: x, row: y } = pixel;
        if x >= self.size.width || y >= self.size.height {
            return None;
        }
        let place = u64::from(y) * u64::from(self.size.width) + u64::from(x);
        usize::try_from(place).ok().and_then(|i| self.pixels.get(i)).copied()
    }

    /// The picture as a PNG file: eight bits a channel, straight alpha.
    ///
    /// # Errors
    /// [`PictureRefused::NotWritten`] when the encoder refuses (it does not for a picture this type holds).
    pub fn png(&self) -> Result<Vec<u8>, PictureRefused> {
        let mut bytes: Vec<u8> = Vec::with_capacity(self.pixels.len().saturating_mul(4));
        for pixel in &self.pixels {
            let colour = pixel.straight();
            bytes.extend_from_slice(&[colour.r, colour.g, colour.b, pixel.a]);
        }
        let mut file = Vec::new();
        image::codecs::png::PngEncoder::new(&mut file)
            .write_image(&bytes, self.size.width, self.size.height, ExtendedColorType::Rgba8)
            .map_err(|_| PictureRefused::NotWritten { size: self.size })?;
        Ok(file)
    }

    /// The picture a PNG file holds, its colour premultiplied.
    ///
    /// # Errors
    /// [`PictureRefused::Unreadable`] for bytes that are not a PNG, and the refusals of [`Picture::new`].
    pub fn from_png(file: &[u8]) -> Result<Picture, PictureRefused> {
        let image = image::load_from_memory_with_format(file, ImageFormat::Png)
            .map_err(|_| PictureRefused::Unreadable { bytes: file.len() })?
            .into_rgba8();
        let size = PixelSize { width: image.width(), height: image.height() };
        let pixels = image
            .pixels()
            .map(|p| {
                let [r, g, b, a] = p.0;
                let cover = |channel: u8| byte(f64::from(channel) * f64::from(a) / 255.0);
                Rgba8 { r: cover(r), g: cover(g), b: cover(b), a }
            })
            .collect();
        Picture::new(size, pixels)
    }

    /// THE ONE DOWNSCALE RULE: every `by x by` block of pixels becomes one, averaged in LINEAR LIGHT and premultiplied,
    /// so a thin dark line over a light ground thins and does not darken, and a pixel half covered keeps half its
    /// coverage. A side that does not divide drops its last pixels; a picture smaller than the factor keeps one pixel
    /// a side, the mean of all it has.
    #[must_use]
    pub fn downscale(&self, by: Factor) -> Picture {
        let k = by.get();
        if k == 1 {
            return self.clone();
        }
        let size = PixelSize { width: (self.size.width / k).max(1), height: (self.size.height / k).max(1) };
        let block = PixelSize { width: k.min(self.size.width), height: k.min(self.size.height) };
        let mut pixels = Vec::new();
        for y in 0..size.height {
            for x in 0..size.width {
                let mut sum = Linear::NONE;
                for dy in 0..block.height {
                    for dx in 0..block.width {
                        let at = self.at(PixelAt { column: x * k + dx, row: y * k + dy }).unwrap_or(Rgba8::CLEAR);
                        sum = sum.plus(Linear::of(at));
                    }
                }
                pixels.push(sum.scaled(1.0 / f64::from(block.width * block.height)).pixel());
            }
        }
        Picture { size, pixels }
    }
}

/// A colour in linear light, premultiplied, each channel 0..1.
#[derive(Clone, Copy, Debug)]
struct Linear {
    r: f64,
    g: f64,
    b: f64,
    a: f64,
}

impl Linear {
    const NONE: Linear = Linear { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };

    /// A pixel in linear light: its straight colour carried into linear light, then premultiplied there.
    fn of(pixel: Rgba8) -> Linear {
        let a = f64::from(pixel.a) / 255.0;
        let straight = pixel.straight();
        Linear { r: from_srgb(straight.r) * a, g: from_srgb(straight.g) * a, b: from_srgb(straight.b) * a, a }
    }

    fn plus(self, other: Linear) -> Linear {
        Linear { r: self.r + other.r, g: self.g + other.g, b: self.b + other.b, a: self.a + other.a }
    }

    fn scaled(self, k: f64) -> Linear {
        Linear { r: self.r * k, g: self.g * k, b: self.b * k, a: self.a * k }
    }

    /// Back to a pixel: unpremultiplied in linear light, carried to standard RGB, premultiplied there.
    fn pixel(self) -> Rgba8 {
        if self.a <= 0.0 {
            return Rgba8::CLEAR;
        }
        let alpha = byte(self.a * 255.0);
        let channel = |c: f64| byte(to_srgb(c / self.a) * f64::from(alpha));
        Rgba8 { r: channel(self.r), g: channel(self.g), b: channel(self.b), a: alpha }
    }
}

/// The standard RGB curve below which a channel is linear, and its slope there (IEC 61966-2-1).
const SRGB_KNEE: f64 = 0.04045;
/// See [`SRGB_KNEE`].
const SRGB_SLOPE: f64 = 12.92;
/// The knee on the linear side.
const LINEAR_KNEE: f64 = 0.003_130_8;
/// The offset and the exponent of the curve above the knee.
const SRGB_OFFSET: f64 = 0.055;
/// See [`SRGB_OFFSET`].
const SRGB_GAMMA: f64 = 2.4;

/// A standard RGB byte in linear light, 0..1.
pub(crate) fn from_srgb(value: u8) -> f64 {
    let s = f64::from(value) / 255.0;
    if s <= SRGB_KNEE { s / SRGB_SLOPE } else { ((s + SRGB_OFFSET) / (1.0 + SRGB_OFFSET)).powf(SRGB_GAMMA) }
}

/// Linear light, 0..1, as a standard RGB share, 0..1.
pub(crate) fn to_srgb(linear: f64) -> f64 {
    let l = linear.clamp(0.0, 1.0);
    if l <= LINEAR_KNEE { l * SRGB_SLOPE } else { (1.0 + SRGB_OFFSET) * l.powf(1.0 / SRGB_GAMMA) - SRGB_OFFSET }
}

/// A channel 0..255 as a byte, rounded and held in range.
pub(crate) fn byte(value: f64) -> u8 {
    let held = value.clamp(0.0, 255.0).round();
    grid_cell(held, CellSide::UNIT).and_then(|whole| u8::try_from(whole).ok()).unwrap_or(0)
}
