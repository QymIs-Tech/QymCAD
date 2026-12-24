//! THE OVERLAYS A BODY MAY HIDE, ON THE CARD: the marks of the one layout of the overlays
//! ([`qymcad_raster::lay_overlays`]) that are hidden where a body stands in front ([`OverDepth::Hidden`]), written as
//! instances of lines and vertices of triangles in pixels, with the camera's reversed depth number at each end. The
//! one job owned here: those marks put on the card for the frame, so the card tests their depth against its own
//! bodies; the marks drawn over everything are painted by the window over the picture, but the fills under a kept list
//! ([`crate::kept`]), written here too.
//!
//! The card lays out nothing: the layout is the raster's, the very marks the processor draws.

use qymcad_math::Rgb;
use qymcad_raster::{LaidMark, LaidOverlays, MarkDash, MarkPoint, OverDepth, PixelGrid, VIEW_NUMBERS};
use qymcad_view::Camera;

use crate::GpuDevice;
use crate::numbers::Bytes;

/// The bytes of one straight piece of a line: both ends (x, y in pixels and the depth), the width in pixels, the
/// colour, the length of a dash and where the piece starts in its dashes, pixels.
pub(crate) const MARK_LINE_STRIDE: u64 = 40;
/// The bytes of one corner of a filled triangle: x, y in pixels and the depth, the colour, the coverage.
pub(crate) const MARK_FILL_STRIDE: u64 = 20;
/// A fill's depth is raised by this share before it is compared with the bodies' ([`qymcad_raster::DepthNumbers`]).
const FILL_SLACK: f32 = VIEW_NUMBERS.depth.fill_slack;

/// What the marks of a frame were written as.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct MarkCount {
    /// Straight pieces of lines: the instances of the line pipeline.
    pub(crate) lines: u32,
    /// Corners of filled triangles: the vertices of the fill pipeline.
    pub(crate) corners: u32,
}

/// What the marks of a frame are written from.
#[derive(Clone, Copy)]
pub(crate) struct MarkAsk<'a> {
    /// The laid overlays of the frame.
    pub(crate) laid: &'a LaidOverlays,
    /// The camera they were laid for.
    pub(crate) camera: &'a Camera,
    /// How the pixels of the frame lie over the camera's viewport.
    pub(crate) grid: PixelGrid,
    /// Which of the marks: those a body may hide, or those over everything the card draws under a kept list
    /// ([`qymcad_raster::MarksAsked::UnderKept`]), put before every depth.
    pub(crate) over: OverDepth,
}

/// The depth number nearest to the eye: a mark over everything passes every test of depth there.
const NEAREST: f32 = 1.0;

/// One growing buffer of the card.
#[derive(Debug, Default)]
pub(crate) struct Grown {
    buffer: Option<wgpu::Buffer>,
    room: u64,
}

impl Grown {
    /// `bytes` written at the start of the buffer, made larger first when they do not fit.
    pub(crate) fn write(&mut self, gpu: &GpuDevice, bytes: &[u8], least: u64, label: &'static str) {
        let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        if size > self.room || self.buffer.is_none() {
            let room = size.max(least);
            self.buffer = Some(gpu.device().create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: room,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            self.room = room;
        }
        if let Some(buffer) = &self.buffer
            && !bytes.is_empty()
        {
            gpu.queue().write_buffer(buffer, 0, bytes);
        }
    }

    /// The buffer, once anything was written.
    pub(crate) fn buffer(&self) -> Option<&wgpu::Buffer> {
        self.buffer.as_ref()
    }
}

/// The marks of the overlays of one depth, on the card.
#[derive(Debug, Default)]
pub(crate) struct MarkBuffers {
    lines: Grown,
    fills: Grown,
    count: MarkCount,
}

/// The colour of a mark or an edge as the shader reads it: a byte a channel, the last how much of a pixel it covers.
pub(crate) fn packed(colour: Rgb, cover: f32) -> u32 {
    let share = f64::from(cover.clamp(0.0, 1.0)) * f64::from(u8::MAX);
    let covered = qymcad_value::grid_cell(share.round(), qymcad_value::CellSide::UNIT)
        .and_then(|cell| u32::try_from(cell).ok())
        .unwrap_or_default();
    u32::from(colour.r) | (u32::from(colour.g) << 8) | (u32::from(colour.b) << 16) | (covered << 24)
}

/// A point of the screen in pixels of the frame, with its depth.
fn corner(out: &mut Bytes, grid: PixelGrid, camera: &Camera, point: MarkPoint, depth: f32) {
    let at = grid.pixel(camera, point.at);
    out.f32(qymcad_math::single(at.x));
    out.f32(qymcad_math::single(at.y));
    out.f32(depth);
}

/// The dashes of a piece in pixels: the length of a dash (0 for a solid line) and where the piece starts in them.
#[derive(Clone, Copy)]
struct DashPx {
    length: f64,
    start: f64,
}

impl MarkBuffers {
    /// The marks of `ask`, written to the card for this frame.
    pub(crate) fn write(&mut self, gpu: &GpuDevice, ask: &MarkAsk<'_>) -> MarkCount {
        let grid = ask.grid;
        let scale = grid.mean();
        let mut lines = Bytes::default();
        let mut fills = Bytes::default();
        let mut count = MarkCount::default();
        let seen = |depth: f32| if ask.over == OverDepth::OnTop { NEAREST } else { depth };
        for mark in ask.laid.marks.iter().filter(|m| m.depth() == ask.over) {
            match mark {
                LaidMark::Line(line) => {
                    corner(&mut lines, grid, ask.camera, line.from, seen(line.from.depth));
                    corner(&mut lines, grid, ask.camera, line.to, seen(line.to.depth));
                    lines.f32(qymcad_math::single(line.width * scale));
                    lines.u32(packed(line.colour, line.cover));
                    let dash = match line.dash {
                        MarkDash::Solid => DashPx { length: 0.0, start: 0.0 },
                        MarkDash::Dashed { length, start } => DashPx { length: length * scale, start: start * scale },
                    };
                    lines.f32(qymcad_math::single(dash.length));
                    lines.f32(qymcad_math::single(dash.start));
                    count.lines = count.lines.saturating_add(1);
                }
                LaidMark::Fill(fill) => {
                    for point in fill.corners {
                        corner(&mut fills, grid, ask.camera, point, seen(point.depth * (1.0 + FILL_SLACK)));
                        fills.u32(packed(fill.colour, 1.0));
                        fills.f32(fill.cover);
                    }
                    count.corners = count.corners.saturating_add(3);
                }
                LaidMark::Disc(_) | LaidMark::Text(_) => {}
            }
        }
        self.lines.write(gpu, &lines.done(), MARK_LINE_STRIDE, "qymcad-mark-lines");
        self.fills.write(gpu, &fills.done(), MARK_FILL_STRIDE, "qymcad-mark-fills");
        self.count = count;
        count
    }

    /// The instances of the lines, when there are any.
    pub(crate) fn lines(&self) -> Option<&wgpu::Buffer> {
        self.lines.buffer.as_ref().filter(|_| self.count.lines > 0)
    }

    /// The corners of the fills, when there are any.
    pub(crate) fn fills(&self) -> Option<&wgpu::Buffer> {
        self.fills.buffer.as_ref().filter(|_| self.count.corners > 0)
    }
}
