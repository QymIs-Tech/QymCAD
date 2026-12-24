//! The stored form of the derived data: one record per derived type, each made from the derived value (`of`) and read
//! back into it (`read`). The derived types carry kernel and solver values with no stored form of their own (a
//! refusal, a surface kind, a junction); their records here name each such value by an enum of the cache, so the
//! layout of the bytes is the cache's own and changes only with [`super::CACHE_VERSION`].

use std::collections::BTreeMap;
use std::sync::Arc;

use qymcad_curve2::Curve;
use qymcad_doc::{
    AnyId, BodySlot, ComponentRec, EntityRec, Id, NameId, NameTable, Node, PlaceHint, ProjectionRec, SketchRec,
};
use qymcad_kernel_port::{
    BodyVertex, EdgeEnds, EdgeLine, EdgeName, FaceKinds, GeomQuality, Junction, KindsKept, Lean, MeetingEdge,
    SurfaceKind,
};
use qymcad_math::{AxisLine, Frame3, Length, Point3, Rgb, Unit3, Vec3};
use qymcad_mesh::{Built, EdgeCircle, EdgeShape, FaceTriangles, MeshEdge, MeshShelf};
use qymcad_ops::{PlacedPlane, ProjectedEdge};
use serde::{Deserialize, Serialize};

use super::packed::{CachedMesh, ListsIn, ListsOut, Span};
use super::solve::CachedAssembly;

mod found;
mod notes;

use crate::derived::{BoxMemo, LighterMemo, SeenAt, Witness};
use crate::{
    BodyDerived, BodyKey, DatumPlace, Found, NodeDerived, NodeOutcome, PieceAt, PieceMemo, RecipeKey, ShapeHeld,
    Sheetness, SketchDerived, SketchSettled, ToLay, UnbuiltCause,
};
use found::{CachedFound, by_of, found_by};
use notes::CachedNote;
use qymcad_math::Bits128;

/// Whether a cache owes a run after opening.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Owed {
    /// It holds everything as derived.
    Nothing,
    /// Something it could not hold is derived again by the first run.
    Run,
}

/// The whole cache.
#[derive(Serialize, Deserialize)]
pub(super) struct CacheFile {
    pub(super) version: u32,
    /// The quality the meshes of the bodies were laid at.
    pub(super) meshed_at: GeomQuality,
    pub(super) stamp: Bits128,
    pub(super) rev: u64,
    pub(super) owed: Owed,
    pub(super) nodes: Vec<CachedNode>,
    /// What the bodies are drawn and named by, each once however many bodies share it.
    pub(super) drawn: Vec<CachedDrawn>,
    pub(super) bodies: Vec<CachedBody>,
    pub(super) sketches: Vec<CachedSketch>,
    pub(super) datums: Vec<CachedDatum>,
    pub(super) part_bodies: Vec<CachedPartBody>,
    pub(super) assembly: CachedAssembly,
    pub(super) names: NameTable,
    pub(super) witnesses: Vec<CachedWitness>,
}

/// Where a face a reference named stood when last found by name (`crate::derived::Witnesses`).
#[derive(Serialize, Deserialize)]
pub(super) struct CachedWitness {
    body: CachedKey,
    name: NameId,
    place: PlaceHint,
    neighbours: Vec<NameId>,
}

impl CachedWitness {
    pub(super) fn of(witness: Witness) -> CachedWitness {
        CachedWitness {
            body: CachedKey::of(witness.at.body),
            name: witness.at.name,
            place: witness.place,
            neighbours: witness.neighbours,
        }
    }

    pub(super) fn read(self) -> Witness {
        Witness {
            at: SeenAt { body: self.body.key(), name: self.name },
            place: self.place,
            neighbours: self.neighbours,
        }
    }
}

/// A body key.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct CachedKey {
    node: Id<Node>,
    slot: BodySlot,
}

impl CachedKey {
    pub(super) fn of(key: BodyKey) -> CachedKey {
        CachedKey { node: key.node, slot: key.slot }
    }

    pub(super) fn key(self) -> BodyKey {
        BodyKey { node: self.node, slot: self.slot }
    }
}

/// The state of a node as a cache holds it.
#[derive(Clone, Copy, Serialize, Deserialize)]
enum CachedOutcome {
    Built,
    Suppressed,
    PastBar,
    InputNotBuilt {
        maker: Id<Node>,
    },
    InputSuppressed {
        maker: Id<Node>,
    },
    /// Not reached, or refused: built again by the first run, its last bodies standing meanwhile.
    NotReached,
}

