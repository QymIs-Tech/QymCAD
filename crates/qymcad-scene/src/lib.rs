//! What is shown: the one scene every reader of the 3D view takes.
//!
//! - [`scene_of`]: THE ONLY PRODUCER of what is shown ([`part_scene`] cuts one component out of what it made). From
//!   a [`SceneInput`] (a revision of the document, its derived data and the state of the view) it makes the
//!   [`Scene`]: every body shown as a [`SceneItem`] with its world placement, its [`Look`] and its block (its
//!   triangles, edges and vertices in the world, cut by the section, the triangles and edges each with a bounding
//!   volume hierarchy built with it), the kind of surface of each face; the
//!   copies of component patterns are bodies of their own the rebuild made, shown as any body; the sketches shown, on
//!   their planes in the world, with their curves, points, closed contours and texts ([`SceneSketch`]); the datums
//!   shown with the shape each is drawn as ([`SceneDatum`], [`DatumShape`]); the base planes of the component worked
//!   in ([`SceneBasePlane`]). World placements come only from the document's door ([`qymcad_doc::world_by`] over the
//!   solved assembly).
//! - The one size of a drawn plane or axis ([`DrawnSquare`], [`DrawnPiece`]): the pick takes a plane where its square
//!   is drawn and an axis along its piece, and the drawing lays the same ones.
//! - [`SceneVertex`]: the vertices of a body under the names the kernel gives them, each a corner, a seam or a smooth
//!   end ([`VertexKind`]).
//! - [`clash_looks`]: the bodies of an assembly that go into each other, as the looks that paint them in the colour of
//!   a clash.
//! - [`shown`]: THE VISIBILITY RULE, `Shown::Yes(Standing)` or `Shown::No(HiddenBecause)`, for every kind of item. The
//!   scene is made from it, so what is pickable is what is drawn: the body a refused node passes through is drawn
//!   and picked alike.
//! - [`Scene::cast`], [`Scene::edges_near`]: the questions of the pick, one ray query each (under 2 ms on a document of
//!   138 bodies; [`Visited`] counts the walk).
//! - [`scene_bounds`]: the box of what is shown or of a selection, for the fit and the framing of the view.
//! - [`section_caps`]: the caps of the section, from the meshes.
//! - [`edge_budget`]: the edges a frame draws, every picked one first.
//! - [`gpu_blocks`]: the scene as the graphics card takes it, as plain data: indexed vertices per item, the look table
//!   beside them, the pieces laid within the card's limit of a buffer, and what was made again ([`BlockStats`]).
//!   A piece keeps its place among the buffers from call to call.
//! - [`HeldPieces`]: what the card holds of the pieces, and what of a frame's blocks it must be sent ([`Sending`]): a
//!   part dragged sends nothing, a tile of a stock cut sends that tile alone.
//! - [`SceneCache`], [`BlockCache`]: owned by the viewport and passed by `&mut`; keyed by the revision of the
//!   document, the revision of the derived data, the state of the view and the palette's fingerprint ([`SceneKey`]).
//!
//! Nothing here is drawn and nothing is picked: the renderers draw the scene, the pick reads it.

mod block;
mod cache;
mod cast;
mod coarse;
mod datum;
mod edges;
mod free;
mod gpu;
mod grown;
mod input;
mod laid;
mod look;
mod places;
mod region;
mod resting;
mod scene;
mod section;
mod sent;
mod shown;
mod sketch;
mod vertex;

pub use block::{BlockTriangle, Clipped, tree_of};
pub use cache::{
    AheadWay, Answer, BlocksAhead, LaidWeight, LeftOut, ReadyBlock, SceneCache, SceneKey, SceneStats, ViewDigest,
};
pub use cast::{Cast, ConeReach, EdgeNear, EdgeProbe, EdgesNear, RayStart, SceneRay, SurfaceHit};
pub use coarse::coarse_within;
pub use datum::{AXIS_HALF, DatumShape, DrawnPiece, DrawnSquare, PlaneMet, SceneBasePlane, plane_met};
pub use edges::{DrawnEdge, EdgeClosure, EdgeDraw, EdgeKey, Emphasis, SceneEdge, SegmentBudget, edge_budget};
pub use free::SceneFreeContour;
pub use gpu::{
    BlockAsk, BlockCache, BlockStats, BufferLimits, ChunkPlace, ChunkRoom, GeometryKey, GpuBlocks, GpuPiece, GpuPoint,
    GpuVertex, INDEX_BYTES, PieceMade, PieceOf, VERTEX_BYTES, gpu_blocks,
};
pub use input::{
    BasePlaneRule, BodiesSeen, CadBodies, Carried, DocCurves, Editing, HandShown, HelperOutlines, ItemLook, LookAsk,
    Neighbours, NoCurves, Outlines, SceneInput, SectionPlane, ShowRules, SketchBodies, SketchCurves, UsedSketches,
    clash_looks,
};
pub use laid::{LaidBody, LaidLook, LaidPlate, Pickable, PlateFramed};
pub use look::{FaceColours, Fill, Look, LookRow, Paint, Pass};
pub use qymcad_mesh::Visited;
pub use region::RegionPiece;
pub use scene::{BoundsOf, EdgeSource, Scene, SceneDatum, SceneItem, blocks_ahead, part_scene, scene_bounds, scene_of};
pub use section::{CapMesh, section_caps};
pub use sent::{HeldPieces, Sending};
pub use shown::{HiddenBecause, Shown, SketchTicks, SketchesMadeOf, Standing, hand_tick, shown};
pub use sketch::{
    AxisGuides, ContourEdge, CurveSource, PointStands, SceneContour, SceneCurve, ScenePoint, SceneSketch, SceneText,
    SketchPointRole,
};
pub use vertex::{SceneVertex, VertexKind};

use qymcad_doc::ItemRef;
