//! The block of one shown item, in the frame of its body: its triangles as the section leaves them, each with the face
//! it belongs to, its edges laid out and cut alike, its vertices, and a bounding volume hierarchy of the triangles and
//! the edges, built together. The one job owned here is "the geometry of one item as it is drawn and as it is picked",
//! so the two cannot differ; the item carries it into the world by where it stands ([`crate::SceneItem::world`]).
//!
//! A block depends on the shape of the body and the section read in the frame of the body, and on nothing else: where
//! the body stands and the look of the item are not in it, so a body moved, a highlight or a step into a subassembly
//! builds no block.

use std::sync::Arc;

use qymcad_doc::{ItemRef, NameId};
use qymcad_kernel_port::{BodyVertex, EdgeLine};
use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Placement, Point3, Span3};
use qymcad_mesh::{Built, Bvh, Mesh, Triangle3, TriangleIndex, span_of};
use qymcad_threads::ThreadBudget;

use crate::SectionPlane;
use crate::edges::{BlockEdge, place_edges};
use crate::gpu::CardParts;
use crate::section::{Clip, clip_triangle};
use crate::vertex::{SceneVertex, vertices_of};

/// What the section did to a triangle of a block.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Clipped {
    /// It stands whole: its corners are the mesh's vertices.
    Whole,
    /// It is a piece of a triangle the section cut: a corner may lie on the plane, in no vertex of the mesh.
    Cut,
}

/// One triangle of a block, in the frame of its body; read through [`crate::SceneItem::triangles`], in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockTriangle {
    /// Its corners, counter-clockwise seen from outside the body.
    pub corners: Triangle3,
    /// The face of the body it belongs to; `None` for a triangle the kernel put in no face.
    pub face: Option<NameId>,
    /// The triangle of the mesh it is, or is a piece of.
    pub from: TriangleIndex,
    /// Whether it is whole or a piece.
    pub clip: Clipped,
}

/// One segment of an edge of a block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct EdgeSegment {
    /// The edge, by its place in the block's edges.
    pub(crate) edge: u32,
    /// Where it starts.
    pub(crate) from: Point3,
    /// Where it ends.
    pub(crate) to: Point3,
}

/// The block of one shape, shared by every item of it.
#[derive(Clone, Debug, Default)]
pub(crate) struct BodyBlock {
    pub(crate) triangles: Vec<BlockTriangle>,
    /// The hierarchy of its triangles, shared by the blocks of one mesh no section cuts.
    pub(crate) tree: Arc<Bvh>,
    pub(crate) edges: Vec<BlockEdge>,
    /// The place of the first edge of each name among `edges`: a tool holding the thousands of edges of a rounded
    /// grid lights each of them every frame, and a walk over every edge of the body for each would be thousands of
    /// walks a frame.
    pub(crate) edge_at: std::collections::BTreeMap<NameId, usize>,
    pub(crate) segments: Vec<EdgeSegment>,
    pub(crate) edge_tree: Bvh,
    /// The vertices of the body the section leaves.
    pub(crate) vertices: Vec<SceneVertex>,
    /// The box of what the section leaves, in the frame of the body.
    pub(crate) kept: Option<Span3>,
    /// The box of the whole body, the section aside, in the frame of the body.
    pub(crate) whole: Option<Span3>,
    /// What the card takes of it, laid with it by a job; none for a block the frame laid.
    pub(crate) card: Option<CardParts>,
}

/// What a block is built from.
#[derive(Clone, Copy)]
pub(crate) struct BlockSource<'a> {
    /// The item it draws.
    pub(crate) item: ItemRef,
    /// The body's mesh, faces and edges, in its own frame.
    pub(crate) built: &'a Arc<Built<NameId>>,
    /// Its edges as they are drawn: their curves as the kernel laid them, and how their faces meet.
    pub(crate) lines: &'a [EdgeLine],
    /// Its vertices as the kernel listed them, in its own frame.
    pub(crate) vertices: &'a [BodyVertex],
    /// Where it stands.
    pub(crate) world: Placement,
    /// The section, when the view is cut.
    pub(crate) section: Option<SectionPlane>,
}

/// The shape a block is laid from, told by what the bodies of it share: two bodies that are one body share all three.
/// Compared only among sources standing at once.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ShapeKey {
    built: *const Built<NameId>,
    lines: *const EdgeLine,
    vertices: *const BodyVertex,
}