/// Where a piece stood.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct CachedPiece {
    slot: BodySlot,
    at: Point3,
    mark: Option<NameId>,
}

/// One node.
#[derive(Serialize, Deserialize)]
pub(super) struct CachedNode {
    node: Id<Node>,
    recipe: Bits128,
    outcome: CachedOutcome,
    notes: Vec<CachedNote>,
    outputs: Vec<CachedKey>,
    resolved: Vec<CachedFound>,
    pieces: Vec<CachedPiece>,
    standing: Vec<CachedStanding>,
}

/// Where a piece a node reads that is gone stands ([`crate::Standing`]).
#[derive(Serialize, Deserialize)]
struct CachedStanding {
    asked: CachedKey,
    body: CachedKey,
}

impl CachedNode {
    /// The stored form of a node; `owed` turns to [`Owed::Run`] when the node cannot be held whole.
    pub(super) fn of(node: Id<Node>, derived: &NodeDerived, owed: &mut Owed) -> CachedNode {
        let outcome = match &derived.outcome {
            NodeOutcome::Built => CachedOutcome::Built,
            NodeOutcome::Suppressed => CachedOutcome::Suppressed,
            NodeOutcome::PastBar => CachedOutcome::PastBar,
            NodeOutcome::Unbuilt { cause: UnbuiltCause::InputNotBuilt { maker } } => {
                CachedOutcome::InputNotBuilt { maker: *maker }
            }
            NodeOutcome::Unbuilt { cause: UnbuiltCause::InputSuppressed { maker } } => {
                CachedOutcome::InputSuppressed { maker: *maker }
            }
            NodeOutcome::Unbuilt { cause: UnbuiltCause::Stopped } | NodeOutcome::Failed { .. } => {
                CachedOutcome::NotReached
            }
        };
        if matches!(outcome, CachedOutcome::NotReached) {
            *owed = Owed::Run;
        }
        CachedNode {
            node,
            recipe: Bits128::of(derived.recipe.bits()),
            outcome,
            notes: derived.notes.iter().map(CachedNote::of).collect(),
            outputs: derived.outputs.iter().map(|k| CachedKey::of(*k)).collect(),
            resolved: derived
                .resolved
                .iter()
                .map(|f| CachedFound { was: f.was, now: f.now, by: found_by(f.by) })
                .collect(),
            pieces: derived
                .pieces
                .pieces
                .iter()
                .map(|p| CachedPiece { slot: p.slot, at: p.at, mark: p.mark })
                .collect(),
            standing: derived
                .standing
                .iter()
                .map(|one| CachedStanding { asked: CachedKey::of(one.asked), body: CachedKey::of(one.body) })
                .collect(),
        }
    }

    /// The node read back, with its id.
    pub(super) fn read(self) -> NodeRead {
        let outcome = match self.outcome {
            CachedOutcome::Built => NodeOutcome::Built,
            CachedOutcome::Suppressed => NodeOutcome::Suppressed,
            CachedOutcome::PastBar => NodeOutcome::PastBar,
            CachedOutcome::InputNotBuilt { maker } => {
                NodeOutcome::Unbuilt { cause: UnbuiltCause::InputNotBuilt { maker } }
            }
            CachedOutcome::InputSuppressed { maker } => {
                NodeOutcome::Unbuilt { cause: UnbuiltCause::InputSuppressed { maker } }
            }
            CachedOutcome::NotReached => NodeOutcome::Unbuilt { cause: UnbuiltCause::Stopped },
        };
        let derived = NodeDerived {
            recipe: RecipeKey::from_bits(self.recipe.get()),
            outcome,
            notes: self.notes.into_iter().map(CachedNote::read).collect(),
            outputs: self.outputs.into_iter().map(CachedKey::key).collect(),
            resolved: self.resolved.into_iter().map(|f| Found { was: f.was, now: f.now, by: by_of(f.by) }).collect(),
            pieces: PieceMemo {
                pieces: self.pieces.into_iter().map(|p| PieceAt { slot: p.slot, at: p.at, mark: p.mark }).collect(),
            },
            standing: self
                .standing
                .into_iter()
                .map(|one| crate::Standing { asked: one.asked.key(), body: one.body.key() })
                .collect(),
        };
        NodeRead { id: self.node, derived }
    }
}

