//! A BAND OF ROWS of the picture and everything laid into it: the solid triangles against the depth buffer, the floor
//! where no body is, the edges, the ghosts as one pane, the overlays. The one job owned here: the pixels of one band,
//! so bands are drawn side by side on the threads of the budget and nothing is shared but what is read.
//!
//! The depth buffer holds the camera's REVERSED depth number ([`qymcad_view::Camera::depth_ndc`]): cleared to 0,
//! nearer is larger. It is linear across the screen in both projections, so the weights of a triangle carry it
//! exactly; the graphics card holds the same number.

use qymcad_value::{CellSide, grid_cell};

use crate::ink::Ink;
use crate::marks::{Corner, DashRun, DiscFill, DiscMark, LettersMark, LineMark, Mark, ScreenTri};
use crate::{OverDepth, PixelAt};

/// A triangle whose doubled area is under this many square pixels covers no pixel centre worth a weight.
const AREA_FLOOR: f64 = 1e-9;
/// The share of its depth a fill of a face is taken in front within ([`crate::DepthNumbers::fill_slack`]).
const FILL_DEPTH_SLACK: f32 = crate::VIEW_NUMBERS.depth.fill_slack;
/// Two fragments of ghosts within this share of each other's depth are one surface: a seam of two faces is blended
/// once and does not darken.
const GHOST_SAME_DEPTH: f32 = 1e-6;

/// The rows a band covers of a picture `width` pixels across.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rows {
    /// Pixels across.
    pub(crate) width: u32,
    /// The first row.
    pub(crate) top: u32,
    /// How many rows.
    pub(crate) count: u32,
}

/// One band of the picture.
#[derive(Clone, Debug)]
pub(crate) struct Band {
    /// The rows it covers.
    pub(crate) rows: Rows,
    /// The colour of every pixel, row after row.
    pub(crate) colour: Vec<Ink>,
    /// The reversed depth of every pixel; 0 where nothing solid was drawn.
    pub(crate) depth: Vec<f32>,
}

/// A pixel a primitive covers: where it is in the band and the weights of the triangle's corners there.
#[derive(Clone, Copy, Debug)]
struct Fragment {
    index: usize,
    weights: Weights,
    z: f32,
}

/// The weights of a triangle's three corners at a point; they add up to one.
#[derive(Clone, Copy, Debug)]
struct Weights {
    first: f64,
    second: f64,
    third: f64,
}

impl Weights {
    fn ink(self, corners: &[Corner; 3]) -> Ink {
        let [a, b, c] = corners;
        if a.ink == b.ink && b.ink == c.ink {
            return a.ink;
        }
        a.ink
            .times(qymcad_math::single(self.first))
            .plus(b.ink.times(qymcad_math::single(self.second)))
            .plus(c.ink.times(qymcad_math::single(self.third)))
    }
}

/// A point of the picture, in pixels.
#[derive(Clone, Copy, Debug)]
struct At {
    x: f64,
    y: f64,
}

impl Corner {
    /// Twice the signed area of the triangle of this corner, `to` and `p`.
    fn edge(&self, to: &Corner, p: At) -> f64 {
        (to.x - self.x) * (p.y - self.y) - (to.y - self.y) * (p.x - self.x)
    }
}

/// The whole pixel at or below a coordinate already held inside the picture.
fn floor_index(value: f64) -> u32 {
    grid_cell(value.max(0.0), CellSide::UNIT).and_then(|v| u32::try_from(v).ok()).unwrap_or(0)
}

/// A run of whole pixels, both ends included.
#[derive(Clone, Copy, Debug)]
struct PixelRun {
    first: u32,
    last: u32,
}

/// A span of coordinates `low..high` as whole pixels within `first..=last`; `None` when it lies outside.
fn pixels_within(span: Span, within: PixelRun) -> Option<PixelRun> {
    let Span { low, high } = span;
    let first = f64::from(within.first);
    let last = f64::from(within.last);
    if !low.is_finite() || !high.is_finite() || high < first || low > last + 1.0 {
        return None;
    }
    let from = floor_index(low.max(first)).max(within.first);
    let to = floor_index(high.min(last)).min(within.last);
    (from <= to).then_some(PixelRun { first: from, last: to })
}

impl Rows {
    /// The columns, both ends included; `None` for a picture of no width.
    fn columns(self) -> Option<PixelRun> {
        (self.width > 0).then(|| PixelRun { first: 0, last: self.width - 1 })
    }

