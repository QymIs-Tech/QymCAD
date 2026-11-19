//! The sketch as schema 2 wrote it: points by id, curves on points, constraints without ids (a dimension carried its
//! value, its formula and its label in the constraint itself), figures, patterns, texts, notes, projections, offsets,
//! the plane and the frame of reference.

use serde::Deserialize;

use super::names::FaceKey;
use super::shape::{IdFour, IdPair, Uv};

/// A point of a plane: the sketch's own two coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub(crate) struct Point2 {
    pub(crate) x: f64,
    pub(crate) y: f64,
}

/// A base plane of the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub(crate) enum BasePlane {
    #[default]
    XY,
    XZ,
    YZ,
}

/// Where a sketch lies.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) enum SketchPlane {
    World(BasePlane),
    Datum(u64),
    Face(u64, FaceKey),
}

impl Default for SketchPlane {
    fn default() -> SketchPlane {
        SketchPlane::World(BasePlane::XY)
    }
}

/// Which way an arc runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum Winding {
    Ccw,
    Cw,
}

/// Whether a spline closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum Ends {
    Open,
    Closed,
}

/// The stretch of an ellipse an arc of it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) struct EllipseSpan {
    pub(crate) from: u64,
    pub(crate) to: u64,
    pub(crate) winding: Winding,
}

/// The tangents of a spline at a node; `None` is the automatic one (arriving) or the one it arrives by (leaving).
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub(crate) struct Handle {
    #[serde(default)]
    pub(crate) arrive: Option<Uv>,
    #[serde(default)]
    pub(crate) leave: Option<Uv>,
}

/// The kinds of curve.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) enum EntityKind {
    Line {
        a: u64,
        b: u64,
    },
    Arc {
        center: u64,
        a: u64,
        b: u64,
        ccw: bool,
    },
    Circle {
        center: u64,
        r: f64,
    },
    Ellipse {
        c: u64,
        ma: u64,
        mi: u64,
        #[serde(default)]
        span: Option<EllipseSpan>,
    },
    Spline {
        nodes: Vec<u64>,
        handles: Vec<Handle>,
        ends: Ends,
    },
}

/// A point of a sketch.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub(crate) struct SketchPoint {
    pub(crate) id: u64,
    pub(crate) x: f64,
    pub(crate) y: f64,
}

/// A curve of a sketch.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct SketchEntity {
    pub(crate) id: u64,
    pub(crate) kind: EntityKind,
    #[serde(default)]
    pub(crate) construction: bool,
}

/// A curve as a constraint names it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) enum CurveRef {
    Point {
        p: u64,
    },
    Line {
        a: u64,
        b: u64,
    },
    Round {
        c: u64,
    },
    Arc {
        c: u64,
        a: u64,
        b: u64,
        winding: Winding,
    },
    Oval {
        c: u64,
        ma: u64,
        mi: u64,
        #[serde(default)]
        span: Option<EllipseSpan>,
    },
    Spline {
        curve: u64,
    },
}

