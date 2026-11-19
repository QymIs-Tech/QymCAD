//! THE PIXELS OF A PICTURE OVER THE CAMERA'S VIEWPORT. The one job owned here: how many pixels of a picture stand in a
//! logical point across and down, and a point of the screen as a place of the picture, so the processor's raster and
//! the graphics card put a laid mark on the same pixel.

use qymcad_view::{Camera, ScreenPoint};

use crate::PixelSize;

/// How the pixels of a picture lie over the camera's viewport.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PixelGrid {
    /// Pixels per logical point across.
    pub(crate) x: f64,
    /// Pixels per logical point down.
    pub(crate) y: f64,
}

/// A pixel of the picture by its column and row, counted from its top left; a whole number names the pixel's corner.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PixelPlace {
    /// The column.
    pub(crate) column: f64,
    /// The row.
    pub(crate) row: f64,
}

impl PixelGrid {
    /// The grid of a picture of `pixels` laid over the viewport of `camera`; `None` for a viewport with no width or no
    /// height, over which no pixel stands.
    #[must_use]
    pub fn of(camera: &Camera, pixels: PixelSize) -> Option<PixelGrid> {
        let viewport = camera.viewport;
        (viewport.width() > 0.0 && viewport.height() > 0.0).then(|| PixelGrid {
            x: f64::from(pixels.width) / viewport.width(),
            y: f64::from(pixels.height) / viewport.height(),
        })
    }

    /// The same number of pixels a point across and down.
    pub(crate) fn even(px_per_point: f64) -> PixelGrid {
        PixelGrid { x: px_per_point, y: px_per_point }
    }

    /// The screen point at the middle of a pixel.
    pub(crate) fn screen(self, camera: &Camera, pixel: PixelPlace) -> ScreenPoint {
        let min = camera.viewport.min;
        ScreenPoint { x: min.x + (pixel.column + 0.5) / self.x, y: min.y + (pixel.row + 0.5) / self.y }
    }

    /// Where a point of the screen lands in the picture, in pixels from its top left.
    #[must_use]
    pub fn pixel(self, camera: &Camera, at: ScreenPoint) -> ScreenPoint {
        let min = camera.viewport.min;
        ScreenPoint { x: (at.x - min.x) * self.x, y: (at.y - min.y) * self.y }
    }

    /// Pixels per logical point across.
    #[must_use]
    pub fn across(self) -> f64 {
        self.x
    }

    /// Pixels per logical point down.
    #[must_use]
    pub fn down(self) -> f64 {
        self.y
    }

    /// Pixels per logical point, the mean of the two directions: the width of a line.
    #[must_use]
    pub fn mean(self) -> f64 {
        f64::midpoint(self.x, self.y)
    }
}
