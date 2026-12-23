//! THE CPU RENDERER: a frame of the 3D view drawn on the processor, band by band on the threads of the one budget.
//! The one job owned here: a [`FrameInput`] -> a [`Picture`], with no graphics card. It is the picture when no card
//! is there and the oracle the card's picture is checked against.
//!
//! In every band, in this order: the canvas; the solid triangles against the reversed depth buffer (bodies and the
//! caps of the section); the floor where no body stands; the edges, hidden behind nearer bodies; the overlays a body
//! may hide ([`crate::OverDepth::Hidden`]); the ghosts as one pane; the overlays over everything. Within each of the two
//! the overlays keep the order of their list. The order is the card's: it draws the first group itself and the window
//! paints the second over its picture.

use std::sync::Arc;

use qymcad_scene::BlockCache;
use qymcad_scheme::Role;
use qymcad_threads::ThreadBudget;

use crate::band::{Band, Rows};
use crate::floor::FloorGrid;
use crate::grid::PixelGrid;
use crate::ink::Ink;
use crate::marks::{LineMark, Mark, ScreenTri};
use crate::overlay_marks::overlay_marks;
use crate::prepare::{Projector, edge_lines, scene_tris};
use crate::{
    Canvas, DrawResult, DrawStats, Factor, FloorDrawn, FrameInput, Grid, Picture, PictureRefused, PixelSize, Renderer,
    Rgba8,
};

/// A band holds this many rows. Measured: a band is worth far more than the 20 us a helper thread costs to start at
/// any frame size, and a frame of 1080 rows spreads over 34 bands, enough to keep every thread of a budget busy.
const BAND_ROWS: u32 = 32;
/// How many pictures of the floor are kept: the sizes the view takes as panels and windows open and close.
const FLOORS_KEPT: usize = 4;

/// What a picture of the floor depends on: the camera, the pixels, the colours. Not the model.
#[derive(Clone, Copy, Debug, PartialEq)]
struct FloorKey {
    camera: qymcad_view::Camera,
    pixels: PixelSize,
    palette: u64,
}

/// A picture of the floor kept.
#[derive(Clone, Debug)]
struct FloorKept {
    key: FloorKey,
    inks: Arc<Vec<Ink>>,
}

/// THE CPU RENDERER. Owned by its taker; it keeps the blocks of the scene, the latest pictures of the floor and the
/// last frame drawn, and starts no thread of its own.
pub struct CpuRenderer {
    threads: ThreadBudget,
    blocks: BlockCache,
    floors: Vec<FloorKept>,
    last: Option<Picture>,
}

/// What the bands of a frame read.
struct FrameParts<'a> {
    solid: &'a [ScreenTri],
    ghosts: &'a [ScreenTri],
    edges: &'a [LineMark],
    hidden: &'a [Mark],
    on_top: &'a [Mark],
    floor: Option<&'a [Ink]>,
    ground: Ink,
    width: u32,
}

/// The work of one band: its rows and the triangles that touch them.
struct BandJob {
    rows: Rows,
    solid: Vec<usize>,
    ghosts: Vec<usize>,
}

impl CpuRenderer {
    /// A renderer drawing on the threads of `threads`.
    #[must_use]
    pub fn new(threads: ThreadBudget) -> CpuRenderer {
        CpuRenderer { blocks: BlockCache::on(threads.clone()), threads, floors: Vec::new(), last: None }
    }

