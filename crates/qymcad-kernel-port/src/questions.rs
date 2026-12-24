//! Every question the kernel answers about held bodies, and the answer of each, named per question. The one job owned
//! here is "ask the kernel without building": every question is answered on copies, so asking moves nothing. Whether
//! a work will build is not a question: a tool tries the work itself (`KernelSession::trial`, the door with its heal
//! and its judge), the one answer to it.

use std::collections::BTreeMap;
use std::sync::Arc;

use qymcad_math::{AxisLine, Box3, Length, Placement, Point3, Unit3};
use qymcad_mesh::{Built, MeshEdge};

use crate::{BodyKey, FaceOn, NameId, PartKey, StationCount, Volume};

/// A body placed for a clash question: which body, the part it belongs to, and where it stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedBody {
    /// The body.
    pub body: BodyKey,
    /// Its part: bodies of one part are not asked about each other.
    pub part: PartKey,
    /// Where it stands in the assembly.
    pub place: Placement,
}

/// A question about held bodies.
#[derive(Clone, Debug, PartialEq)]
pub enum Question {
    /// Which bodies of different parts go into each other.
    Clashes {
        /// The bodies placed.
        bodies: Vec<PlacedBody>,
    },
    /// The axis of a round face (cylinder, cone, sphere centre line, torus).
    FaceAxis {
        /// The face.
        face: FaceOn,
    },
    /// The edges of a body with their geometry.
    Edges {
        /// The body.
        body: BodyKey,
    },
    /// The edges bounding a face.
    FaceEdges {
        /// The face.
        face: FaceOn,
    },
    /// The edges a blend of `edges` of a body takes, reaching along their tangent chain as `chain` asks: what the tool
    /// lights before Enter as the edges the blend will round, the chains the kernel lays, read without a build.
    BlendChain {
        /// The body.
        body: BodyKey,
        /// The edges asked.
        edges: Vec<NameId>,
        /// How far along tangent edges the blend reaches.
        chain: crate::ChainReach,
    },
    /// The curvature of the two faces of an edge across it, at stations along it: what tells a rounding that meets its
    /// faces tangent only from one that meets them with its curvature (G2).
    EdgeCurvature {
        /// The body.
        body: BodyKey,
        /// The edge.
        edge: NameId,
        /// How many stations, spread evenly along the edge.
        stations: StationCount,
    },
    /// THE RIBBON OF A ROUNDING ASKED OF AN EDGE: the section of the ball of `radius` rolling along it between its two
    /// faces, at stations from end to end - what the view draws where the rounding is refused, so the person sees where
    /// it runs past a face.
    BlendRibbon {
        /// The body.
        body: BodyKey,
        /// The edge.
        edge: NameId,
        /// The radius of the rounding asked.
        radius: Length,
        /// How many stations, spread from end to end.
        stations: StationCount,
    },
    /// The face the first leg of each edge of a chamfer lies on, read as its build reads it - its edges, the side of
    /// its size, the face named, the edges turned: what the preview marks before Enter. No row for an edge bevelled by
    /// one leg.
    ChamferLegs {
        /// The body.
        body: BodyKey,
        /// The chamfer.
        ask: crate::ChamferAsk,
    },
    /// Whether a body is a sound solid.
    Validity {
        /// The body.
        body: BodyKey,
    },
    /// The exact volume of a body.
    Volume {
        /// The body.
        body: BodyKey,
    },
    /// The solids a body is made of.
    Solids {
        /// The body.
        body: BodyKey,
    },
    /// How many solids a body is made of: the count alone, without the volume and the centre of each that
    /// [`Question::Solids`] measures (measured: 89 % of a rebuild of 12 nodes that only asked the count, 5.2 s).
    SolidCount {
        /// The body.
        body: BodyKey,
    },
    /// The largest tolerance of a body's vertices, edges and faces: how far apart the elements it holds as meeting may
    /// stand - or how far a curve of an edge stands off the face it bounds, where that is farther.
    Tolerance {
        /// The body.
        body: BodyKey,
    },
    /// The faces of a body: kind of surface and place.
    Faces {
        /// The body.
        body: BodyKey,
    },
    /// Whether a body is a solid or a sheet.
    Kind {
        /// The body.
        body: BodyKey,
    },
    /// How many shells, faces, edges and vertices a body has, and how many of its edges bound one face only: what
    /// Euler's count (V - E + F = 2 for each shell without handles) and a closed body (no free edge) are read by.
    Topology {
        /// The body.
        body: BodyKey,
    },
    /// The box around a body, read the way asked.
    Bounds {
        /// The body.
        body: BodyKey,
        /// How the box is read.
        reading: BoxReading,
    },
    /// Whether the result of a blend stands within the body it blends: the check every blend passes before it lands,
    /// refused [`crate::RefusalReason::BlendPastBody`] with the distance where it stands further past.
    BlendKept {
        /// The body blended.
        source: BodyKey,
        /// The result asked about.
        made: BodyKey,
        /// The size of the blend: how far a sound result may stand past the body.
        reach: Length,
    },
    /// What a body holds of what was learnt of it: the check of a sound solid, and the faces the operation that made
    /// it made or trimmed.
    Marks {
        /// The body.
        body: BodyKey,
    },
    /// The triangles of a body to write into a mesh file, at a deflection the export chooses.
    ExportMesh {
        /// The body.
        body: BodyKey,
        /// The largest distance between a face and its triangles.
        deflection: Length,
    },
}

