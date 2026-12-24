//! The edges of the bodies shown, as polylines in the world, and the budget of edge segments a frame draws. The one job
//! owned here is "lay an edge of a body out as points" and "which edges a frame draws".

use core::f64::consts::TAU;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use qymcad_doc::{ItemRef, NameId};
use qymcad_kernel_port::{BodyVertex, EdgeEnds, EdgeLine, Junction};
use qymcad_math::{Angle, ArcSteps, Placement, Point3, tol};
use qymcad_mesh::{EdgeShape, MeshEdge};
use qymcad_value::{CellSide, grid_cell};

use crate::Scene;
use crate::block::BlockSource;

/// An edge of an item of the scene: the item it is drawn on (a body, the body of a copy of a pattern among them) and the
/// edge's topological name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EdgeKey {
    /// The item of the scene.
    pub item: ItemRef,
    /// The edge's name.
    pub name: NameId,
}

/// Whether an edge closes on itself: read off the kernel's vertices, where a closed edge has both its ends at its seam
/// ([`EdgeEnds::Both`]), never off the distance between its drawn ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EdgeClosure {
    /// It runs between two ends, each a corner.
    Open,
    /// It closes (a full circle): it has no corner, its seam is no vertex a person picks.
    Closed,
}

/// One edge of a block, laid out in the frame of its body; cut by the section into the pieces it leaves, each its own
/// edge under the same name. Whose item it is drawn on is not in it: one block draws every item of one shape.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BlockEdge {
    pub(crate) name: NameId,
    /// Shared by every item the block draws, so a card tells the edges it holds by where they lie.
    pub(crate) points: Arc<[Point3]>,
    closure: EdgeClosure,
    junction: Junction,
    shape: EdgeShape,
}

impl BlockEdge {
    /// The edge as it is drawn on `item`, carried by `world`.
    pub(crate) fn on(&self, item: ItemRef, world: Placement) -> SceneEdge {
        self.with(item, self.points.iter().map(|p| world.point(*p)).collect())
    }

    /// The edge as it is drawn on `item`, in the frame of its body.
    fn in_body(&self, item: ItemRef) -> SceneEdge {
        self.with(item, Arc::clone(&self.points))
    }

    /// The edge of `item` through `points`.
    fn with(&self, item: ItemRef, points: Arc<[Point3]>) -> SceneEdge {
        SceneEdge {
            key: EdgeKey { item, name: self.name },
            points,
            closure: self.closure,
            junction: self.junction,
            shape: self.shape,
        }
    }
}

/// One edge of an item, in the world as [`crate::SceneItem::edges`] reads it or in the frame of its body as a frame
/// draws it ([`DrawnEdge`]).
#[derive(Clone, Debug, PartialEq)]
pub struct SceneEdge {
    pub(crate) key: EdgeKey,
    pub(crate) points: Arc<[Point3]>,
    pub(crate) closure: EdgeClosure,
    pub(crate) junction: Junction,
    pub(crate) shape: EdgeShape,
}

impl SceneEdge {
    /// The edge's key.
    #[must_use]
    pub fn key(&self) -> EdgeKey {
        self.key
    }

    /// Its points, in order along it.
    #[must_use]
    pub fn points(&self) -> &[Point3] {
        &self.points
    }

    /// Whether it closes.
    #[must_use]
    pub fn closure(&self) -> EdgeClosure {
        self.closure
    }

    /// Whether it is a line, by the kind of its curve, not by how many points draw it: a straight edge is an axis a
    /// pick takes too.
    #[must_use]
    pub fn is_straight(&self) -> bool {
        self.shape == EdgeShape::Straight
    }

    /// How the faces beside it meet: a smooth junction is the tangent line of a blend, no corner of the body.
    #[must_use]
    pub fn junction(&self) -> Junction {
        self.junction
    }

    /// Its segments.
    #[must_use]
    pub fn segments(&self) -> usize {
        self.points.len().saturating_sub(1)
    }
}

/// A full circle is laid with this many segments, an arc with its share of them (at least two): the chord then stands
/// within 0.2% of the radius off the circle, `1 - cos(pi / 48)`.
const SEGMENTS_PER_TURN: u32 = 48;