/// A constraint or a dimension. A dimension's `off` and `at` say where its label stands, `expr` is its formula (empty
/// for a number), `driven` makes it a reference.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) enum Constraint {
    Fixed {
        p: u64,
    },
    Horizontal {
        a: u64,
        b: u64,
    },
    Vertical {
        a: u64,
        b: u64,
    },
    Orientation {
        a: u64,
        b: u64,
        deg: f64,
    },
    Coincident {
        a: u64,
        b: u64,
    },
    Distance {
        a: u64,
        b: u64,
        d: f64,
        #[serde(default)]
        off: f64,
        #[serde(default)]
        expr: String,
        #[serde(default)]
        driven: bool,
        #[serde(default)]
        axis: u8,
        #[serde(default)]
        at: Option<f64>,
    },
    Parallel {
        a: u64,
        b: u64,
        c: u64,
        d: u64,
    },
    Perpendicular {
        a: u64,
        b: u64,
        c: u64,
        d: u64,
    },
    Equal {
        a: u64,
        b: u64,
        c: u64,
        d: u64,
    },
    Angle {
        a: u64,
        b: u64,
        c: u64,
        deg: f64,
        #[serde(default)]
        expr: String,
        #[serde(default)]
        driven: bool,
        #[serde(default)]
        off: f64,
        #[serde(default)]
        at: Option<f64>,
    },
    Collinear {
        a: u64,
        b: u64,
        c: u64,
        d: u64,
    },
    Midpoint {
        p: u64,
        a: u64,
        b: u64,
    },
    Tangent {
        a: u64,
        b: u64,
        c: u64,
        r: f64,
    },
    CircleTangent {
        c1: u64,
        c2: u64,
        external: bool,
    },
    Symmetric {
        a: u64,
        b: u64,
        la: u64,
        lb: u64,
    },
    PointOnLine {
        p: u64,
        a: u64,
        b: u64,
    },
    EqualRadius {
        c1: u64,
        c2: u64,
    },
    PointOnCircle {
        p: u64,
        c: u64,
    },
    PointOnEllipse {
        p: u64,
        c: u64,
        ma: u64,
        mi: u64,
    },
    PointOnCurve {
        p: u64,
        on: CurveRef,
    },
    TangentCurves {
        one: CurveRef,
        other: CurveRef,
        #[serde(default)]
        near: Option<Uv>,
        #[serde(default)]
        end: Option<u64>,
    },
    Concentric {
        c1: u64,
        c2: u64,
    },
    AngleLines {
        a: u64,
        b: u64,
        c: u64,
        d: u64,
        deg: f64,
        #[serde(default)]
        expr: String,
        #[serde(default)]
        driven: bool,
        #[serde(default)]
        off: f64,
        #[serde(default)]
        at: Option<f64>,
    },
    Diameter {
        c: u64,
        d: f64,
        #[serde(default)]
        off: f64,
        #[serde(default)]
        expr: String,
        #[serde(default)]
        driven: bool,
        #[serde(default)]
        diam: bool,
        #[serde(default)]
        at: Option<f64>,
    },
    DistancePL {
        p: u64,
        a: u64,
        b: u64,
        d: f64,
        #[serde(default)]
        off: f64,
        #[serde(default)]
        expr: String,
        #[serde(default)]
        driven: bool,
        #[serde(default)]
        at: Option<f64>,
    },
    EdgeDistance {
        c1: u64,
        c2: u64,
        d: f64,
        m1: i8,
        m2: i8,
        #[serde(default)]
        off: f64,
        #[serde(default)]
        expr: String,
        #[serde(default)]
        driven: bool,
        #[serde(default)]
        at: Option<f64>,
    },
    CurveDistance {
        from: CurveRef,
        to: CurveRef,
        d: f64,
        #[serde(default)]
        off: f64,
        #[serde(default)]
        expr: String,
        #[serde(default)]
        driven: bool,
        #[serde(default)]
        at: Option<f64>,
    },
    ArcLength {
        c: u64,
        a: u64,
        b: u64,
        ccw: bool,
        len: f64,
        #[serde(default)]
        off: f64,
        #[serde(default)]
        expr: String,
        #[serde(default)]
        driven: bool,
    },
}

/// A note: an annotation, never geometry.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct Note {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) text: String,
}

/// The font a text was traced from.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub(crate) struct FontRef {
    #[serde(default)]
    pub(crate) family: String,
    #[serde(default)]
    pub(crate) path: String,
    #[serde(default)]
    pub(crate) index: u32,
}

/// A text whose glyph outlines are geometry; `glyphs` are the closed outlines in the sketch's own coordinates.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct SketchText {
    pub(crate) id: u64,
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) height: f64,
    #[serde(default)]
    pub(crate) angle: f64,
    pub(crate) text: String,
    #[serde(default)]
    pub(crate) construction: bool,
    #[serde(default)]
    pub(crate) glyphs: Vec<Vec<Point2>>,
    #[serde(default)]
    pub(crate) font: FontRef,
}

