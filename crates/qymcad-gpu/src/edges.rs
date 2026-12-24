//! THE EDGES OF A FRAME ON THE CARD: the scene's edges within the budget ([`edge_budget`]), every picked one first and
//! thicker (the widths of [`VIEW_NUMBERS`]), as one instance per straight piece, in the frame of its body. The one job
//! owned here: the instances, made again only when the blocks shown, the picked edges, the budget or the palette
//! change, and laid in runs of one body each, carried by where the body stands on the card - the camera moves none of
//! them, a body dragged moves only the placement of its run, the shader projects. Bodies of one shape drawn alike run
//! over the same instances: the edges of a bolt standing a hundred times are written once.

use std::collections::{BTreeMap, HashMap};

use qymcad_doc::ItemRef;
use qymcad_math::{Placement, Point3};
use qymcad_raster::{EdgeLook, VIEW_NUMBERS};
use qymcad_scene::{DrawnEdge, EdgeKey, EdgeSource, Emphasis, Scene, SegmentBudget, edge_budget};
use qymcad_scheme::{Palette, Role};

use crate::GpuDevice;
use crate::numbers::Bytes;
use crate::overlays::{Grown, packed};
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
    /// Straight pieces on the card: the instances, those of the bodies of one shape there once.
    pub(crate) pieces: u32,
}

/// The instances of the edges on the card.
#[derive(Debug, Default)]
pub(crate) struct EdgeBuffer {
    buffer: Grown,
    made: Option<EdgesOf>,
    count: EdgeCount,
    runs: Vec<EdgeRun>,
}

/// The instances the edges of one body are drawn by, one after another: the first, how many, and the body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EdgeRun {
    /// The first instance.
    pub(crate) first: u32,
    /// How many.
    pub(crate) count: u32,
    /// The item whose body they are drawn on.
    pub(crate) item: ItemRef,
}

/// What the instances of an edge are made from: its points, told by the memory the bodies of one shape share, and
/// how it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Laid {
    points: *const [Point3],
    emphasis: Emphasis,
}

/// Where the instances of a run lie.
#[derive(Clone, Copy)]
struct Span {
    first: u32,
    count: u32,
}

/// The item whose body `drawn` is an edge of.
fn item_of(drawn: &DrawnEdge) -> ItemRef {
    drawn.edge.key().item
}

/// What the instances of the edges `run` of one body are made from: the same for two bodies of one shape, their edges
/// drawn alike.
fn laid(run: &[DrawnEdge]) -> Vec<Laid> {
    let of = |drawn: &DrawnEdge| Laid { points: std::ptr::from_ref(drawn.edge.points()), emphasis: drawn.emphasis };
    run.iter().map(of).collect()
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
    Pen { points, colour: packed(palette.colour(role), 1.0) }
}

/// Writes the straight pieces of `drawn` as instances; answers how many.
fn written(out: &mut Bytes, drawn: &DrawnEdge, palette: &Palette) -> u32 {
    let lines = VIEW_NUMBERS.lines;
    let pen = match drawn.emphasis {
        Emphasis::Picked => pen(palette, Role::Selected, qymcad_math::single(lines.picked_edge_points)),
        Emphasis::Idle => pen(palette, Role::EdgeIdle, qymcad_math::single(lines.edge_points)),
    };
    let mut pieces = 0_u32;
    for pair in drawn.edge.points().windows(2) {
        let (Some(from), Some(to)) = (pair.first(), pair.get(1)) else { continue };
        segment(out, Ends { from: *from, to: *to }, pen);
        pieces = pieces.saturating_add(1);
    }
    pieces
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
        let mut pieces = 0_u32;
        // the edges of `draw` hold their points while the runs are told apart by where these lie
        let mut spans: HashMap<Vec<Laid>, Span> = HashMap::new();
        self.runs.clear();
        for run in draw.edges.chunk_by(|one, next| item_of(one) == item_of(next)) {
            let Some(item) = run.first().map(item_of) else { continue };
            let span = *spans.entry(laid(run)).or_insert_with(|| {
                let first = pieces;
                for drawn in run {
                    pieces = pieces.saturating_add(written(&mut out, drawn, ask.palette));
                }
                Span { first, count: pieces.saturating_sub(first) }
            });
            self.runs.push(EdgeRun { first: span.first, count: span.count, item });
        }
        self.buffer.write(gpu, &out.done(), EDGE_STRIDE, "qymcad-edges");
        self.count = EdgeCount { drawn: qymcad_value::count32(draw.edges.len()), left_out: draw.left_out, pieces };
        self.made = Some(of);
        self.count
    }

    /// The instances, when there are any.
    pub(crate) fn instances(&self) -> Option<&wgpu::Buffer> {
        self.buffer.buffer().filter(|_| self.count.pieces > 0)
    }

    /// The runs of the instances, one body each.
    pub(crate) fn runs(&self) -> &[EdgeRun] {
        &self.runs
    }

    /// Where the body of each run stands in `scene`, in the order of the runs: what the card carries each run by.
    pub(crate) fn worlds(&self, scene: &Scene) -> Vec<Placement> {
        let stands: BTreeMap<_, Placement> = scene.items().iter().map(|item| (item.item(), item.world())).collect();
        self.runs.iter().map(|run| stands.get(&run.item).copied().unwrap_or(Placement::IDENTITY)).collect()
    }
}