/// How the box of a body is read ([`Question::Bounds`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxReading {
    /// The exact box of the geometry.
    Exact,
    /// The box of the poles of every curve and surface: round the geometry by millimetres, the first box the check
    /// of a blend reads.
    Poles,
    /// The exact box of the faces the operation that made the body made or trimmed alone: the faces it kept stand
    /// where they stood. A body that holds no such faces is boxed whole.
    MadeFaces,
}

/// Whether a body knows the faces the operation that made it made or trimmed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MadeFaces {
    /// They are known of it.
    Known,
    /// They are not: the body was reshaped after the operation, or came from no operation.
    Unknown,
}

/// What a body holds of what was learnt of it ([`Question::Marks`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyMarks {
    /// The check of a sound solid once made; `None` while it was never made.
    pub checked: Option<Validity>,
    /// Whether the faces the operation that made it made or trimmed are known of it.
    pub made_faces: MadeFaces,
}

/// How much two bodies go into each other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Overlap {
    /// They share this volume, more than 1e-3 mm^3.
    Volume {
        /// The shared volume.
        volume: Volume,
    },
    /// The kernel could not measure it: "could not measure" is not "clear of each other", so the pair is told.
    Unmeasured,
}

/// Two bodies of different parts that go into each other, or could not be measured.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clash {
    /// One body.
    pub first: BodyKey,
    /// The other.
    pub second: BodyKey,
    /// How much.
    pub overlap: Overlap,
}

/// The axis of a face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FaceAxis {
    /// The face is round about this axis.
    Axis {
        /// The axis.
        axis: AxisLine,
    },
    /// The face has no axis (a plane, a free surface).
    NotRound,
}

/// Whether the faces on the two sides of an edge meet smoothly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Junction {
    /// Their normals differ by more than 1.5 deg: a blend can round it.
    Sharp {
        /// Which way it goes, told at its middle; `None` where it has not two faces of its own to tell it by.
        lean: Option<Lean>,
    },
    /// Their normals agree within 1.5 deg along the edge: the tangent junction of a blend, nothing to round.
    Smooth,
    /// One face lies on both sides: the seam where a closed surface (a cylinder, a sphere) meets itself. It is no
    /// corner of the body: it is not drawn as an edge and a pick takes no corner on it.
    Seam,
}

/// Which way a sharp edge goes: what a blend of it does to the body. A document keeps it in a rule that chooses edges.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Lean {
    /// Going into either face goes into the body beside the other: an outer corner, a blend takes material off.
    Convex,
    /// Going into either face goes out of the body beside the other: an inner corner, a blend lays material on.
    Concave,
}

impl Junction {
    /// Whether the faces meet at a corner a blend can round, whichever way it goes.
    #[must_use]
    pub fn is_sharp(self) -> bool {
        matches!(self, Junction::Sharp { .. })
    }
}

/// An edge of a body with all the kernel knows of it, in f64 throughout. Its middle has one definition, the point at
/// half its length ([`MeshEdge::middle`]), which picking anchors and naming order both use.
#[derive(Clone, Debug, PartialEq)]
pub struct EdgeInfo {
    /// The edge as the display mesh carries it: name, ends, middle, tangent, circle, the normal of a face beside it.
    pub edge: MeshEdge<NameId>,
    /// The name of the vertex at its start; `None` for a closed edge (a whole circle) whose one vertex is unnamed.
    pub start_vertex: Option<NameId>,
    /// The name of the vertex at its end.
    pub end_vertex: Option<NameId>,
    /// Whether its faces meet smoothly.
    pub junction: Junction,
    /// The curve laid as points: 24 on an analytic curve, 8 per span of a B-spline.
    pub polyline: Vec<Point3>,
}

/// The topology of a body counted ([`Question::Topology`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TopologyCount {
    /// Its shells.
    pub shells: u32,
    /// Its faces.
    pub faces: u32,
    /// Its edges.
    pub edges: u32,
    /// Its vertices.
    pub vertices: u32,
    /// Its edges that bound one face only, seams not counted.
    pub free_edges: u32,
    /// Its edges of no length (at a pole, an apex), counted in `edges`.
    pub degenerated: u32,
    /// The loops of its faces, each face's own: the faces and their inner loops.
    pub wires: u32,
}

