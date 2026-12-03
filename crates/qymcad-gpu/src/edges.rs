//! THE EDGES OF A FRAME ON THE CARD: the scene's edges within the budget ([`edge_budget`]), every picked one first and
//! thicker (the widths of [`VIEW_NUMBERS`]), as one instance per straight piece, in the frame of its body. The one job
//! owned here: the instances, made again only when the blocks shown, the picked edges, the budget or the palette
//! change, and laid in runs of one body each, carried by where the body stands on the card - the camera moves none of
//! them, a body dragged moves only the placement of its run, the shader projects.

use std::collections::BTreeMap;

use qymcad_math::{Placement, Point3};
use qymcad_raster::{EdgeLook, VIEW_NUMBERS};
use qymcad_scene::{EdgeKey, EdgeSource, Emphasis, Scene, SegmentBudget, edge_budget};
use qymcad_scheme::{Palette, Role};

use crate::GpuDevice;
use crate::numbers::Bytes;
use crate::overlays::packed;
use crate::pipelines::EDGE_STRIDE;

/// What the instances were made from.
#[derive(Clone, Debug, PartialEq)]
struct EdgesOf {
    source: EdgeSource,
    picked: Vec<EdgeKey>,
    budget: SegmentBudget,
    palette: u64,
}

/// The edges a frame drew and left out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct EdgeCount {
    /// Edges drawn.
    pub(crate) drawn: u32,
    /// Edges the budget left out.
    pub(crate) left_out: u32,
    /// Straight pieces drawn: the instances.
    pub(crate) segments: u32,
}

/// The instances of the edges on the card.
#[derive(Debug, Default)]
pub(crate) struct EdgeBuffer {
    buffer: Option<wgpu::Buffer>,
    room: u64,
    made: Option<EdgesOf>,
    count: EdgeCount,
    runs: Vec<EdgeRun>,
}

/// The instances of the edges of one body, one after another: the first, how many, and the body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EdgeRun {
    /// The first instance.
    pub(crate) first: u32,
    /// How many.
    pub(crate) count: u32,
    /// The first edge of the run: the item whose body they are drawn on is its item.
    first_edge: EdgeKey,
}

/// What the edges of a frame are made from.
#[derive(Clone, Copy)]
pub(crate) struct EdgeAsk<'a> {
    /// The scene.
    pub(crate) scene: &'a Scene,
    /// Which edges.
    pub(crate) look: EdgeLook<'a>,
    /// The colours.
    pub(crate) palette: &'a Palette,
}

/// The two ends of a straight piece of an edge.
#[derive(Clone, Copy)]
struct Ends {
    from: Point3,
    to: Point3,
}

/// One straight piece of an edge, written as an instance.
fn segment(out: &mut Bytes, ends: Ends, pen: Pen) {
    for end in [ends.from, ends.to] {
        out.f32(qymcad_math::single(end.x));
        out.f32(qymcad_math::single(end.y));
        out.f32(qymcad_math::single(end.z));
    }
    out.f32(pen.points);
    out.u32(pen.colour);
}

/// The width and the colour an edge is drawn with.
#[derive(Clone, Copy)]
struct Pen {
    points: f32,
    colour: u32,
}

/// The pen of a role of the palette at a width in points.
fn pen(palette: &Palette, role: Role, points: f32) -> Pen {
    Pen { points, colour: packed(palette.colour(role)) }
}

impl EdgeBuffer {
    /// The instances of a frame on the card: kept when they were made from the same, made and written otherwise.
    pub(crate) fn write(&mut self, gpu: &GpuDevice, ask: &EdgeAsk<'_>) -> EdgeCount {
        let EdgeLook::On { picked, budget } = ask.look else {
            self.made = None;
            self.count = EdgeCount::default();
            self.runs.clear();
            return self.count;
        };
        let of = EdgesOf {
            source: ask.scene.edge_source(),
            picked: picked.to_vec(),
            budget,
            palette: ask.palette.fingerprint(),
        };
        if self.made.as_ref() == Some(&of) {
            return self.count;
        }
        let draw = edge_budget(ask.scene, picked, budget);
        let mut out = Bytes::default();
        let mut segments = 0_u32;
        self.runs.clear();
        for drawn in &draw.edges {
            let key = drawn.edge.key();
            match self.runs.last_mut() {
                Some(run) if run.first_edge.item == key.item => {}
                Some(_) | None => self.runs.push(EdgeRun { first: segments, count: 0, first_edge: key }),
            }
            let pen = match drawn.emphasis {
                Emphasis::Picked => {
                    pen(ask.palette, Role::Selected, qymcad_math::single(VIEW_NUMBERS.lines.picked_edge_points))
                }
                Emphasis::Idle => pen(ask.palette, Role::EdgeIdle, qymcad_math::single(VIEW_NUMBERS.lines.edge_points)),
            };
            for pair in drawn.edge.points().windows(2) {
                let (Some(from), Some(to)) = (pair.first(), pair.get(1)) else { continue };
                segment(&mut out, Ends { from: *from, to: *to }, pen);
                segments = segments.saturating_add(1);
                if let Some(run) = self.runs.last_mut() {
                    run.count = run.count.saturating_add(1);
                }
            }
        }
        let bytes = out.done();
        let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        if size > self.room || self.buffer.is_none() {
            let room = size.max(EDGE_STRIDE);
            self.buffer = Some(gpu.device().create_buffer(&wgpu::BufferDescriptor {
                label: Some("qymcad-edges"),
                size: room,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            self.room = room;
        }
        if let Some(buffer) = &self.buffer
            && !bytes.is_empty()
        {
            gpu.queue().write_buffer(buffer, 0, &bytes);
        }
        self.count = EdgeCount { drawn: qymcad_value::count32(draw.edges.len()), left_out: draw.left_out, segments };
        self.made = Some(of);
        self.count
    }

    /// The instances, when there are any.
    pub(crate) fn instances(&self) -> Option<&wgpu::Buffer> {
        self.buffer.as_ref().filter(|_| self.count.segments > 0)
    }

    /// The runs of the instances, one body each.
    pub(crate) fn runs(&self) -> &[EdgeRun] {
        &self.runs
    }

    /// Where the body of each run stands in `scene`, in the order of the runs: what the card carries each run by.
    pub(crate) fn worlds(&self, scene: &Scene) -> Vec<Placement> {
        let stands: BTreeMap<_, Placement> = scene.items().iter().map(|item| (item.item(), item.world())).collect();
        self.runs.iter().map(|run| stands.get(&run.first_edge.item).copied().unwrap_or(Placement::IDENTITY)).collect()
    }
}