    /// The picture of the floor for this frame: kept, or worked out band by band and kept; which of the two goes to
    /// `stats`.
    fn floor(
        &mut self,
        input: &FrameInput<'_>,
        grid: PixelGrid,
        stats: &mut DrawStats,
    ) -> Result<Arc<Vec<Ink>>, PictureRefused> {
        let key = FloorKey { camera: *input.camera, pixels: input.pixels, palette: input.palette.fingerprint() };
        if let Some(at) = self.floors.iter().position(|f| f.key == key) {
            let found = self.floors.remove(at);
            let inks = Arc::clone(&found.inks);
            self.floors.insert(0, found);
            stats.floor = FloorDrawn::Kept;
            return Ok(inks);
        }
        stats.floor = FloorDrawn::Made;
        let floor = FloorGrid::of(&input.camera.in_level(), input.palette, grid);
        let width = input.pixels.width;
        let bands: Vec<Rows> = bands_of(input.pixels);
        let made = self.threads.map(bands, |rows| {
            let mut inks = vec![Ink::NONE; usize::try_from(u64::from(width) * u64::from(rows.count)).unwrap_or(0)];
            let row_len = usize::try_from(width).unwrap_or(0).max(1);
            for (k, row) in inks.chunks_mut(row_len).enumerate() {
                floor.row(rows.top.saturating_add(qymcad_value::count32(k)), row);
            }
            inks
        });
        let mut inks: Vec<Ink> = Vec::with_capacity(input.pixels.checked()?.all());
        for band in made {
            inks.extend(band.map_err(|_| PictureRefused::Unfinished)?);
        }
        let inks = Arc::new(inks);
        self.floors.insert(0, FloorKept { key, inks: Arc::clone(&inks) });
        self.floors.truncate(FLOORS_KEPT);
        Ok(inks)
    }

    /// Draws a frame, or says why not.
    fn frame(&mut self, input: &FrameInput<'_>) -> Result<DrawStats, PictureRefused> {
        let counted = input.pixels.checked()?;
        let Some(grid) = PixelGrid::of(input.camera, input.pixels) else {
            return Err(PictureRefused::Empty { size: input.pixels });
        };
        let projector = Projector::new(input.camera, grid);
        let prepared = scene_tris(input, projector, &mut self.blocks, &self.threads);
        let mut stats = DrawStats {
            solid: qymcad_value::count32(prepared.tris.solid.len()),
            ghosts: qymcad_value::count32(prepared.tris.ghosts.len()),
            blocks: prepared.blocks,
            ..DrawStats::default()
        };
        if prepared.lost > 0 {
            return Err(PictureRefused::Unfinished);
        }
        let edges = edge_lines(input, projector, &mut stats);
        let laid = overlay_marks(input, grid);
        stats.overlays = laid.drawn;
        let floor = match input.floor.grid {
            Grid::Shown => Some(self.floor(input, grid, &mut stats)?),
            Grid::Hidden => None,
        };
        let ground = match input.floor.canvas {
            Canvas::Viewport => Ink::opaque(input.palette.colour(Role::ViewportBg)),
            Canvas::Thumbnail => Ink::opaque(input.palette.colour(Role::ThumbnailBg)),
            Canvas::Clear => Ink::NONE,
        };
        let parts = FrameParts {
            solid: &prepared.tris.solid,
            ghosts: &prepared.tris.ghosts,
            edges: &edges,
            hidden: &laid.hidden,
            on_top: &laid.on_top,
            floor: floor.as_deref().map(Vec::as_slice),
            ground,
            width: input.pixels.width,
        };
        let jobs = jobs_of(input.pixels, &parts);
        // Every band turns its own inks into pixels on its thread. Turned on the calling thread after the bands, the
        // 600 000 pixels of an 887 x 686 view cost 12 to 18 ms of every drawn frame, more than all the bands together
        // (about 1 ms); measured on the release build, the empty 3D view turned.
        let bands = self.threads.map(jobs, |job| {
            let band = draw_band(&parts, &job);
            band.colour.iter().map(|ink| ink.pixel()).collect::<Vec<Rgba8>>()
        });
        let mut pixels = Vec::with_capacity(counted.all());
        for band in bands {
            pixels.extend(band.map_err(|_| PictureRefused::Unfinished)?);
        }
        self.last = Some(Picture::new(input.pixels, pixels)?);
        Ok(stats)
    }
}

