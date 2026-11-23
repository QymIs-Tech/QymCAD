//! The stored form of the derived data: one record per derived type, each made from the derived value (`of`) and read
//! back into it (`read`). The derived types carry kernel and solver values with no stored form of their own (a
//! refusal, a surface kind, a junction); their records here name each such value by an enum of the cache, so the
//! layout of the bytes is the cache's own and changes only with [`super::CACHE_VERSION`].

use std::sync::Arc;

use qymcad_curve2::Curve;
use qymcad_doc::{
    AnyId, BodySlot, ComponentRec, EntityRec, Id, NameId, NameTable, Node, PlaceHint, ProjectionRec, SketchRec,
};
use qymcad_kernel_port::{
    BodyVertex, EdgeEnds, EdgeLine, EdgeName, GeomQuality, Junction, LandingNote, Lean, MeetingEdge, SurfaceKind,
};
use qymcad_math::{AxisLine, Frame3, Length, Point3, Relative, Rgb, Unit3};
use qymcad_mesh::{Built, EdgeCircle, EdgeShape, FaceTriangles, MeshEdge};
use qymcad_ops::ProjectedEdge;
use serde::{Deserialize, Serialize};

use super::packed::{CachedMesh, points_of, points_text, triangles_of, triangles_text};
use super::solve::CachedAssembly;
use crate::derived::{LighterMemo, SeenAt, Witness};
use crate::{
    BodyDerived, BodyKey, DatumPlace, Found, FoundBy, KeptNote, NodeDerived, NodeNote, NodeOutcome, PieceAt, PieceMemo,
    RecipeKey, ShapeHeld, Sheetness, SketchDerived, SketchSettled, ToLay, UnbuiltCause,
};

/// 128 bits as two halves: a key or a stamp.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct Bits {
    high: u64,
    low: u64,
}

impl Bits {
    pub(super) fn of(bits: u128) -> Bits {
        Bits {
            high: u64::try_from(bits >> 64).unwrap_or(0),
            low: u64::try_from(bits & u128::from(u64::MAX)).unwrap_or(0),
        }
    }

    pub(super) fn get(self) -> u128 {
        (u128::from(self.high) << 64) | u128::from(self.low)
    }
}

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
    pub(super) stamp: Bits,
    pub(super) rev: u64,
    pub(super) owed: Owed,
    pub(super) nodes: Vec<CachedNode>,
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
}

impl CachedWitness {
    pub(super) fn of(witness: Witness) -> CachedWitness {
        CachedWitness { body: CachedKey::of(witness.at.body), name: witness.at.name, place: witness.place }
    }

    pub(super) fn read(self) -> Witness {
        Witness { at: SeenAt { body: self.body.key(), name: self.name }, place: self.place }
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

/// A yellow note of a node.
#[derive(Clone, Serialize, Deserialize)]
enum CachedNote {
    SteppedBack { share: f64 },
    RanOut { share: f64 },
    EdgesDropped { asked: u32, dropped: Vec<NameId> },
    FoundByPlace { was: NameId, now: NameId },
    Kept(CachedKept),
}

/// A warning the file of the released program kept, as the cache keeps it.
#[derive(Clone, Copy, Serialize, Deserialize)]
enum CachedKept {
    EdgesDropped { asked: u32, dropped: u32 },
    FoundByPlace,
    KeptAsItCame,
    SteppedBack,
}

/// A step of resolution.
#[derive(Clone, Copy, Serialize, Deserialize)]
enum CachedFoundBy {
    Absorbed,
    CanonicalEdge,
    SameRecipe,
    Place,
    OtherPiece,
    OnlyFace,
}

/// A reference carried onto another name.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct CachedFound {
    was: NameId,
    now: NameId,
    by: CachedFoundBy,
}

/// Where a piece stood.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct CachedPiece {
    slot: BodySlot,
    at: Point3,
}