    /// The rows, both ends included; `None` for a band of no rows.
    fn lines(self) -> Option<PixelRun> {
        (self.count > 0).then(|| PixelRun { first: self.top, last: self.top.saturating_add(self.count - 1) })
    }

    /// The pixels of the band a box of coordinates reaches.
    fn reach(self, area: Area) -> Option<Reach> {
        let columns = pixels_within(area.across, self.columns()?)?;
        let lines = pixels_within(area.down, self.lines()?)?;
        Some(Reach { columns, lines })
    }

    /// The place of a pixel of the picture in the band.
    fn index(self, pixel: PixelAt) -> usize {
        let row = u64::from(pixel.row.saturating_sub(self.top));
        usize::try_from(row * u64::from(self.width) + u64::from(pixel.column)).unwrap_or(usize::MAX)
    }

    /// Every pixel centre of the band `tri` covers, either winding, with its weights and depth.
    fn fragments(self, tri: &ScreenTri, mut each: impl FnMut(Fragment)) {
        let [one, two, three] = &tri.corners;
        let area = one.edge(two, At { x: three.x, y: three.y });
        if area.abs() < AREA_FLOOR {
            return;
        }
        let across = Span { low: one.x.min(two.x).min(three.x) - 0.5, high: one.x.max(two.x).max(three.x) + 0.5 };
        let down = Span { low: one.y.min(two.y).min(three.y) - 0.5, high: one.y.max(two.y).max(three.y) + 0.5 };
        let Some(reach) = self.reach(Area { across, down }) else { return };
        let inv = 1.0 / area;
        for row in reach.lines.first..=reach.lines.last {
            let py = f64::from(row) + 0.5;
            for column in reach.columns.first..=reach.columns.last {
                let px = f64::from(column) + 0.5;
                let weights = Weights {
                    first: two.edge(three, At { x: px, y: py }) * inv,
                    second: three.edge(one, At { x: px, y: py }) * inv,
                    third: one.edge(two, At { x: px, y: py }) * inv,
                };
                if weights.first < 0.0 || weights.second < 0.0 || weights.third < 0.0 {
                    continue;
                }
                let depth = weights.first * f64::from(one.z)
                    + weights.second * f64::from(two.z)
                    + weights.third * f64::from(three.z);
                each(Fragment { index: self.index(PixelAt { column, row }), weights, z: qymcad_math::single(depth) });
            }
        }
    }
}

/// A span of coordinates.
#[derive(Clone, Copy, Debug)]
struct Span {
    low: f64,
    high: f64,
}

/// A box of coordinates: the span across and the span down.
#[derive(Clone, Copy, Debug)]
struct Area {
    across: Span,
    down: Span,
}

/// The pixels a primitive reaches in a band.
#[derive(Clone, Copy, Debug)]
struct Reach {
    columns: PixelRun,
    lines: PixelRun,
}

impl Band {
    /// A band over `rows`, every pixel `ground` and nothing in depth.
    pub(crate) fn new(rows: Rows, ground: Ink) -> Band {
        let count = usize::try_from(u64::from(rows.width) * u64::from(rows.count)).unwrap_or(0);
        Band { rows, colour: vec![ground; count], depth: vec![0.0; count] }
    }

    /// Lays `ink` over pixel `index`.
    fn lay(&mut self, index: usize, ink: Ink) {
        if let Some(colour) = self.colour.get_mut(index) {
            *colour = ink.over(*colour);
        }
    }

    /// THE SOLID PASS: each triangle written where it stands nearer than what is there.
    pub(crate) fn solid(&mut self, tris: &[&ScreenTri]) {
        let rows = self.rows;
        for tri in tris {
            rows.fragments(tri, |f| {
                if let Some(depth) = self.depth.get_mut(f.index)
                    && f.z > *depth
                {
                    *depth = f.z;
                    if let Some(colour) = self.colour.get_mut(f.index) {
                        *colour = f.weights.ink(&tri.corners).over(*colour);
                    }
                }
            });
        }
    }

    /// THE FLOOR laid where no solid body is: it lies behind every body, seen from above or from below. `floor` is
    /// the band's own rows of the picture of the floor.
    pub(crate) fn floor(&mut self, floor: &[Ink]) {
        for ((colour, depth), ink) in self.colour.iter_mut().zip(&self.depth).zip(floor) {
            if *depth <= 0.0 && ink.a > 0.0 {
                *colour = ink.over(*colour);
            }
        }
    }