/// A node read back.
pub(super) struct NodeRead {
    pub(super) id: Id<Node>,
    pub(super) derived: NodeDerived,
}

/// The kind of a body.
#[derive(Clone, Copy, Serialize, Deserialize)]
enum CachedSheet {
    Solid,
    Sheet,
    Mesh,
}

/// Where the exact shape of a body is once a document is opened.
#[derive(Clone, Copy, Serialize, Deserialize)]
enum CachedShape {
    /// In the bundle's blobs.
    Exact,
    /// Nowhere: a mesh body, or one whose shape was lost.
    Nowhere,
}

/// The kind of surface of a face.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) enum CachedSurfaceKind {
    Plane,
    Cylinder,
    Cone,
    Sphere,
    Torus,
    Free,
}

pub(super) fn surface_kind(kind: SurfaceKind) -> CachedSurfaceKind {
    match kind {
        SurfaceKind::Plane => CachedSurfaceKind::Plane,
        SurfaceKind::Cylinder => CachedSurfaceKind::Cylinder,
        SurfaceKind::Cone => CachedSurfaceKind::Cone,
        SurfaceKind::Sphere => CachedSurfaceKind::Sphere,
        SurfaceKind::Torus => CachedSurfaceKind::Torus,
        SurfaceKind::Free => CachedSurfaceKind::Free,
    }
}

pub(super) fn kind_of(kind: CachedSurfaceKind) -> SurfaceKind {
    match kind {
        CachedSurfaceKind::Plane => SurfaceKind::Plane,
        CachedSurfaceKind::Cylinder => SurfaceKind::Cylinder,
        CachedSurfaceKind::Cone => SurfaceKind::Cone,
        CachedSurfaceKind::Sphere => SurfaceKind::Sphere,
        CachedSurfaceKind::Torus => SurfaceKind::Torus,
        CachedSurfaceKind::Free => SurfaceKind::Free,
    }
}

/// How the faces of an edge meet.
#[derive(Clone, Copy, Serialize, Deserialize)]
enum CachedJunction {
    Sharp,
    Convex,
    Concave,
    Smooth,
    Seam,
}

/// A circle an edge lies on.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct CachedCircle {
    centre: Point3,
    axis: Unit3,
    radius: f64,
}

/// An edge of a display mesh.
#[derive(Clone, Serialize, Deserialize)]
struct CachedEdge {
    name: NameId,
    start: Point3,
    end: Point3,
    middle: Point3,
    tangent: Unit3,
    curve: CachedEdgeCurve,
    face_normal: Option<Unit3>,
}

/// The kind of the curve of an edge, as [`EdgeShape`] holds it: one value, so a circle and a line never stand together.
#[derive(Clone, Copy, Serialize, Deserialize)]
enum CachedEdgeCurve {
    /// A circle or an arc of one.
    Circular(CachedCircle),
    /// A line, laid through its ends.
    Straight,
    /// Any other curve.
    Other,
}

/// An edge as it is drawn.
#[derive(Clone, Serialize, Deserialize)]
struct CachedLine {
    name: NameId,
    points: Span,
    junction: CachedJunction,
    faces: Vec<NameId>,
}

/// A vertex of a body as its maker listed it.
#[derive(Clone, Serialize, Deserialize)]
struct CachedVertex {
    name: NameId,
    at: Point3,
    edges: Vec<CachedMeeting>,
}

/// An edge ending at a vertex.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct CachedMeeting {
    edge: NameId,
    ends: CachedEnds,
}

/// Which ends of an edge stand at a vertex.
#[derive(Clone, Copy, Serialize, Deserialize)]
enum CachedEnds {
    Start,
    Finish,
    Both,
}

impl CachedVertex {
    fn of(vertex: &BodyVertex) -> CachedVertex {
        let edges = vertex
            .edges
            .iter()
            .map(|m| CachedMeeting {
                edge: m.edge,
                ends: match m.ends {
                    EdgeEnds::Start => CachedEnds::Start,
                    EdgeEnds::Finish => CachedEnds::Finish,
                    EdgeEnds::Both => CachedEnds::Both,
                },
            })
            .collect();
        CachedVertex { name: vertex.name, at: vertex.at, edges }
    }

