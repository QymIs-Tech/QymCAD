//! The colour arithmetic a scheme decides: how lit a face is, how a body colour is made brighter, how a colour is
//! carried onto a light canvas, and the luminance contrast checks measure with.
//!
//! One home for the HSL conversions, so the light scheme, the body lift of the renderer and the checks read the same
//! numbers.

use qymcad_math::Rgb;
use qymcad_value::{CellSide, grid_cell};
use serde::{Deserialize, Serialize};

/// The band of lightness the greys of a light scheme are squeezed into. The ceiling stays far enough below the light
/// canvas for the difference to read; the floor keeps "the darkest" from turning into a hole of ink. A plain mirror
/// sent near-black to near-white and the colour vanished on the canvas; clamping at the ceiling glued the two darkest
/// greys together. Both were found by the legibility checks.
const GREY_FLOOR: f32 = 0.06;
/// See `GREY_FLOOR`.
const GREY_CEIL: f32 = 0.74;
/// Below this saturation a colour counts as a grey and is mirrored rather than kept in hue.
const GREY_SATURATION: f32 = 0.10;
/// How much a coloured role gains in saturation on a light canvas: a colour looks paler on white than on black.
const LIGHT_SATURATION_GAIN: f32 = 1.15;
/// The dark band coloured roles are squeezed into on a light canvas: lightness `BASE + l * SPAN`, so any colour the
/// rule derives reads on the light canvas and the differences between colours are kept.
const LIGHT_BAND_BASE: f32 = 0.30;
/// See `LIGHT_BAND_BASE`.
const LIGHT_BAND_SPAN: f32 = 0.18;
/// The spread of channels under which a colour has no hue.
const NO_HUE: f32 = 1e-6;
/// Degrees in one sector of the hue circle.
const SECTOR_DEG: f32 = 60.0;

/// How much the scheme lifts a body colour before shading it: shading is a multiplication and can only darken, so on a
/// light canvas the colour itself must be raised first.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lift {
    /// How far the lightness rises towards white, 0..=1.
    pub lighten: f32,
    /// How much the saturation rises with it, as a fraction of itself. Without it a lightened colour turns white:
    /// the lighter a colour, the closer to white it is by construction.
    pub saturate: f32,
}

/// How far a face is lit: the floor of light the scheme leaves to the darkest face, and how far the face turns
/// towards the light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lighting {
    /// The light the darkest face keeps, 0..=1.
    pub floor: f32,
    /// How far the face turns towards the light, 0..=1.
    pub turn: f32,
}

/// How lit a face is: the floor plus what remains, scaled by the turn. One formula for every painter.
#[must_use]
pub fn lit(lighting: Lighting) -> f32 {
    lighting.floor + lighting.turn.clamp(0.0, 1.0) * (1.0 - lighting.floor)
}

/// A colour made brighter, not whiter: the lightness rises with the hue kept, and the saturation rises too.
///
/// Mixing in white was tried first and the parts came out "whiter, not brighter": it knocks the saturation down, and
/// part colours are muted already (steel sits at 0.24). At zero lift the colour comes back byte for byte, without a
/// round trip through HSL, so the dark scheme shifts no body colour by a single unit.
#[must_use]
pub fn brighten(colour: Rgb, lift: Lift) -> Rgb {
    if lift.lighten <= 0.0 && lift.saturate <= 0.0 {
        return colour;
    }
    let hsl = Hsl::of(colour);
    Hsl {
        hue: hsl.hue,
        saturation: (hsl.saturation * (1.0 + lift.saturate)).min(1.0),
        lightness: hsl.lightness + (1.0 - hsl.lightness) * lift.lighten,
    }
    .rgb()
}

/// A colour multiplied by the lighting `light` in 0..=1: the shading of a face by depth. Each channel is cut down to
/// the byte below, as the painters always did, so the dark scheme shades to the same bytes.
#[must_use]
pub fn tint(colour: Rgb, light: f32) -> Rgb {
    let scale = |channel: u8| byte_below(f32::from(channel) * light);
    Rgb { r: scale(colour.r), g: scale(colour.g), b: scale(colour.b) }
}