    /// THE GHOST PASS: the see-through triangles over the solid ones, a ghost seen as ITS NEAREST SURFACE only - one
    /// pane of glass over what stands behind it. First the nearest ghost depth of every pixel is found (solid bodies
    /// still hide a ghost), then only the fragments at that depth are blended, once. Every face blended over the others
    /// made a mess of layers: the walls of a hole through a ghost, and the faces behind them, heaped up darker.
    pub(crate) fn ghosts(&mut self, tris: &[&ScreenTri]) {
        if tris.is_empty() {
            return;
        }
        let rows = self.rows;
        let mut nearest = vec![0.0_f32; self.depth.len()];
        for tri in tris {
            rows.fragments(tri, |f| {
                let solid = self.depth.get(f.index).copied().unwrap_or(f32::MAX);
                if let Some(near) = nearest.get_mut(f.index)
                    && f.z > solid
                    && f.z > *near
                {
                    *near = f.z;
                }
            });
        }
        for tri in tris {
            rows.fragments(tri, |f| {
                let Some(near) = nearest.get_mut(f.index) else { return };
                if *near <= 0.0 || f.z < *near - GHOST_SAME_DEPTH * near.abs() {
                    return;
                }
                // Blended once: a second face at the same depth, a seam, does not darken it.
                *near = 0.0;
                if let Some(colour) = self.colour.get_mut(f.index) {
                    *colour = f.weights.ink(&tri.corners).over(*colour);
                }
            });
        }
    }