/// One node.
#[derive(Serialize, Deserialize)]
pub(super) struct CachedNode {
    node: Id<Node>,
    recipe: Bits,
    outcome: CachedOutcome,
    notes: Vec<CachedNote>,
    outputs: Vec<CachedKey>,
    resolved: Vec<CachedFound>,
    pieces: Vec<CachedPiece>,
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
        let mut notes = Vec::new();
        for note in &derived.notes {
            match note {
                NodeNote::Landing(LandingNote::SteppedBack { by }) => {
                    notes.push(CachedNote::SteppedBack { share: by.share });
                }
                NodeNote::Landing(LandingNote::EdgesDropped { asked, dropped }) => {
                    notes.push(CachedNote::EdgesDropped { asked: *asked, dropped: dropped.clone() });
                }
                NodeNote::Landing(LandingNote::RanOut { over }) => {
                    notes.push(CachedNote::RanOut { share: over.share });
                }
                // a body kept as it came is held as built, with the warning of it kept: the reason the door gave is not
                // held, and opened again it is not laid anew
                NodeNote::Landing(LandingNote::KeptAsItCame { .. }) => {
                    notes.push(CachedNote::Kept(CachedKept::KeptAsItCame));
                }
                NodeNote::FoundByPlace { was, now } => notes.push(CachedNote::FoundByPlace { was: *was, now: *now }),
                NodeNote::Kept(kept) => notes.push(CachedNote::Kept(match *kept {
                    KeptNote::EdgesDropped { asked, dropped } => CachedKept::EdgesDropped { asked, dropped },
                    KeptNote::FoundByPlace => CachedKept::FoundByPlace,
                    KeptNote::KeptAsItCame => CachedKept::KeptAsItCame,
                    KeptNote::SteppedBack => CachedKept::SteppedBack,
                })),
            }
        }
        if matches!(outcome, CachedOutcome::NotReached) {
            *owed = Owed::Run;
        }
        CachedNode {
            node,
            recipe: Bits::of(derived.recipe.bits()),
            outcome,
            notes,
            outputs: derived.outputs.iter().map(|k| CachedKey::of(*k)).collect(),
            resolved: derived
                .resolved
                .iter()
                .map(|f| CachedFound { was: f.was, now: f.now, by: found_by(f.by) })
                .collect(),
            pieces: derived.pieces.pieces.iter().map(|p| CachedPiece { slot: p.slot, at: p.at }).collect(),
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
        let notes = self
            .notes
            .into_iter()
            .map(|note| match note {
                CachedNote::SteppedBack { share } => {
                    NodeNote::Landing(LandingNote::SteppedBack { by: Relative { share } })
                }
                CachedNote::EdgesDropped { asked, dropped } => {
                    NodeNote::Landing(LandingNote::EdgesDropped { asked, dropped })
                }
                CachedNote::RanOut { share } => NodeNote::Landing(LandingNote::RanOut { over: Relative { share } }),
                CachedNote::FoundByPlace { was, now } => NodeNote::FoundByPlace { was, now },
                CachedNote::Kept(kept) => NodeNote::Kept(match kept {
                    CachedKept::EdgesDropped { asked, dropped } => KeptNote::EdgesDropped { asked, dropped },
                    CachedKept::FoundByPlace => KeptNote::FoundByPlace,
                    CachedKept::KeptAsItCame => KeptNote::KeptAsItCame,
                    CachedKept::SteppedBack => KeptNote::SteppedBack,
                }),
            })
            .collect();
        let derived = NodeDerived {
            recipe: RecipeKey::from_bits(self.recipe.get()),
            outcome,
            notes,
            outputs: self.outputs.into_iter().map(CachedKey::key).collect(),
            resolved: self.resolved.into_iter().map(|f| Found { was: f.was, now: f.now, by: by_of(f.by) }).collect(),
            pieces: PieceMemo { pieces: self.pieces.into_iter().map(|p| PieceAt { slot: p.slot, at: p.at }).collect() },
        };
        NodeRead { id: self.node, derived }
    }
}

/// A node read back.
pub(super) struct NodeRead {
    pub(super) id: Id<Node>,
    pub(super) derived: NodeDerived,
}

fn found_by(by: FoundBy) -> CachedFoundBy {
    match by {
        FoundBy::Absorbed => CachedFoundBy::Absorbed,
        FoundBy::CanonicalEdge => CachedFoundBy::CanonicalEdge,
        FoundBy::SameRecipe => CachedFoundBy::SameRecipe,
        FoundBy::Place => CachedFoundBy::Place,
        FoundBy::OtherPiece => CachedFoundBy::OtherPiece,
        FoundBy::OnlyFace => CachedFoundBy::OnlyFace,
    }
}

