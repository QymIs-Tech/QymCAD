//! What the raster lays into a band of pixels, in pixel coordinates: triangles with a colour and a depth at each
//! corner, lines, discs and lettered captions. The one job owned here: name each primitive and the rows it touches,
//! so a band takes only what falls in it.

use std::sync::Arc;

use crate::band::Rows;
use crate::ink::Ink;
use crate::{Letters, OverDepth};

/// A corner of a triangle in the picture: x to the right and y down in pixels, the reversed depth number of the
/// camera (nearer larger), and its colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Corner {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) z: f32,
    pub(crate) ink: Ink,
}

/// A triangle in the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ScreenTri {
    pub(crate) corners: [Corner; 3],
}

/// The rows of pixels a primitive may touch, the last included.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RowSpan {
    pub(crate) top: f64,
    pub(crate) bottom: f64,
}

impl RowSpan {
    /// Whether the span meets the rows of a band.
    pub(crate) fn meets(self, rows: Rows) -> bool {
        self.bottom >= f64::from(rows.top) - 1.0 && self.top <= f64::from(rows.top.saturating_add(rows.count)) + 1.0
    }
}

impl ScreenTri {
    /// The rows it touches.
    pub(crate) fn rows(&self) -> RowSpan {
        let [a, b, c] = self.corners;
        RowSpan { top: a.y.min(b.y).min(c.y), bottom: a.y.max(b.y).max(c.y) }
    }
}

/// An end of a line in the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LinePoint {
    pub(crate) x: f64,
    pub(crate) y: f64,
    /// The reversed depth number, the point brought a hair towards the eye so a line on a face is not hidden by it.
    pub(crate) z: f32,
}

/// Where a segment stands in the dashes of its polyline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum DashRun {
    /// No dashes.
    Solid,
    /// Dashes and gaps of `length` pixels; the segment starts `start` pixels along the polyline.
    Dashed { length: f64, start: f64 },
}

/// A straight piece of a line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LineMark {
    pub(crate) from: LinePoint,
    pub(crate) to: LinePoint,
    pub(crate) ink: Ink,
    /// The width, pixels.
    pub(crate) width: f64,
    pub(crate) depth: OverDepth,
    pub(crate) dash: DashRun,
}

impl LineMark {
    /// The rows it touches.
    pub(crate) fn rows(&self) -> RowSpan {
        let reach = self.width * 0.5 + 1.0;
        RowSpan { top: self.from.y.min(self.to.y) - reach, bottom: self.from.y.max(self.to.y) + reach }
    }
}

/// Whether a disc is filled or a ring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum DiscFill {
    /// Filled.
    Whole,
    /// A ring of this width, pixels.
    Ring { width: f64 },
}

/// A disc or a ring on top of everything.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DiscMark {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) radius: f64,
    pub(crate) fill: DiscFill,
    pub(crate) ink: Ink,
}

/// A lettered caption on top of everything, its box's top left at a whole pixel.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LettersMark {
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) letters: Arc<Letters>,
    pub(crate) ink: Ink,
}

/// One primitive of the overlays, drawn in the order of the list after the scene.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Mark {
    /// A triangle blended over what is there: a fill of a face (hidden behind nearer bodies) or a piece of a glyph.
    Fill { tri: ScreenTri, depth: OverDepth },
    /// A piece of a line.
    Line(LineMark),
    /// A disc or a ring.
    Disc(DiscMark),
    /// A caption.
    Letters(LettersMark),
}

impl Mark {
    /// The rows it touches.
    pub(crate) fn rows(&self) -> RowSpan {
        match self {
            Mark::Fill { tri, .. } => tri.rows(),
            Mark::Line(line) => line.rows(),
            Mark::Disc(disc) => {
                let reach = disc.radius + 2.0;
                RowSpan { top: disc.y - reach, bottom: disc.y + reach }
            }
            Mark::Letters(mark) => {
                let top = f64::from(mark.top);
                RowSpan { top, bottom: top + f64::from(mark.letters.size().height) }
            }
        }
    }
}
