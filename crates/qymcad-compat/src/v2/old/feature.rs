//! The timeline as schema 2 wrote it: a node per step, its kind with the numbers typed into it, the bodies it made by
//! the ids of their meshes, and every reference to geometry as a query over descriptors of names.

use serde::Deserialize;

use super::names::{FaceKey, Ref};
use super::shape::{Uv, Xyz, positional};
use super::sketch::BasePlane;

/// A node of the timeline.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct FeatureNode {
    pub(crate) id: u64,
    pub(crate) name: String,
    pub(crate) kind: FeatureKind,
    #[serde(default)]
    pub(crate) parent: Option<u64>,
    #[serde(default)]
    pub(crate) suppressed: bool,
}

/// A piece a cut left, by the body it is and where it stood. Where it stood is the rebuild's memo; only the body is
/// read.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct CutPiece {
    pub(crate) body: u64,
}

/// Which way a tool grows from its sketch plane.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub(crate) enum Reach {
    #[default]
    Forward,
    Backward,
    BothWays,
}

/// How far a tool goes and which way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub(crate) struct Extent {
    #[serde(default)]
    pub(crate) through: bool,
    #[serde(default)]
    pub(crate) reach: Reach,
}

/// The mode of a chamfer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub(crate) enum ChamferMode {
    #[default]
    Symmetric,
    TwoDist,
    DistAngle,
}

/// Where the wall of a shell goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub(crate) enum ShellSide {
    #[default]
    Inward,
    Outward,
    Centred,
}

/// A path of a sweep along edges of a body.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct EdgePath {
    pub(crate) body: u64,
    pub(crate) edges: Ref,
}

/// The profile family of a thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum ThreadStandard {
    MetricIso,
    TrapezoidalTr,
    Acme,
    RoundRd,
    Buttress,
    Custom,
}

/// A thread by its standard and size.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[expect(clippy::struct_excessive_bools, reason = "the shape schema 2 wrote, read as it is: two switches of a thread")]
pub(crate) struct ThreadSpec {
    pub(crate) standard: ThreadStandard,
    pub(crate) nominal_d: f64,
    pub(crate) pitch: f64,
    pub(crate) starts: u32,
    pub(crate) left: bool,
    pub(crate) internal: bool,
    pub(crate) fit: f64,
    pub(crate) crest_r: Option<f64>,
    pub(crate) root_r: Option<f64>,
    pub(crate) custom_depth: f64,
    #[serde(default = "default_custom_angle")]
    pub(crate) custom_angle: f64,
}

/// The included angle of a custom thread profile a file written before the angle was kept takes.
fn default_custom_angle() -> f64 {
    60.0
}

/// An auger.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub(crate) struct AugerSpec {
    pub(crate) outer_d: f64,
    pub(crate) pitch: f64,
    pub(crate) thickness: f64,
    pub(crate) starts: u32,
    pub(crate) left: bool,
    pub(crate) edge_r: f64,
}

positional!(
    /// A body and a planar face of it: what a split, a split of faces or a mirror reads its plane off.
    BodyFace { body: u64, face: FaceKey }
);

positional!(
    /// A radius set at a vertex of a fillet.
    VertexRadius { vertex: Ref, radius: f64 }
);

positional!(
    /// A further direction of a linear pattern of components: the direction, the step and the count.
    CompRow { dir: Xyz, step: f64, count: u32 }
);

positional!(
    /// The second and the third direction of a linear pattern of components.
    CompMore { second: CompRow, third: CompRow }
);

/// The second and third directions of a linear pattern of components that holds only its first.
fn one_way() -> CompMore {
    let row = |dir: Xyz| CompRow { dir, step: 0.0, count: 1 };
    CompMore { second: row(Xyz { x: 0.0, y: 1.0, z: 0.0 }), third: row(Xyz { x: 0.0, y: 0.0, z: 1.0 }) }
}

/// The layout of a pattern of components.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) enum CompPatternKind {
    Linear {
        dir: Xyz,
        step: f64,
        count: u32,
        #[serde(default = "one_way")]
        more: CompMore,
    },
    Circular {
        origin: Xyz,
        dir: Xyz,
        angle: f64,
        count: u32,
        #[serde(default)]
        axis: u64,
    },
}

/// The factor an imported file was taken at, for a file written before it was kept.
fn unit_scale() -> f64 {
    1.0
}