    fn read(self) -> BodyVertex {
        let edges = self
            .edges
            .into_iter()
            .map(|m| MeetingEdge {
                edge: m.edge,
                ends: match m.ends {
                    CachedEnds::Start => EdgeEnds::Start,
                    CachedEnds::Finish => EdgeEnds::Finish,
                    CachedEnds::Both => EdgeEnds::Both,
                },
            })
            .collect();
        BodyVertex { name: self.name, at: self.at, edges }
    }
}

/// A face of a display mesh.
#[derive(Clone, Serialize, Deserialize)]
struct CachedFace {
    name: NameId,
    triangles: Span,
}

/// A name with a value: a surface kind or a colour of a face.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct CachedSurface {
    name: NameId,
    kind: CachedSurfaceKind,
}

/// The axis of one round face.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct CachedAxis {
    name: NameId,
    line: AxisLine,
}

/// The normal of one face's surface.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct CachedNormal {
    name: NameId,
    normal: Unit3,
}

/// The colour of one face.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct CachedColour {
    name: NameId,
    colour: Rgb,
}

/// What a body is drawn and named by, but for whose it is: the bodies that are one body ([`crate::again`]) share it.
#[derive(Serialize, Deserialize)]
pub(super) struct CachedDrawn {
    mesh: CachedMesh,
    faces: Vec<CachedFace>,
    edges: Vec<CachedEdge>,
    lines: Vec<CachedLine>,
    vertices: Vec<CachedVertex>,
    surfaces: Vec<CachedSurface>,
    axes: Vec<CachedAxis>,
    normals: Vec<CachedNormal>,
    colours: Vec<CachedColour>,
}

/// One body.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct CachedBody {
    key: CachedKey,
    /// The place of what it is drawn by in [`CacheFile::drawn`].
    drawn: usize,
    sheet: CachedSheet,
    owner: Id<ComponentRec>,
    consumed_by: Option<Id<Node>>,
    shape: CachedShape,
}

impl CachedBody {
    /// The body `key`, drawn by the record at `drawn`.
    pub(super) fn of(key: BodyKey, body: &BodyDerived, drawn: usize) -> CachedBody {
        CachedBody {
            key: CachedKey::of(key),
            drawn,
            sheet: match body.sheet {
                Sheetness::Solid => CachedSheet::Solid,
                Sheetness::Sheet => CachedSheet::Sheet,
                Sheetness::Mesh => CachedSheet::Mesh,
            },
            owner: body.owner,
            consumed_by: body.consumed_by,
            shape: match body.shape {
                ShapeHeld::InKernel | ShapeHeld::BlobOnly => CachedShape::Exact,
                ShapeHeld::None => CachedShape::Nowhere,
            },
        }
    }

    /// The body read back as a document opened from its bundle holds it, an exact shape only in a blob, everything it
    /// is drawn by shared with the other bodies of its record in `drawn`. `None` for a place no record stands at.
    pub(super) fn read(self, drawn: &[Drawn]) -> Option<BodyRead> {
        let drawn = drawn.get(self.drawn)?.clone();
        let derived = BodyDerived {
            sheet: match self.sheet {
                CachedSheet::Solid => Sheetness::Solid,
                CachedSheet::Sheet => Sheetness::Sheet,
                CachedSheet::Mesh => Sheetness::Mesh,
            },
            owner: self.owner,
            consumed_by: self.consumed_by,
            shape: match self.shape {
                CachedShape::Exact => ShapeHeld::BlobOnly,
                CachedShape::Nowhere => ShapeHeld::None,
            },
            built: drawn.built,
            kinds: drawn.kinds,
            normals: drawn.normals,
            face_colours: drawn.colours,
            lines: drawn.lines,
            vertices: drawn.vertices,
            lighter: drawn.lighter,
            boxes: drawn.boxes,
        };
        Some(BodyRead { key: self.key.key(), derived })
    }
}