/// The points of an edge of a body, in the body's own frame, where the kernel laid no curve for it: a circle the whole
/// turn round when it closes (`closure`), an arc of one through its start, middle and end, any other edge through its
/// start, middle and end (a straight one through its ends alone). A body the kernel built carries the curve of every
/// edge ([`EdgeLine`]), which is drawn instead.
pub(crate) fn edge_points(edge: &MeshEdge<NameId>, closure: EdgeClosure) -> Vec<Point3> {
    match edge.shape {
        EdgeShape::Circular(circle) => {
            let from = edge.start - circle.centre;
            let radius = from.length();
            if radius <= tol::SAME_POINT.mm {
                return vec![edge.start, edge.end];
            }
            let angle_to = |p: Point3| {
                let towards = p - circle.centre;
                let u = from * (1.0 / radius);
                let v = circle.axis.get().cross(u);
                towards.dot(v).atan2(towards.dot(u)).rem_euclid(TAU)
            };
            let sweep = match closure {
                EdgeClosure::Closed => TAU,
                EdgeClosure::Open => {
                    let end = angle_to(edge.end);
                    let middle = angle_to(edge.middle);
                    if middle <= end { end } else { end - TAU }
                }
            };
            let steps = (sweep.abs() / TAU * f64::from(SEGMENTS_PER_TURN)).ceil();
            let count = grid_cell(steps, CellSide::UNIT)
                .and_then(|n| u32::try_from(n).ok())
                .unwrap_or(SEGMENTS_PER_TURN)
                .clamp(2, SEGMENTS_PER_TURN);
            ArcSteps { centre: circle.centre, from, axis: circle.axis, sweep: Angle::radians(sweep), pieces: count }
                .points()
        }
        EdgeShape::Straight => vec![edge.start, edge.end],
        EdgeShape::Other => {
            let chord = edge.end - edge.start;
            let off = edge.middle - edge.start;
            let straight = match chord.unit() {
                Some(dir) => (off - dir.get() * off.dot(dir.get())).length() <= tol::WELD.mm,
                None => false,
            };
            if straight { vec![edge.start, edge.end] } else { vec![edge.start, edge.middle, edge.end] }
        }
    }
}

/// The edges that close on themselves: those a vertex of the kernel's listing holds both ends of.
fn closed_edges(vertices: &[BodyVertex]) -> BTreeSet<NameId> {
    vertices.iter().flat_map(|v| &v.edges).filter(|m| m.ends == EdgeEnds::Both).map(|m| m.edge).collect()
}

/// The edges of the body of `source` placed where it stands, cut by the section: each along the curve the kernel laid
/// it as, or through its ends and middle where it laid none. A seam (one face on both sides) is no edge of the body
/// and is not laid. An edge is closed where the kernel lists both its ends at one vertex, and stays closed only while
/// the section leaves it whole.
pub(crate) fn place_edges(source: &BlockSource<'_>) -> Vec<BlockEdge> {
    let BlockSource { built, lines, vertices, world, section, .. } = *source;
    let drawn: BTreeMap<NameId, &EdgeLine> = lines.iter().map(|l| (l.name, l)).collect();
    let closed = closed_edges(vertices);
    let mut out = Vec::new();
    for edge in built.edges() {
        let line = drawn.get(&edge.name);
        let junction = line.map_or(Junction::Sharp { lean: None }, |l| l.junction);
        if junction == Junction::Seam {
            continue;
        }
        let listed = if closed.contains(&edge.name) { EdgeClosure::Closed } else { EdgeClosure::Open };
        let local = match line {
            Some(l) if l.points.len() >= 2 => l.points.clone(),
            Some(_) | None => edge_points(edge, listed),
        };
        let placed: Vec<Point3> = local.iter().map(|p| world.point(*p)).collect();
        let pieces = crate::section::clip_polyline(section, &placed);
        let whole = pieces.len() == 1 && pieces[0].len() == placed.len();
        for points in pieces {
            let closure = if whole { listed } else { EdgeClosure::Open };
            out.push(BlockEdge { name: edge.name, points: points.into(), closure, junction, shape: edge.shape });
        }
    }
    out
}