/// A colour carried onto a light canvas. Not an inversion: an inversion turns yellow blue and makes a scheme a
/// stranger to itself.
///
/// Greys are mirrored in lightness with compression into `GREY_FLOOR`..`GREY_CEIL`, so their order is kept whole.
/// Coloured roles keep their hue, gain a little saturation, and have their lightness squeezed into a narrow dark band.
/// The rule extends to colours that do not exist yet, which is why the light scheme is derived and not typed.
#[must_use]
pub fn toward_light(colour: Rgb) -> Rgb {
    let hsl = Hsl::of(colour);
    if hsl.saturation < GREY_SATURATION {
        Hsl { lightness: GREY_FLOOR + (1.0 - hsl.lightness) * (GREY_CEIL - GREY_FLOOR), ..hsl }.rgb()
    } else {
        Hsl {
            hue: hsl.hue,
            saturation: (hsl.saturation * LIGHT_SATURATION_GAIN).min(1.0),
            lightness: LIGHT_BAND_BASE + hsl.lightness * LIGHT_BAND_SPAN,
        }
        .rgb()
    }
}

/// The relative luminance of a colour on the 0..=255 scale (Rec. 709 weights), by which light is told from dark
/// without tying a check to exact numbers.
#[must_use]
pub fn luminance(colour: Rgb) -> f32 {
    0.2126 * f32::from(colour.r) + 0.7152 * f32::from(colour.g) + 0.0722 * f32::from(colour.b)
}

/// A colour in hue (degrees), saturation and lightness (0..=1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hsl {
    /// The hue in degrees, 0..360.
    pub hue: f32,
    /// The saturation, 0..=1.
    pub saturation: f32,
    /// The lightness, 0..=1.
    pub lightness: f32,
}

impl Hsl {
    /// The HSL form of a colour.
    #[must_use]
    pub fn of(colour: Rgb) -> Hsl {
        let red = f32::from(colour.r) / 255.0;
        let green = f32::from(colour.g) / 255.0;
        let blue = f32::from(colour.b) / 255.0;
        let high = red.max(green).max(blue);
        let low = red.min(green).min(blue);
        let lightness = f32::midpoint(high, low);
        let spread = high - low;
        if spread < NO_HUE {
            return Hsl { hue: 0.0, saturation: 0.0, lightness };
        }
        let saturation = spread / (1.0 - (2.0 * lightness - 1.0).abs());
        let sector = if (high - red).abs() < NO_HUE {
            ((green - blue) / spread).rem_euclid(6.0)
        } else if (high - green).abs() < NO_HUE {
            (blue - red) / spread + 2.0
        } else {
            (red - green) / spread + 4.0
        };
        Hsl { hue: sector * SECTOR_DEG, saturation, lightness }
    }

    /// The RGB form, each channel rounded to the nearest byte.
    #[must_use]
    pub fn rgb(self) -> Rgb {
        let chroma = (1.0 - (2.0 * self.lightness - 1.0).abs()) * self.saturation;
        let sector = self.hue / SECTOR_DEG;
        let second = chroma * (1.0 - (sector.rem_euclid(2.0) - 1.0).abs());
        let base = self.lightness - chroma / 2.0;
        let lift = |channel: f32| channel_of((channel + base) * 255.0);
        let whole = grid_cell(f64::from(sector), CellSide::UNIT).unwrap_or(0);
        match whole {
            0 => Rgb { r: lift(chroma), g: lift(second), b: lift(0.0) },
            1 => Rgb { r: lift(second), g: lift(chroma), b: lift(0.0) },
            2 => Rgb { r: lift(0.0), g: lift(chroma), b: lift(second) },
            3 => Rgb { r: lift(0.0), g: lift(second), b: lift(chroma) },
            4 => Rgb { r: lift(second), g: lift(0.0), b: lift(chroma) },
            _ => Rgb { r: lift(chroma), g: lift(0.0), b: lift(second) },
        }
    }
}

/// A channel value on the 0..=255 scale, rounded and clamped into a byte.
fn channel_of(value: f32) -> u8 {
    let rounded = f64::from(value.clamp(0.0, 255.0)).round();
    grid_cell(rounded, CellSide::UNIT).and_then(|whole| u8::try_from(whole).ok()).unwrap_or(0)
}

/// A channel value on the 0..=255 scale, cut down to the byte below and clamped.
fn byte_below(value: f32) -> u8 {
    let clamped = f64::from(value.clamp(0.0, 255.0));
    grid_cell(clamped, CellSide::UNIT).and_then(|whole| u8::try_from(whole).ok()).unwrap_or(0)
}