/// The kinds of node, with the numbers typed into each and the bodies each made.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) enum FeatureKind {
    Sketch {
        sketch: u64,
    },
    Plane {
        plane: u64,
    },
    DatumPoint {
        point: u64,
    },
    DatumAxis {
        axis: u64,
    },
    Extrude {
        sketch: u64,
        #[serde(default)]
        profiles: Vec<u64>,
        height: f64,
        #[serde(default)]
        reach: Reach,
        #[serde(default)]
        down: f64,
        #[serde(default)]
        fill: Vec<u64>,
        body: u64,
    },
    Revolve {
        sketch: u64,
        #[serde(default)]
        profiles: Vec<u64>,
        axis: u8,
        angle: f64,
        #[serde(default)]
        axis_datum: u64,
        #[serde(default)]
        axis_line: u64,
        #[serde(default)]
        reach: Reach,
        #[serde(default)]
        src: u64,
        #[serde(default)]
        op: u8,
        body: u64,
        #[serde(default)]
        pieces: Vec<CutPiece>,
    },
    Sweep {
        sketch: u64,
        #[serde(default)]
        profiles: Vec<u64>,
        path_sketch: u64,
        #[serde(default)]
        path: u64,
        #[serde(default)]
        along: Option<EdgePath>,
        #[serde(default)]
        src: u64,
        #[serde(default)]
        op: u8,
        body: u64,
        #[serde(default)]
        pieces: Vec<CutPiece>,
    },
    Loft {
        sketches: Vec<u64>,
        #[serde(default)]
        contours: Vec<u64>,
        #[serde(default)]
        ruled: bool,
        #[serde(default)]
        src: u64,
        #[serde(default)]
        op: u8,
        #[serde(default)]
        surface: bool,
        body: u64,
        #[serde(default)]
        pieces: Vec<CutPiece>,
    },
    Box3 {
        dx: f64,
        dy: f64,
        dz: f64,
        body: u64,
    },
    Cylinder {
        r: f64,
        h: f64,
        body: u64,
    },
    Sphere {
        r: f64,
        body: u64,
    },
    Combine {
        src: u64,
        sketch: u64,
        #[serde(default)]
        profiles: Vec<u64>,
        height: f64,
        op: u8,
        #[serde(default)]
        extent: Extent,
        #[serde(default)]
        down: f64,
        #[serde(default)]
        fill: Vec<u64>,
        body: u64,
        #[serde(default)]
        pieces: Vec<CutPiece>,
    },
    Fillet {
        src: u64,
        radius: f64,
        edges: Ref,
        #[serde(default)]
        at_vertices: Vec<VertexRadius>,
        body: u64,
    },
    Patch {
        src: u64,
        edges: Ref,
        #[serde(default)]
        tangent: bool,
        body: u64,
    },
    SurfaceReplace {
        src: u64,
        faces: Ref,
        surface: u64,
        body: u64,
    },
    Trim {
        src: u64,
        tool: u64,
        keep: Xyz,
        body: u64,
    },
    Stitch {
        parts: Vec<u64>,
        tol: f64,
        body: u64,
    },
    MeshSolid {
        src: u64,
        body: u64,
        #[serde(default)]
        simplify: f64,
    },
    MeshRecognised {
        src: u64,
        body: u64,
        tol: f64,
        sharp: f64,
        #[serde(default)]
        simplify: f64,
    },
    FaceCopy {
        src: u64,
        faces: Ref,
        body: u64,
    },
    OffsetSurface {
        src: u64,
        faces: Ref,
        dist: f64,
        body: u64,
    },
    Chamfer {
        src: u64,
        dist: f64,
        edges: Ref,
        #[serde(default)]
        mode: ChamferMode,
        #[serde(default)]
        d2: f64,
        #[serde(default)]
        flip: bool,
        #[serde(default)]
        ref_face: u32,
        body: u64,
    },
    Cone {
        r1: f64,
        r2: f64,
        h: f64,
        body: u64,
    },
    Torus {
        major: f64,
        minor: f64,
        body: u64,
    },
    Prism {
        r: f64,
        n: u32,
        h: f64,
        body: u64,
    },
    Shell {
        src: u64,
        thickness: f64,
        faces: Ref,
        #[serde(default)]
        side: ShellSide,
        body: u64,
    },
    Draft {
        src: u64,
        faces: Ref,
        neutral: Ref,
        angle: f64,
        #[serde(default)]
        flip: bool,
        body: u64,
    },
    LinearArray {
        src: u64,
        dx: f64,
        dy: f64,
        dz: f64,
        count: u32,
        #[serde(default)]
        dx2: f64,
        #[serde(default)]
        dy2: f64,
        #[serde(default)]
        dz2: f64,
        #[serde(default)]
        count2: u32,
        #[serde(default)]
        dx3: f64,
        #[serde(default)]
        dy3: f64,
        #[serde(default)]
        dz3: f64,
        #[serde(default)]
        count3: u32,
        body: u64,
    },
    CircularArray {
        src: u64,
        count: u32,
        angle: f64,
        #[serde(default)]
        axis: u64,
        body: u64,
    },
    MirrorPart {
        src_comp: u64,
        #[serde(default)]
        ln: Xyz,
        body: u64,
    },
    Thicken {
        src: u64,
        face: u32,
        thickness: f64,
        #[serde(default)]
        join: u64,
        body: u64,
    },
    SplitFace {
        src: u64,
        plane: u8,
        datum: u64,
        offset: f64,
        body: u64,
        #[serde(default)]
        face: Option<BodyFace>,
    },
    PartInstance {
        src_comp: u64,
        body: u64,
    },
    ComponentPattern {
        src: u64,
        kind: CompPatternKind,
        copies: Vec<u64>,
        bodies: Vec<u64>,
    },
    Mirror {
        src: u64,
        plane: u8,
        keep: bool,
        #[serde(default)]
        datum: u64,
        body: u64,
        #[serde(default)]
        face: Option<BodyFace>,
    },
    Hole {
        src: u64,
        face: Ref,
        point: Xyz,
        normal: Xyz,
        diameter: f64,
        depth: f64,
        #[serde(default)]
        kind: u8,
        #[serde(default)]
        dia2: f64,
        #[serde(default)]
        depth2: f64,
        #[serde(default)]
        sketch: u64,
        #[serde(default)]
        flip: bool,
        #[serde(default)]
        shift: Uv,
        body: u64,
        #[serde(default)]
        pieces: Vec<CutPiece>,
    },
    Thread {
        src: u64,
        edge: u32,
        spec: ThreadSpec,
        length: f64,
        #[serde(default)]
        lead_in: f64,
        #[serde(default)]
        lead_out: f64,
        body: u64,
    },
    Auger {
        src: u64,
        edge: u32,
        spec: AugerSpec,
        length: f64,
        #[serde(default)]
        lead_in: f64,
        #[serde(default)]
        lead_out: f64,
        body: u64,
    },
    RemoveFace {
        src: u64,
        faces: Ref,
        body: u64,
    },
    SplitBody {
        src: u64,
        plane: u8,
        datum: u64,
        offset: f64,
        bodies: Vec<u64>,
        #[serde(default)]
        face: Option<BodyFace>,
    },
    PushFace {
        src: u64,
        face: Ref,
        dist: f64,
        body: u64,
    },
    Move {
        src: u64,
        mat: [f64; 12],
        body: u64,
    },
    Piece {
        src: u64,
        body: u64,
    },
    BodyBoolean {
        a: u64,
        b: u64,
        op: u8,
        body: u64,
        #[serde(default)]
        pieces: Vec<CutPiece>,
    },
    Import {
        body: u64,
        source: u64,
        solid: u32,
        #[serde(default = "unit_scale")]
        scale: f64,
    },
    MeshPiece {
        body: u64,
        source: u64,
        piece: u32,
        #[serde(default = "unit_scale")]
        scale: f64,
    },
}