impl CachedDrawn {
    pub(super) fn of(body: &BodyDerived, lists: &mut ListsOut) -> CachedDrawn {
        let edges = body
            .built
            .edges()
            .iter()
            .map(|e| CachedEdge {
                name: e.name,
                start: e.start,
                end: e.end,
                middle: e.middle,
                tangent: e.tangent,
                curve: match e.shape {
                    EdgeShape::Circular(c) => {
                        CachedEdgeCurve::Circular(CachedCircle { centre: c.centre, axis: c.axis, radius: c.radius.mm })
                    }
                    EdgeShape::Straight => CachedEdgeCurve::Straight,
                    EdgeShape::Other => CachedEdgeCurve::Other,
                },
                face_normal: e.face_normal,
            })
            .collect();
        let lines = body
            .lines
            .iter()
            .map(|l| CachedLine {
                name: l.name,
                points: lists.points(&l.points),
                junction: match l.junction {
                    Junction::Sharp { lean: None } => CachedJunction::Sharp,
                    Junction::Sharp { lean: Some(Lean::Convex) } => CachedJunction::Convex,
                    Junction::Sharp { lean: Some(Lean::Concave) } => CachedJunction::Concave,
                    Junction::Smooth => CachedJunction::Smooth,
                    Junction::Seam => CachedJunction::Seam,
                },
                faces: l.faces.clone(),
            })
            .collect();
        CachedDrawn {
            mesh: CachedMesh::of(body.built.mesh(), lists),
            faces: body
                .built
                .faces()
                .iter()
                .map(|f| CachedFace { name: f.name, triangles: lists.triangles(f.face.triangles()) })
                .collect(),
            edges,
            lines,
            vertices: body.vertices.iter().map(CachedVertex::of).collect(),
            surfaces: body
                .kinds
                .surfaces()
                .iter()
                .map(|(name, kind)| CachedSurface { name: *name, kind: surface_kind(*kind) })
                .collect(),
            axes: body.kinds.axes().iter().map(|(name, line)| CachedAxis { name: *name, line: *line }).collect(),
            normals: body.normals.iter().map(|(name, normal)| CachedNormal { name: *name, normal: *normal }).collect(),
            colours: body
                .face_colours
                .iter()
                .map(|(name, colour)| CachedColour { name: *name, colour: *colour })
                .collect(),
        }
    }