    /// A line, its coverage laid over what is there; one hidden behind nearer bodies is drawn only where it stands in
    /// front of them.
    pub(crate) fn line(&mut self, line: &LineMark) {
        let dx = line.to.x - line.from.x;
        let dy = line.to.y - line.from.y;
        let length_sq = dx * dx + dy * dy;
        let length = length_sq.sqrt();
        let grow = line.width * 0.5 + 1.0;
        let x = Span { low: line.from.x.min(line.to.x) - grow, high: line.from.x.max(line.to.x) + grow };
        let y = Span { low: line.from.y.min(line.to.y) - grow, high: line.from.y.max(line.to.y) + grow };
        let Some(reach) = self.rows.reach(Area { across: x, down: y }) else { return };
        for row in reach.lines.first..=reach.lines.last {
            let py = f64::from(row) + 0.5;
            // Only the columns of this row within `grow` of the line: the piece of it between `py - grow` and
            // `py + grow`, widened by `grow`. Walking the whole box of the line cost a long diagonal its box in pixels:
            // the bands of a turned frame, 887 x 686 pixels, took 25.8 ms of the processors on the empty view (the
            // outlines of the base planes) and 28.1 ms on the sheet of a sketch; this way 19.1 ms and 23.5 ms, the
            // pictures the same to the bit.
            let Some(columns) = row_columns(&RowOfLine { line, py, grow }, reach.columns) else { continue };
            for column in columns.first..=columns.last {
                let px = f64::from(column) + 0.5;
                let t = if length_sq > 0.0 {
                    (((px - line.from.x) * dx + (py - line.from.y) * dy) / length_sq).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let off = (px - (line.from.x + dx * t)).hypot(py - (line.from.y + dy * t));
                let cover = (line.width * 0.5 + 0.5 - off).clamp(0.0, 1.0);
                if cover <= 0.0 || !dashed_on(line.dash, t * length) {
                    continue;
                }
                let index = self.rows.index(PixelAt { column, row });
                let z = f64::from(line.from.z) + (f64::from(line.to.z) - f64::from(line.from.z)) * t;
                let hidden = match line.depth {
                    OverDepth::Hidden => self.depth.get(index).is_some_and(|d| f64::from(*d) > z),
                    OverDepth::OnTop => false,
                };
                if !hidden {
                    self.lay(index, line.ink.times(qymcad_math::single(cover)));
                }
            }
        }
    }

    /// An overlay primitive.
    pub(crate) fn mark(&mut self, mark: &Mark) {
        match mark {
            Mark::Fill { tri, depth } => self.fill(tri, *depth),
            Mark::Line(line) => self.line(line),
            Mark::Disc(disc) => self.disc(disc),
            Mark::Letters(letters) => self.letters(letters),
        }
    }

    /// A triangle blended over what is there.
    fn fill(&mut self, tri: &ScreenTri, depth: OverDepth) {
        let rows = self.rows;
        rows.fragments(tri, |f| {
            let solid = self.depth.get(f.index).copied().unwrap_or(0.0);
            let hidden = match depth {
                OverDepth::Hidden => f.z < solid - FILL_DEPTH_SLACK * solid.abs(),
                OverDepth::OnTop => false,
            };
            if !hidden && let Some(colour) = self.colour.get_mut(f.index) {
                *colour = f.weights.ink(&tri.corners).over(*colour);
            }
        });
    }

    /// A disc or a ring over everything.
    fn disc(&mut self, disc: &DiscMark) {
        let grow = disc.radius + 1.0;
        let x = Span { low: disc.x - grow, high: disc.x + grow };
        let y = Span { low: disc.y - grow, high: disc.y + grow };
        let Some(reach) = self.rows.reach(Area { across: x, down: y }) else { return };
        for row in reach.lines.first..=reach.lines.last {
            for column in reach.columns.first..=reach.columns.last {
                let r = (f64::from(column) + 0.5 - disc.x).hypot(f64::from(row) + 0.5 - disc.y);
                let cover = match disc.fill {
                    DiscFill::Whole => (disc.radius + 0.5 - r).clamp(0.0, 1.0),
                    DiscFill::Ring { width } => (width * 0.5 + 0.5 - (r - disc.radius).abs()).clamp(0.0, 1.0),
                };
                if cover > 0.0 {
                    let index = self.rows.index(PixelAt { column, row });
                    self.lay(index, disc.ink.times(qymcad_math::single(cover)));
                }
            }
        }
    }

    /// A lettered caption over everything.
    fn letters(&mut self, mark: &LettersMark) {
        let size = mark.letters.size();
        let coverage = mark.letters.coverage();
        let width = i64::from(self.rows.width);
        let first = i64::from(self.rows.top);
        let end = first + i64::from(self.rows.count);
        let mut at = 0_usize;
        for row in 0..i64::from(size.height) {
            let y = i64::from(mark.top) + row;
            for column in 0..i64::from(size.width) {
                let x = i64::from(mark.left) + column;
                let cover = coverage.get(at).copied().unwrap_or(0);
                at = at.saturating_add(1);
                if cover == 0 || x < 0 || x >= width || y < first || y >= end {
                    continue;
                }
                if let Ok(index) = usize::try_from((y - first) * width + x) {
                    self.lay(index, mark.ink.times(f32::from(cover) / 255.0));
                }
            }
        }
    }
}

/// A row of pixel centres at `py` crossed by a line drawn `grow` pixels either side of it.
struct RowOfLine<'a> {
    line: &'a LineMark,
    py: f64,
    grow: f64,
}

/// The columns of `within` whose pixels on the row may be within `grow` of the line: the x the piece of the line
/// between `py - grow` and `py + grow` spans, widened by `grow`. `None` when the line passes the row by.
fn row_columns(row: &RowOfLine<'_>, within: PixelRun) -> Option<PixelRun> {
    let RowOfLine { line, py, grow } = *row;
    let dy = line.to.y - line.from.y;
    let crossed = if dy.abs() > AREA_FLOOR {
        let at = |y: f64| ((y - line.from.y) / dy).clamp(0.0, 1.0);
        let x_at = |t: f64| line.from.x + (line.to.x - line.from.x) * t;
        let one = x_at(at(py - grow));
        let two = x_at(at(py + grow));
        Span { low: one.min(two), high: one.max(two) }
    } else {
        Span { low: line.from.x.min(line.to.x), high: line.from.x.max(line.to.x) }
    };
    pixels_within(Span { low: crossed.low - grow - 0.5, high: crossed.high + grow + 0.5 }, within)
}

/// Whether the point `along` pixels into a segment lies on a dash.
fn dashed_on(dash: DashRun, along: f64) -> bool {
    match dash {
        DashRun::Solid => true,
        DashRun::Dashed { length, start } => {
            if length <= 0.0 {
                return true;
            }
            let at = (start + along) / length;
            grid_cell(at, CellSide::UNIT).is_none_or(|k| k.rem_euclid(2) == 0)
        }
    }
}

#[cfg(test)]
mod tests;