/// How many edge segments a frame may draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SegmentBudget {
    /// The segments.
    pub segments: u32,
}

impl SegmentBudget {
    /// The budget of a frame. Reported behaviour: the window fell over on a chamfer of a body made from a mesh as it
    /// is, every side of its triangles an edge: the frame's geometry grew to 402 601 368 bytes against the card's limit
    /// of 268 435 456. Two hundred thousand segments stay far inside it.
    pub const FRAME: SegmentBudget = SegmentBudget { segments: 200_000 };
}

/// How an edge is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Emphasis {
    /// Picked: drawn whatever the budget, in the colour of the selection.
    Picked,
    /// Not picked: drawn while the budget lasts.
    Idle,
}

/// One edge a frame draws.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnEdge {
    /// The edge, in the frame of its body, its points shared by the bodies of one shape.
    pub edge: SceneEdge,
    /// Where its body stands: the points of the edge carried by it stand in the world.
    pub world: Placement,
    /// How it is drawn.
    pub emphasis: Emphasis,
}

/// The edges a frame draws.
#[derive(Clone, Debug, PartialEq)]
pub struct EdgeDraw {
    /// The edges, every picked one first, then the others in the order of the scene.
    pub edges: Vec<DrawnEdge>,
    /// The segments drawn.
    pub segments: u32,
    /// The edges left out by the budget.
    pub left_out: u32,
}

/// THE EDGE BUDGET: every picked edge, then the others in the order of the scene while the segments drawn stay within
/// `budget`. A picked edge is always drawn, so what was taken is seen. While a sketch is open only the edges lying on
/// its plane are drawn besides, as the released sketch drew only the outline of the face it lay on. Reported behaviour:
/// in a sketch, edges and faces not on its plane were shown.
#[must_use]
pub fn edge_budget(scene: &Scene, picked: &[EdgeKey], budget: SegmentBudget) -> EdgeDraw {
    let size = |e: &BlockEdge| qymcad_value::count32(e.points.len().saturating_sub(1));
    let mut edges: Vec<DrawnEdge> = Vec::new();
    let mut segments = 0_u32;
    for kept in kept_where(scene, &|key| picked.contains(&key)) {
        segments = segments.saturating_add(size(kept.edge));
        edges.push(DrawnEdge { edge: kept.edge.in_body(kept.item), world: kept.world, emphasis: Emphasis::Picked });
    }
    let mut left_out = 0_u32;
    let mut full = false;
    let on_sheet = |e: &BlockEdge, world: Placement| {
        scene
            .sheet
            .is_none_or(|plane| e.points.iter().all(|p| plane.depth(world.point(*p)).abs() <= tol::SKETCH_WELD.mm))
    };
    for kept in kept_where(scene, &|key| !picked.contains(&key)).filter(|kept| on_sheet(kept.edge, kept.world)) {
        if full || segments.saturating_add(size(kept.edge)) > budget.segments {
            full = true;
            left_out = left_out.saturating_add(1);
            continue;
        }
        segments = segments.saturating_add(size(kept.edge));
        edges.push(DrawnEdge { edge: kept.edge.in_body(kept.item), world: kept.world, emphasis: Emphasis::Idle });
    }
    EdgeDraw { edges, segments, left_out }
}

/// An edge of a block, in the frame of its body, the item it is drawn on and where its body stands.
struct KeptEdge<'s> {
    edge: &'s BlockEdge,
    item: ItemRef,
    world: Placement,
}

/// The edges of `scene` whose key `keep` takes, in the frames of their bodies.
fn kept_where<'s>(scene: &'s Scene, keep: &'s dyn Fn(EdgeKey) -> bool) -> impl Iterator<Item = KeptEdge<'s>> + 's {
    scene.items().iter().flat_map(move |item| {
        let world = item.world();
        let on = item.item();
        let kept = move |edge: &&BlockEdge| keep(EdgeKey { item: on, name: edge.name });
        item.block().edges.iter().filter(kept).map(move |edge| KeptEdge { edge, item: on, world })
    })
}