/// The tilt of a datum plane, in degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
pub(crate) struct PlaneTilt {
    pub(crate) about_x: f64,
    pub(crate) about_y: f64,
}

/// How a datum plane is placed.
#[derive(Clone, Debug, PartialEq, Default, Deserialize)]
pub(crate) enum PlaneDef {
    #[default]
    Manual,
    OffsetBase {
        base: BasePlane,
        dist: f64,
    },
    OffsetFace {
        body: u64,
        face: FaceKey,
        dist: f64,
    },
    OffsetPlane {
        plane: u64,
        dist: f64,
    },
    FaceGone,
    PlaneGone,
}

/// A datum plane: where it stood when last resolved (`origin`, `normal`), its turn, its tilt and its definition.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct WorkPlane {
    #[serde(default)]
    pub(crate) id: u64,
    pub(crate) name: String,
    pub(crate) origin: Xyz,
    pub(crate) normal: Xyz,
    pub(crate) rot_deg: f64,
    #[serde(default)]
    pub(crate) tilt: PlaneTilt,
    #[serde(default)]
    pub(crate) def: PlaneDef,
}

/// How a datum point is placed.
#[derive(Clone, Debug, PartialEq, Default, Deserialize)]
pub(crate) enum PointDef {
    #[default]
    Manual,
    AtVertex {
        body: u64,
        edge: u32,
        end: bool,
    },
}

/// A datum point: where it stood, and how it is placed.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct DatumPoint {
    #[serde(default)]
    pub(crate) id: u64,
    pub(crate) name: String,
    pub(crate) at: Xyz,
    #[serde(default)]
    pub(crate) def: PointDef,
}

/// How a datum axis is placed.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) enum AxisDef {
    Manual { origin: Xyz, dir: Xyz },
    TwoPoints { a: u64, b: u64 },
    FromEdge { body: u64, edge: u32 },
    FromFace { body: u64, face: u32 },
}

impl Default for AxisDef {
    fn default() -> AxisDef {
        AxisDef::Manual { origin: Xyz::default(), dir: Xyz { x: 0.0, y: 0.0, z: 1.0 } }
    }
}

/// A datum axis.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct DatumAxis {
    #[serde(default)]
    pub(crate) id: u64,
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) def: AxisDef,
}