impl TopologyCount {
    /// The Euler-Poincare characteristic of its boundary, V - (E - D) + F - (W - F): 2 (S - H) for S closed shells of H
    /// handles, whatever edges of no length a pole leaves and whatever inner loops its faces have.
    #[must_use]
    pub fn characteristic(&self) -> i64 {
        i64::from(self.vertices) - (i64::from(self.edges) - i64::from(self.degenerated)) + i64::from(self.faces)
            - (i64::from(self.wires) - i64::from(self.faces))
    }
}

/// Whether a body is sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Validity {
    /// A sound shape.
    Sound,
    /// A broken one.
    Broken,
}

/// The face the first leg of an edge of a chamfer lies on, told at the middle of the edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FirstLeg {
    /// The edge.
    pub edge: NameId,
    /// The middle of the edge.
    pub at: Point3,
    /// The direction from it into the face of the first leg.
    pub into: Unit3,
    /// The direction of the edge there.
    pub along: Unit3,
    /// The face, where it carries a name.
    pub face: Option<NameId>,
}

/// One section of the ribbon of a rounding along an edge: the point of the edge, the centre of the ball rolling along
/// it there, and the points it touches its two faces at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RibbonSection {
    /// The point of the edge.
    pub at: Point3,
    /// The centre of the ball.
    pub centre: Point3,
    /// Where it touches the first face.
    pub first: Point3,
    /// Where it touches the second face.
    pub second: Point3,
}

/// One station of an edge and the curvature of its two faces across it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurvatureStation {
    /// The point of the edge.
    pub at: Point3,
    /// The direction across the edge in the tangent plane of its first face.
    pub across: Option<Unit3>,
    /// The first face.
    pub first: FaceCurvature,
    /// The second face.
    pub second: FaceCurvature,
}

/// The curvature of one face across an edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaceCurvature {
    /// The face, where it carries a name.
    pub face: Option<NameId>,
    /// The normal curvature across the edge, 1/mm: positive where the face bends away from its outward normal (convex),
    /// negative where it bends toward it (concave).
    pub curvature: f64,
}

/// One solid of a body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SolidInfo {
    /// Its centre of mass.
    pub centre: Point3,
    /// Its volume.
    pub volume: Volume,
    /// The name of its face of the least name: the mark a piece of a body is known by again after the body parts
    /// otherwise, whatever moved it. None where no face of it is named.
    pub mark: Option<NameId>,
}

/// The kind of surface a face lies on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SurfaceKind {
    /// A plane.
    Plane,
    /// A cylinder.
    Cylinder,
    /// A cone.
    Cone,
    /// A sphere.
    Sphere,
    /// A torus.
    Torus,
    /// Any other surface (B-spline, swept, offset).
    Free,
}

/// How many regions of each kind a mesh was split into, or a recognition built faces on: what a person reads before a
/// mesh is recognised.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct KindCounts {
    /// Planes.
    pub plane: u32,
    /// Cylinders.
    pub cylinder: u32,
    /// Cones.
    pub cone: u32,
    /// Spheres.
    pub sphere: u32,
    /// Tori.
    pub torus: u32,
    /// Free forms.
    pub free: u32,
    /// Screw surfaces.
    pub helix: u32,
    /// Coils.
    pub coil: u32,
    /// Regions with no surface, left as mesh.
    pub mesh: u32,
}

/// What a recognition of a mesh comes to as the kernel builds it ([`crate::KernelSession::recognised_kinds`]): the
/// faces of each kind after the rounds that hand a face the kernel cannot build back to the mesh, and how many
/// triangles the regions left as mesh hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct RecognisedKinds {
    /// The faces of each kind, and the regions left as mesh.
    pub counts: KindCounts,
    /// The triangles of the regions left as mesh.
    pub mesh_triangles: u32,
}

/// One face of a body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaceInfo {
    /// Its name.
    pub name: NameId,
    /// The kind of its surface.
    pub kind: SurfaceKind,
    /// The point of its surface at the middle of its parametric bounds.
    pub at: Point3,
    /// The normal there.
    pub normal: Unit3,
    /// The normal of its surface at the middle of the surface's own parameter bounds, the face's trimming not read (an
    /// unbounded direction has its middle at 0): the normal the card of a face writes. For a flat face it is `normal`;
    /// for a curved one it is not (a quarter round of a fillet points elsewhere). `None` when the surface gives no
    /// normal there.
    pub surface_normal: Option<Unit3>,
    /// The axis of a round face (a cylinder, a cone), read with the face.
    pub axis: FaceAxis,
}