/// The layout of a sketch pattern.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub(crate) enum PatternKind {
    Linear {
        dx: f64,
        dy: f64,
        count: u32,
        #[serde(default)]
        dx2: f64,
        #[serde(default)]
        dy2: f64,
        #[serde(default)]
        count2: u32,
    },
    Circular {
        cx: f64,
        cy: f64,
        count: u32,
        total_deg: f64,
    },
}

/// An editable pattern of a sketch.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct SketchPattern {
    pub(crate) id: u64,
    pub(crate) source: Vec<u64>,
    pub(crate) kind: PatternKind,
    #[serde(default)]
    pub(crate) instances: Vec<u64>,
}

/// What a width or a height of a rectangle grows it from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum RectAnchor {
    Corner(u64),
    Centre,
}

/// The frame of a rectangle besides its sides.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct RectFrame {
    pub(crate) corners: IdFour,
    pub(crate) centre: u64,
    pub(crate) diagonals: Option<IdPair>,
    pub(crate) anchor: RectAnchor,
}

/// What a figure is.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) enum FigureShape {
    Rectangle(RectFrame),
    Polygon,
    Slot,
}

/// A figure kept as one shape: its curves, and the constraints a polygon or a slot holds itself by (a rectangle's are
/// read off its corners).
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct SketchFigure {
    pub(crate) id: u64,
    pub(crate) shape: FigureShape,
    pub(crate) curves: Vec<u64>,
    #[serde(default)]
    pub(crate) own: Vec<Constraint>,
}

/// What a projection takes from a body, by descriptor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum ProjSource {
    Edge(u32),
    Face(u32),
}

/// A projection of body geometry into a sketch.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct SketchProjection {
    pub(crate) id: u64,
    pub(crate) body: u64,
    pub(crate) src: ProjSource,
    #[serde(default)]
    pub(crate) points: Vec<u64>,
    #[serde(default)]
    pub(crate) entities: Vec<u64>,
    #[serde(default)]
    pub(crate) edges: Vec<u32>,
}

/// The side of its source an offset lies on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum OffsetSide {
    Left,
    Right,
}

/// Which end of an offset copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum CopyEnd {
    Start,
    Finish,
}

/// An end of an offset copy cut by the copy of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) struct OffsetCut {
    pub(crate) end: CopyEnd,
    pub(crate) line: u64,
    pub(crate) point: u64,
}

/// A curve offset from a curve of the sketch and held to it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct SketchOffset {
    pub(crate) id: u64,
    pub(crate) source: u64,
    pub(crate) side: OffsetSide,
    pub(crate) copies: Vec<u64>,
    #[serde(default)]
    pub(crate) cuts: Vec<OffsetCut>,
}

/// A sketch. `origin`, `frame` and the axis guides are 0 where they were not made yet; `origin_uv` is the shift of the
/// origin in the plane.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct Sketch {
    pub(crate) id: u64,
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) contour_ids: Vec<u64>,
    #[serde(default)]
    pub(crate) source: Option<u64>,
    #[serde(default)]
    pub(crate) points: Vec<SketchPoint>,
    #[serde(default)]
    pub(crate) entities: Vec<SketchEntity>,
    #[serde(default)]
    pub(crate) constraints: Vec<Constraint>,
    #[serde(default)]
    pub(crate) notes: Vec<Note>,
    #[serde(default)]
    pub(crate) texts: Vec<SketchText>,
    #[serde(default)]
    pub(crate) patterns: Vec<SketchPattern>,
    #[serde(default)]
    pub(crate) figures: Vec<SketchFigure>,
    #[serde(default)]
    pub(crate) projections: Vec<SketchProjection>,
    #[serde(default)]
    pub(crate) offsets: Vec<SketchOffset>,
    #[serde(default)]
    pub(crate) plane: SketchPlane,
    #[serde(default)]
    pub(crate) origin: u64,
    #[serde(default)]
    pub(crate) axis_pts: IdPair,
    #[serde(default)]
    pub(crate) frame: u64,
    #[serde(default)]
    pub(crate) origin_uv: Option<Point2>,
}
