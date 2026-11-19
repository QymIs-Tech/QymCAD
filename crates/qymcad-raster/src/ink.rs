//! The colour the raster carries from a vertex to a pixel: standard RGB shares 0..1, premultiplied by the coverage,
//! in `f32` so the weights of a triangle mix it without the steps of bytes. The one job owned here: mix, lay over and
//! turn into a pixel.

use qymcad_math::Rgb;

use crate::Rgba8;
use crate::picture::byte;

/// A colour on its way to a pixel, premultiplied.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub(crate) struct Ink {
    pub(crate) r: f32,
    pub(crate) g: f32,
    pub(crate) b: f32,
    pub(crate) a: f32,
}

impl Ink {
    /// Nothing.
    pub(crate) const NONE: Ink = Ink { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };

    /// An opaque colour.
    pub(crate) fn opaque(colour: Rgb) -> Ink {
        Ink { r: share(colour.r), g: share(colour.g), b: share(colour.b), a: 1.0 }
    }

    /// A colour covering `alpha` of a pixel, 0..1.
    pub(crate) fn covering(colour: Rgb, alpha: f32) -> Ink {
        Ink::opaque(colour).times(alpha.clamp(0.0, 1.0))
    }

    /// Every channel, the coverage with them, scaled by `k`: the ink laid over a share of the pixel.
    pub(crate) fn times(self, k: f32) -> Ink {
        Ink { r: self.r * k, g: self.g * k, b: self.b * k, a: self.a * k }
    }

    /// The sum of two inks.
    pub(crate) fn plus(self, other: Ink) -> Ink {
        Ink { r: self.r + other.r, g: self.g + other.g, b: self.b + other.b, a: self.a + other.a }
    }

    /// This ink laid over `under`: `top + under * (1 - top_alpha)`.
    pub(crate) fn over(self, under: Ink) -> Ink {
        self.plus(under.times(1.0 - self.a.clamp(0.0, 1.0)))
    }

    /// The colour moved `share` of the way towards `towards`, the coverage kept.
    pub(crate) fn towards(self, towards: Rgb, share: f32) -> Ink {
        let to = Ink::opaque(towards).times(self.a);
        Ink {
            r: self.r + (to.r - self.r) * share,
            g: self.g + (to.g - self.g) * share,
            b: self.b + (to.b - self.b) * share,
            a: self.a,
        }
    }

    /// The pixel, each channel rounded: weights that add up to one only to the float leave 254.99, and cut down that
    /// made a point of an opaque body see-through and half a step darker.
    pub(crate) fn pixel(self) -> Rgba8 {
        let channel = |v: f32| byte(f64::from(v) * 255.0);
        Rgba8 { r: channel(self.r), g: channel(self.g), b: channel(self.b), a: channel(self.a) }
    }
}

/// A byte as a share 0..1.
fn share(value: u8) -> f32 {
    f32::from(value) / 255.0
}