fn by_of(by: CachedFoundBy) -> FoundBy {
    match by {
        CachedFoundBy::Absorbed => FoundBy::Absorbed,
        CachedFoundBy::CanonicalEdge => FoundBy::CanonicalEdge,
        CachedFoundBy::SameRecipe => FoundBy::SameRecipe,
        CachedFoundBy::Place => FoundBy::Place,
        CachedFoundBy::OtherPiece => FoundBy::OtherPiece,
        CachedFoundBy::OnlyFace => FoundBy::OnlyFace,
    }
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
    points: String,
    junction: CachedJunction,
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
    triangles: String,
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

/// One body.
#[derive(Serialize, Deserialize)]
pub(super) struct CachedBody {
    key: CachedKey,
    mesh: CachedMesh,
    faces: Vec<CachedFace>,
    edges: Vec<CachedEdge>,
    lines: Vec<CachedLine>,
    vertices: Vec<CachedVertex>,
    sheet: CachedSheet,
    surfaces: Vec<CachedSurface>,
    axes: Vec<CachedAxis>,
    normals: Vec<CachedNormal>,
    owner: Id<ComponentRec>,
    consumed_by: Option<Id<Node>>,
    shape: CachedShape,
    colours: Vec<CachedColour>,
}

impl CachedBody {
    pub(super) fn of(key: BodyKey, body: &BodyDerived) -> CachedBody {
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
                points: points_text(&l.points),
                junction: match l.junction {
                    Junction::Sharp { lean: None } => CachedJunction::Sharp,
                    Junction::Sharp { lean: Some(Lean::Convex) } => CachedJunction::Convex,
                    Junction::Sharp { lean: Some(Lean::Concave) } => CachedJunction::Concave,
                    Junction::Smooth => CachedJunction::Smooth,
                    Junction::Seam => CachedJunction::Seam,
                },
            })
            .collect();
        CachedBody {
            key: CachedKey::of(key),
            mesh: CachedMesh::of(body.built.mesh()),
            faces: body
                .built
                .faces()
                .iter()
                .map(|f| CachedFace { name: f.name, triangles: triangles_text(f.face.triangles()) })
                .collect(),
            edges,
            lines,
            vertices: body.vertices.iter().map(CachedVertex::of).collect(),
            sheet: match body.sheet {
                Sheetness::Solid => CachedSheet::Solid,
                Sheetness::Sheet => CachedSheet::Sheet,
                Sheetness::Mesh => CachedSheet::Mesh,
            },
            surfaces: body
                .surfaces
                .iter()
                .map(|(name, kind)| CachedSurface { name: *name, kind: surface_kind(*kind) })
                .collect(),
            axes: body.axes.iter().map(|(name, line)| CachedAxis { name: *name, line: *line }).collect(),
            normals: body.normals.iter().map(|(name, normal)| CachedNormal { name: *name, normal: *normal }).collect(),
            owner: body.owner,
            consumed_by: body.consumed_by,
            shape: match body.shape {
                ShapeHeld::InKernel | ShapeHeld::BlobOnly => CachedShape::Exact,
                ShapeHeld::None => CachedShape::Nowhere,
            },
            colours: body
                .face_colours
                .iter()
                .map(|(name, colour)| CachedColour { name: *name, colour: *colour })
                .collect(),
        }
    }

    /// The body read back as a document opened from its bundle holds it: an exact shape only in a blob. `None` when
    /// its faces do not fit its mesh.
    pub(super) fn read(self) -> Option<BodyRead> {
        let faces = self
            .faces
            .into_iter()
            .map(|f| Some(FaceTriangles { name: f.name, triangles: triangles_of(&f.triangles)? }))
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
        let built = Built::new(self.mesh.read()?, faces, edges).ok()?;
        let lines = self
            .lines
            .into_iter()
            .map(|l| {
                Some(EdgeLine {
                    name: l.name,
                    points: points_of(&l.points)?,
                    junction: match l.junction {
                        CachedJunction::Sharp => Junction::Sharp { lean: None },
                        CachedJunction::Convex => Junction::Sharp { lean: Some(Lean::Convex) },
                        CachedJunction::Concave => Junction::Sharp { lean: Some(Lean::Concave) },
                        CachedJunction::Smooth => Junction::Smooth,
                        CachedJunction::Seam => Junction::Seam,
                    },
                })
            })
            .collect::<Option<Vec<_>>>()?;
        let derived = BodyDerived {
            built: Arc::new(built),
            sheet: match self.sheet {
                CachedSheet::Solid => Sheetness::Solid,
                CachedSheet::Sheet => Sheetness::Sheet,
                CachedSheet::Mesh => Sheetness::Mesh,
            },
            surfaces: Arc::new(self.surfaces.into_iter().map(|s| (s.name, kind_of(s.kind))).collect()),
            axes: Arc::new(self.axes.into_iter().map(|a| (a.name, a.line)).collect()),
            normals: Arc::new(self.normals.into_iter().map(|n| (n.name, n.normal)).collect()),
            owner: self.owner,
            consumed_by: self.consumed_by,
            shape: match self.shape {
                CachedShape::Exact => ShapeHeld::BlobOnly,
                CachedShape::Nowhere => ShapeHeld::None,
            },
            face_colours: Arc::new(self.colours.into_iter().map(|c| (c.name, c.colour)).collect()),
            lines: Arc::new(lines),
            vertices: Arc::new(self.vertices.into_iter().map(CachedVertex::read).collect()),
            lighter: LighterMemo::default(),
        };
        Some(BodyRead { key: self.key.key(), derived })
    }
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
    projected: Vec<CachedCurve>,
    to_lay: Vec<CachedToLay>,
}

impl CachedSketch {
    pub(super) fn of(sketch: Id<SketchRec>, derived: &SketchDerived) -> CachedSketch {
        CachedSketch {
            sketch,
            frame: derived.frame,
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
    Plane { frame: Frame3 },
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
            DatumPlace::Plane(frame) => CachedPlace::Plane { frame },
            DatumPlace::Axis(line) => CachedPlace::Axis { line },
            DatumPlace::Point(at) => CachedPlace::Point { at },
        };
        CachedDatum { datum, place }
    }

    pub(super) fn place(self) -> DatumPlace {
        match self.place {
            CachedPlace::Plane { frame } => DatumPlace::Plane(frame),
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