impl Renderer for CpuRenderer {
    fn draw(&mut self, input: &FrameInput<'_>) -> DrawResult {
        match self.frame(input) {
            Ok(stats) => DrawResult::Drawn(stats),
            Err(refused) => {
                self.last = None;
                DrawResult::Refused(refused)
            }
        }
    }

    fn read_back(&mut self, size: PixelSize) -> Option<Picture> {
        let last = self.last.as_ref()?;
        let drawn = last.size();
        if drawn == size {
            return Some(last.clone());
        }
        if size.width == 0 || size.height == 0 {
            return None;
        }
        let k = drawn.width / size.width;
        let factor = Factor::new(k)?;
        (size.times(factor) == drawn).then(|| last.downscale(factor))
    }
}

/// The bands of a picture, from the top.
fn bands_of(pixels: PixelSize) -> Vec<Rows> {
    let mut out = Vec::new();
    let mut top = 0_u32;
    while top < pixels.height {
        let rows = BAND_ROWS.min(pixels.height - top);
        out.push(Rows { width: pixels.width, top, count: rows });
        top = top.saturating_add(rows);
    }
    out
}

/// The work of every band: each triangle given to the bands its rows touch.
fn jobs_of(pixels: PixelSize, parts: &FrameParts<'_>) -> Vec<BandJob> {
    let mut jobs: Vec<BandJob> =
        bands_of(pixels).into_iter().map(|rows| BandJob { rows, solid: Vec::new(), ghosts: Vec::new() }).collect();
    for (index, tri) in parts.solid.iter().enumerate() {
        for job in touched(&mut jobs, tri, pixels) {
            job.solid.push(index);
        }
    }
    for (index, tri) in parts.ghosts.iter().enumerate() {
        for job in touched(&mut jobs, tri, pixels) {
            job.ghosts.push(index);
        }
    }
    jobs
}

/// The jobs of the bands the rows of `tri` touch.
fn touched<'j>(jobs: &'j mut [BandJob], tri: &ScreenTri, pixels: PixelSize) -> impl Iterator<Item = &'j mut BandJob> {
    let span = tri.rows();
    let last = jobs.len().saturating_sub(1);
    let band_of = |y: f64| {
        let band = qymcad_value::CellSide::new(f64::from(BAND_ROWS));
        let row = band.and_then(|side| qymcad_value::grid_cell(y.max(0.0), side)).unwrap_or(0);
        usize::try_from(row).unwrap_or(usize::MAX).min(last)
    };
    let outside = span.bottom < 0.0 || span.top > f64::from(pixels.height) || jobs.is_empty();
    let first = band_of(span.top - 1.0);
    let end = if outside { first } else { band_of(span.bottom + 1.0) + 1 };
    jobs.iter_mut().take(end).skip(first)
}

/// One band, drawn.
fn draw_band(parts: &FrameParts<'_>, job: &BandJob) -> Band {
    let mut band = Band::new(job.rows, parts.ground);
    let solid: Vec<&ScreenTri> = job.solid.iter().filter_map(|i| parts.solid.get(*i)).collect();
    band.solid(&solid);
    if let Some(floor) = parts.floor {
        let width = u64::from(parts.width);
        let from = usize::try_from(u64::from(job.rows.top) * width).unwrap_or(usize::MAX);
        let to = usize::try_from(u64::from(job.rows.top + job.rows.count) * width).unwrap_or(usize::MAX);
        if let Some(rows) = floor.get(from..to) {
            band.floor(rows);
        }
    }
    for edge in parts.edges.iter().filter(|e| e.rows().meets(job.rows)) {
        band.line(edge);
    }
    for mark in parts.hidden.iter().filter(|m| m.rows().meets(job.rows)) {
        band.mark(mark);
    }
    let ghosts: Vec<&ScreenTri> = job.ghosts.iter().filter_map(|i| parts.ghosts.get(*i)).collect();
    band.ghosts(&ghosts);
    for mark in parts.on_top.iter().filter(|m| m.rows().meets(job.rows)) {
        band.mark(mark);
    }
    band
}