/// The kind of surface and the axis of every face of a body, as the kernel reads them with its faces in one answer
/// ([`Question::Faces`]): what a reader of a body - drawn or derived - takes a cylinder, a plane, an axis from. Made
/// by [`FaceKinds::of`], the one reading of a list of faces into these maps, or read back from where they were kept
/// ([`FaceKinds::kept`]). Empty for a body no kernel laid.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FaceKinds {
    surfaces: Arc<BTreeMap<NameId, SurfaceKind>>,
    axes: Arc<BTreeMap<NameId, AxisLine>>,
}

/// The surfaces and the axes of a body as a file keeps them, or as they were found in a bare mesh.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KindsKept {
    /// The surface of each face.
    pub surfaces: BTreeMap<NameId, SurfaceKind>,
    /// The axis of each round face.
    pub axes: BTreeMap<NameId, AxisLine>,
}

impl FaceKinds {
    /// THE KINDS OF `faces`: the surface of each, the axis of each round one (a face the kernel finds no axis of is
    /// left out). Read with the faces in one answer: asked face by face, a body of 2000 holes took 6.2 s, 18 times the
    /// 0.34 s of 500.
    #[must_use]
    pub fn of(faces: &[FaceInfo]) -> FaceKinds {
        let surfaces = faces.iter().map(|face| (face.name, face.kind)).collect();
        let axes = faces
            .iter()
            .filter_map(|face| match face.axis {
                FaceAxis::Axis { axis } => Some((face.name, axis)),
                FaceAxis::NotRound => None,
            })
            .collect();
        FaceKinds { surfaces: Arc::new(surfaces), axes: Arc::new(axes) }
    }

    /// THE KINDS KEPT with a body in a file, read back as they were.
    #[must_use]
    pub fn kept(kept: KindsKept) -> FaceKinds {
        FaceKinds { surfaces: Arc::new(kept.surfaces), axes: Arc::new(kept.axes) }
    }

    /// The kind of the surface of the face `name`; `None` for a face not read (a body of a bare mesh).
    #[must_use]
    pub fn surface(&self, name: NameId) -> Option<SurfaceKind> {
        self.surfaces.get(&name).copied()
    }

    /// The axis of the round face `name`, in the frame of the body.
    #[must_use]
    pub fn axis(&self, name: NameId) -> Option<AxisLine> {
        self.axes.get(&name).copied()
    }

    /// The surface of every face read, by its name.
    #[must_use]
    pub fn surfaces(&self) -> &BTreeMap<NameId, SurfaceKind> {
        &self.surfaces
    }

    /// The axis of every round face, by its name.
    #[must_use]
    pub fn axes(&self) -> &BTreeMap<NameId, AxisLine> {
        &self.axes
    }
}

/// What a body is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyKind {
    /// A solid: it has a volume, it is exported to manufacturing, it counts as the one body of a part.
    Solid,
    /// A sheet: a surface with no volume.
    Sheet,
}

/// The answer of each question, in the variant of its name.
#[derive(Clone, Debug)]
pub enum Answer {
    /// [`Question::Clashes`].
    Clashes(Vec<Clash>),
    /// [`Question::FaceAxis`].
    FaceAxis(FaceAxis),
    /// [`Question::Edges`].
    Edges(Vec<EdgeInfo>),
    /// [`Question::FaceEdges`].
    FaceEdges(Vec<NameId>),
    /// [`Question::BlendChain`]: every edge the blend takes, each once.
    BlendChain(Vec<NameId>),
    /// [`Question::EdgeCurvature`]: the stations where both faces have their curvature defined; none for an edge with
    /// no two faces of its own (a seam, the point of a pole, a free edge).
    EdgeCurvature(Vec<CurvatureStation>),
    /// [`Question::BlendRibbon`]: the sections from end to end; none for an edge with no two faces of its own or that
    /// goes neither way.
    BlendRibbon(Vec<RibbonSection>),
    /// [`Question::ChamferLegs`]: each edge bevelled by two legs or a leg and an angle, once.
    ChamferLegs(Vec<FirstLeg>),
    /// [`Question::Validity`].
    Validity(Validity),
    /// [`Question::Volume`].
    Volume(Volume),
    /// [`Question::Solids`].
    Solids(Vec<SolidInfo>),
    /// [`Question::SolidCount`].
    SolidCount(u32),
    /// [`Question::Tolerance`].
    Tolerance(Length),
    /// [`Question::Faces`].
    Faces(Vec<FaceInfo>),
    /// [`Question::Kind`].
    Kind(BodyKind),
    /// [`Question::Topology`].
    Topology(TopologyCount),
    /// [`Question::Bounds`].
    Bounds(Box3),
    /// [`Question::BlendKept`]: the result stands within the body.
    BlendKept,
    /// [`Question::Marks`].
    Marks(BodyMarks),
    /// [`Question::ExportMesh`].
    ExportMesh(Built<NameId>),
}