impl BlockSource<'_> {
    /// The shape this source lays.
    pub(crate) fn shape(&self) -> ShapeKey {
        ShapeKey { built: Arc::as_ptr(self.built), lines: self.lines.as_ptr(), vertices: self.vertices.as_ptr() }
    }
}

/// The hierarchy of the triangles of `mesh` whole, in its own frame, grown on `threads` where there are any.
#[must_use]
pub fn tree_of(mesh: &Mesh, threads: Option<&ThreadBudget>) -> Bvh {
    let boxes: Vec<Span3> = mesh.placed_triangles().map(|triangle| box_of(&triangle)).collect();
    match threads {
        Some(threads) => Bvh::build_on(&boxes, threads),
        None => Bvh::build(&boxes),
    }
}

/// The box of a triangle.
fn box_of(triangle: &Triangle3) -> Span3 {
    let [first, _, _] = triangle.corners;
    span_of(triangle.corners).unwrap_or(Span3 { min: first, max: first })
}

/// THE BLOCK of one item: placed, cut, and indexed for rays and reaches; `tree` is the hierarchy of the triangles of
/// its mesh ([`tree_of`]) where no section cuts it, none to build it here.
pub(crate) fn build_block(source: &BlockSource<'_>, tree: Option<Arc<Bvh>>) -> BodyBlock {
    let mesh = source.built.mesh();
    let mut face_of: Vec<Option<NameId>> = vec![None; mesh.triangles().len()];
    for face in source.built.faces() {
        for t in face.face.triangles() {
            if let Some(slot) = usize::try_from(t.get()).ok().and_then(|i| face_of.get_mut(i)) {
                *slot = Some(face.name);
            }
        }
    }
    did(WorkKind::TrianglePlaced, mesh.triangles().len());
    let placed: Vec<Point3> = mesh.vertices().iter().map(|p| source.world.point(*p)).collect();
    let whole = span_of(placed.iter().copied());
    let mut triangles: Vec<BlockTriangle> = Vec::with_capacity(mesh.triangles().len());
    for (at, (triangle, face)) in mesh.triangles().iter().zip(&face_of).enumerate() {
        let corners = Triangle3 {
            corners: triangle
                .corners
                .map(|c| usize::try_from(c.get()).ok().and_then(|i| placed.get(i)).copied().unwrap_or(Point3::ORIGIN)),
        };
        let from = TriangleIndex::new(qymcad_value::count32(at));
        match clip_triangle(source.section, &corners) {
            Clip::Whole => triangles.push(BlockTriangle { corners, face: *face, from, clip: Clipped::Whole }),
            Clip::Cut(pieces) => triangles.extend(pieces.into_iter().map(|corners| BlockTriangle {
                corners,
                face: *face,
                from,
                clip: Clipped::Cut,
            })),
            Clip::Gone => {}
        }
    }
    let tree = tree.unwrap_or_else(|| {
        let boxes: Vec<Span3> = triangles.iter().map(|t| box_of(&t.corners)).collect();
        Arc::new(Bvh::build(&boxes))
    });
    let edges = place_edges(source);
    let mut segments: Vec<EdgeSegment> = Vec::new();
    for (at, edge) in edges.iter().enumerate() {
        for pair in edge.points.windows(2) {
            segments.push(EdgeSegment { edge: qymcad_value::count32(at), from: pair[0], to: pair[1] });
        }
    }
    let segment_boxes: Vec<Span3> =
        segments.iter().map(|s| span_of([s.from, s.to]).unwrap_or(Span3 { min: s.from, max: s.to })).collect();
    let edge_tree = Bvh::build(&segment_boxes);
    let kept = match (tree.bounds(), edge_tree.bounds()) {
        (Some(a), Some(b)) => Some(a.union(b)),
        (Some(a), None) | (None, Some(a)) => Some(a),
        (None, None) => None,
    };
    let vertices = vertices_of(source);
    let mut edge_at = std::collections::BTreeMap::new();
    for (at, edge) in edges.iter().enumerate() {
        let _first = edge_at.entry(edge.name).or_insert(at);
    }
    BodyBlock { triangles, tree, edges, edge_at, segments, edge_tree, vertices, kept, whole, card: None }
}