    /// What a body is drawn by, read back; `None` when its faces do not fit its mesh. Its mesh is the equal one of
    /// `meshes`: parts of one shape named apart keep one.
    pub(super) fn read(self, lists: ListsIn<'_>, meshes: &mut MeshShelf) -> Option<Drawn> {
        let faces = self
            .faces
            .into_iter()
            .map(|f| Some(FaceTriangles { name: f.name, triangles: lists.triangles(f.triangles)? }))
            .collect::<Option<Vec<_>>>()?;
        let edges = self
            .edges
            .into_iter()
            .map(|e| MeshEdge {
                name: e.name,
                start: e.start,
                end: e.end,
                middle: e.middle,
                tangent: e.tangent,
                shape: match e.curve {
                    CachedEdgeCurve::Circular(c) => {
                        EdgeShape::Circular(EdgeCircle { centre: c.centre, axis: c.axis, radius: Length::mm(c.radius) })
                    }
                    CachedEdgeCurve::Straight => EdgeShape::Straight,
                    CachedEdgeCurve::Other => EdgeShape::Other,
                },
                face_normal: e.face_normal,
            })
            .collect();
        let built = Built::new(meshes.one_of(self.mesh.read(lists)?), faces, edges).ok()?;
        let lines = self
            .lines
            .into_iter()
            .map(|l| {
                Some(EdgeLine {
                    name: l.name,
                    points: lists.points(l.points)?,
                    junction: match l.junction {
                        CachedJunction::Sharp => Junction::Sharp { lean: None },
                        CachedJunction::Convex => Junction::Sharp { lean: Some(Lean::Convex) },
                        CachedJunction::Concave => Junction::Sharp { lean: Some(Lean::Concave) },
                        CachedJunction::Smooth => Junction::Smooth,
                        CachedJunction::Seam => Junction::Seam,
                    },
                    faces: l.faces,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Drawn {
            built: Arc::new(built),
            kinds: FaceKinds::kept(KindsKept {
                surfaces: self.surfaces.into_iter().map(|s| (s.name, kind_of(s.kind))).collect(),
                axes: self.axes.into_iter().map(|a| (a.name, a.line)).collect(),
            }),
            normals: Arc::new(self.normals.into_iter().map(|n| (n.name, n.normal)).collect()),
            colours: Arc::new(self.colours.into_iter().map(|c| (c.name, c.colour)).collect()),
            lines: Arc::new(lines),
            vertices: Arc::new(self.vertices.into_iter().map(CachedVertex::read).collect()),
            lighter: LighterMemo::default(),
            boxes: BoxMemo::default(),
        })
    }
}

/// What a body is drawn by, read back, shared by every body of its record.
#[derive(Clone)]
pub(super) struct Drawn {
    built: Arc<Built<NameId>>,
    kinds: FaceKinds,
    normals: Arc<BTreeMap<NameId, Unit3>>,
    colours: Arc<BTreeMap<NameId, Rgb>>,
    lines: Arc<Vec<EdgeLine>>,
    vertices: Arc<Vec<BodyVertex>>,
    lighter: LighterMemo,
    boxes: BoxMemo,
}

/// A body read back.
pub(super) struct BodyRead {
    pub(super) key: BodyKey,
    pub(super) derived: BodyDerived,
}

/// A curve of a projection laid again.
#[derive(Clone, Serialize, Deserialize)]
struct CachedCurve {
    entity: Id<EntityRec>,
    curve: Curve,
}

/// An edge laid into a sketch.
#[derive(Clone, Serialize, Deserialize)]
struct CachedProjected {
    name: EdgeName,
    curve: Curve,
}

/// A projection with curves to lay.
#[derive(Clone, Serialize, Deserialize)]
struct CachedToLay {
    projection: Id<ProjectionRec>,
    edges: Vec<CachedProjected>,
}

/// One sketch.
#[derive(Serialize, Deserialize)]
pub(super) struct CachedSketch {
    sketch: Id<SketchRec>,
    frame: Frame3,
    /// The plane of the seat; a cache written before it was kept reads the frame for it.
    #[serde(default)]
    seat: Option<Frame3>,
    projected: Vec<CachedCurve>,
    to_lay: Vec<CachedToLay>,
}

impl CachedSketch {
    pub(super) fn of(sketch: Id<SketchRec>, derived: &SketchDerived) -> CachedSketch {
        CachedSketch {
            sketch,
            frame: derived.frame,
            seat: Some(derived.seat),
            projected: derived
                .projected
                .iter()
                .map(|(entity, curve)| CachedCurve { entity: *entity, curve: curve.clone() })
                .collect(),
            to_lay: derived
                .to_lay
                .iter()
                .map(|t| CachedToLay {
                    projection: t.projection,
                    edges: t.edges.iter().map(|e| CachedProjected { name: e.name, curve: e.curve.clone() }).collect(),
                })
                .collect(),
        }
    }

    pub(super) fn read(self) -> SketchRead {
        let derived = SketchDerived {
            frame: self.frame,
            seat: self.seat.unwrap_or(self.frame),
            projected: self.projected.into_iter().map(|c| (c.entity, c.curve)).collect(),
            to_lay: self
                .to_lay
                .into_iter()
                .map(|t| ToLay {
                    projection: t.projection,
                    edges: t.edges.into_iter().map(|e| ProjectedEdge { name: e.name, curve: e.curve }).collect(),
                })
                .collect(),
            settled: SketchSettled::Unchecked,
        };
        SketchRead { id: self.sketch, derived }
    }
}

/// A sketch read back.
pub(super) struct SketchRead {
    pub(super) id: Id<SketchRec>,
    pub(super) derived: SketchDerived,
}

/// Where a datum stands.
#[derive(Clone, Copy, Serialize, Deserialize)]
enum CachedPlace {
    Plane { frame: Frame3, carried: Vec3 },
    Axis { line: AxisLine },
    Point { at: Point3 },
}

/// One datum.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct CachedDatum {
    pub(super) datum: AnyId,
    place: CachedPlace,
}

impl CachedDatum {
    pub(super) fn of(datum: AnyId, place: DatumPlace) -> CachedDatum {
        let place = match place {
            DatumPlace::Plane(PlacedPlane { frame, carried }) => CachedPlace::Plane { frame, carried },
            DatumPlace::Axis(line) => CachedPlace::Axis { line },
            DatumPlace::Point(at) => CachedPlace::Point { at },
        };
        CachedDatum { datum, place }
    }

    pub(super) fn place(self) -> DatumPlace {
        match self.place {
            CachedPlace::Plane { frame, carried } => DatumPlace::Plane(PlacedPlane { frame, carried }),
            CachedPlace::Axis { line } => DatumPlace::Axis(line),
            CachedPlace::Point { at } => DatumPlace::Point(at),
        }
    }
}

/// The body a part leaves.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct CachedPartBody {
    pub(super) part: Id<ComponentRec>,
    pub(super) body: CachedKey,
}
