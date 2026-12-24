//! The request of `qym_build_recognised` and `qym_try_recognised`: a [`qymcad_meshfit::Recognition`] laid out for the
//! C++ side, which builds a face per region on its fitted surface, bounds it by its loops of edges, sews the faces and
//! closes a solid where they close; and the row the trial answers per face. Every record mirrors a `qymcad-meshfit`
//! record field for field, a bare list of numbers nowhere.

use super::{Code, QymAxis, QymPlane, QymPoint3, QymRow, QymRowKind, QymSlice, QymVec3};

codes! {
    /// [`qymcad_meshfit::Facing`].
    QymFacing {
        /// The surface's own normal points out of the body.
        Out = 1,
        /// It points in.
        In = 2,
    }
}

codes! {
    /// [`qymcad_meshfit::Way`]: which way a loop runs an edge.
    QymRunWay {
        /// The way the edge's points run.
        Along = 1,
        /// Against it.
        Against = 2,
    }
}

codes! {
    /// [`qymcad_meshfit::Hold`].
    QymHold {
        /// Within four tolerances.
        Loose = 1,
        /// Within one.
        Close = 2,
    }
}

codes! {
    /// [`qymcad_meshfit::FaceBuild`]: what building one face of a recognition came to.
    QymFaceBuilt {
        /// The face was built.
        Built = 1,
        /// No face was built.
        Failed = 2,
    }
}

/// A cylinder: [`qymcad_math::measure::Cylinder`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymCylinder {
    /// The axis.
    pub(crate) axis: QymAxis,
    /// The radius.
    pub(crate) radius: f64,
}
layout!(QymCylinder, size 56, align 8, axis @ 0, radius @ 48);

/// A cone from its tip: [`qymcad_meshfit::Cone`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymCone {
    /// The tip.
    pub(crate) apex: QymPoint3,
    /// From the tip into the cone, a unit.
    pub(crate) axis: QymVec3,
    /// The angle between the axis and the cone's line.
    pub(crate) half_angle: f64,
}
layout!(QymCone, size 56, align 8, apex @ 0, axis @ 24, half_angle @ 48);

/// A sphere: [`qymcad_meshfit::Sphere`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymSphere {
    /// The centre.
    pub(crate) centre: QymPoint3,
    /// The radius.
    pub(crate) radius: f64,
}
layout!(QymSphere, size 32, align 8, centre @ 0, radius @ 24);

/// A torus: [`qymcad_meshfit::Torus`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymTorus {
    /// The centre.
    pub(crate) centre: QymPoint3,
    /// Square to the middle plane, a unit.
    pub(crate) axis: QymVec3,
    /// The radius of the tube's centre line.
    pub(crate) major: f64,
    /// The radius of the tube.
    pub(crate) minor: f64,
}
layout!(QymTorus, size 64, align 8, centre @ 0, axis @ 24, major @ 48, minor @ 56);

/// A screw motion: [`qymcad_meshfit::Screw`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymScrew {
    /// The axis.
    pub(crate) axis: QymAxis,
    /// Square to the axis: where angles are counted from.
    pub(crate) reference: QymVec3,
    /// Millimetres gained per radian, negative for a left-hand screw.
    pub(crate) rise: f64,
}
layout!(QymScrew, size 80, align 8, axis @ 0, reference @ 48, rise @ 72);

/// A span of angles, whole turns included: [`qymcad_meshfit::AngleSpan`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymAngleSpan {
    /// The least.
    pub(crate) from: f64,
    /// The greatest.
    pub(crate) to: f64,
}
layout!(QymAngleSpan, size 16, align 8, from @ 0, to @ 8);

/// A span of lengths: [`qymcad_meshfit::LengthSpan`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymLengthSpan {
    /// The least.
    pub(crate) from: f64,
    /// The greatest.
    pub(crate) to: f64,
}
layout!(QymLengthSpan, size 16, align 8, from @ 0, to @ 8);

/// A straight profile screwed about an axis: [`qymcad_meshfit::HelixFace`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymHelixFace {
    /// The screw.
    pub(crate) screw: QymScrew,
    /// The profile normal's part away from the axis.
    pub(crate) radial: f64,
    /// The profile normal's part along the axis, positive.
    pub(crate) axial: f64,
    /// Where the profile's line stands.
    pub(crate) offset: f64,
    /// The angles the region spans.
    pub(crate) turn: QymAngleSpan,
    /// The distances from the axis the region spans.
    pub(crate) reach: QymLengthSpan,
}
layout!(QymHelixFace, size 136, align 8, screw @ 0, radial @ 80, axial @ 88, offset @ 96, turn @ 104, reach @ 120);

/// A circle screwed about an axis: [`qymcad_meshfit::RoundHelixFace`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymRoundHelixFace {
    /// The screw.
    pub(crate) screw: QymScrew,
    /// The circle's middle: its distance from the axis.
    pub(crate) middle: f64,
    /// The circle's middle: its height, less the rise.
    pub(crate) height: f64,
    /// The circle's radius.
    pub(crate) round: f64,
    /// The angles about the axis the region spans.
    pub(crate) turn: QymAngleSpan,
    /// The angles round the circle the region spans.
    pub(crate) circle: QymAngleSpan,
}
layout!(
    QymRoundHelixFace, size 136, align 8, screw @ 0, middle @ 80, height @ 88, round @ 96, turn @ 104, circle @ 120,
);

/// A round wire wound about an axis: [`qymcad_meshfit::CoilFace`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymCoilFace {
    /// The screw.
    pub(crate) screw: QymScrew,
    /// The distance of the wire's middle from the axis.
    pub(crate) radius: f64,
    /// The height of the wire's middle at angle zero.
    pub(crate) lift: f64,
    /// The wire's radius.
    pub(crate) wire: f64,
    /// The angles along the wire the region spans.
    pub(crate) turn: QymAngleSpan,
}
layout!(QymCoilFace, size 120, align 8, screw @ 0, radius @ 80, lift @ 88, wire @ 96, turn @ 104);

/// Where a flattened region starts along one axis and how long it runs: [`qymcad_meshfit::ParamSpan`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymParamSpan {
    /// The coordinate of the start.
    pub(crate) start: f64,
    /// The length.
    pub(crate) length: f64,
}
layout!(QymParamSpan, size 16, align 8, start @ 0, length @ 8);

/// How a region was laid flat for its fit: [`qymcad_meshfit::SplineFrame`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymSplineFrame {
    /// The axis `u` runs along.
    pub(crate) first: QymVec3,
    /// The axis `v` runs along.
    pub(crate) second: QymVec3,
    /// The span along `first`.
    pub(crate) u: QymParamSpan,
    /// The span along `second`.
    pub(crate) v: QymParamSpan,
}
layout!(QymSplineFrame, size 80, align 8, first @ 0, second @ 24, u @ 48, v @ 64);

/// A bicubic B-spline wall: [`qymcad_meshfit::SurfaceSpline`], poles row by row (`poles_u` along `u` in a row).
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymSplineFace {
    /// How many poles a row holds.
    pub(crate) poles_u: u32,
    /// How many rows.
    pub(crate) poles_v: u32,
    /// The knots along `u`, clamped.
    pub(crate) knots_u: QymSlice<f64>,
    /// The knots along `v`, clamped.
    pub(crate) knots_v: QymSlice<f64>,
    /// The poles.
    pub(crate) poles: QymSlice<QymPoint3>,
    /// How the region was laid flat: an edge is laid on the surface by the same rule.
    pub(crate) frame: QymSplineFrame,
}
layout!(QymSplineFace, size 136, align 8, poles_u @ 0, poles_v @ 4, knots_u @ 8, knots_v @ 24, poles @ 40, frame @ 56);

/// A smooth wall the kernel fills from its border and the samples: [`qymcad_meshfit::FreeForm`].
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymFreeFace {
    /// The mean normal, out.
    pub(crate) normal: QymVec3,
    /// Points of the wall.
    pub(crate) samples: QymSlice<QymPoint3>,
}
layout!(QymFreeFace, size 40, align 8, normal @ 0, samples @ 24);

/// The surface of a face: [`qymcad_meshfit::RecognisedSurface`].
#[repr(C, u32)]
#[derive(Clone, Copy)]
#[expect(dead_code, reason = "written by Rust and read by C++ only: rustc sees no read of the payload")]
pub(crate) enum QymRecSurface {
    /// A plane.
    Plane(QymPlane) = 1,
    /// A cylinder.
    Cylinder(QymCylinder) = 2,
    /// A cone.
    Cone(QymCone) = 3,
    /// A sphere.
    Sphere(QymSphere) = 4,
    /// A torus.
    Torus(QymTorus) = 5,
    /// A straight profile screwed about an axis.
    Helix(QymHelixFace) = 6,
    /// A round profile screwed about an axis.
    RoundHelix(QymRoundHelixFace) = 7,
    /// A round wire wound about an axis.
    Coil(QymCoilFace) = 8,
    /// A fitted B-spline wall.
    Spline(QymSplineFace) = 9,
    /// A wall the kernel fills.
    Free(QymFreeFace) = 10,
}
layout!(QymRecSurface, size 144, align 8);

/// An edge as a loop runs it: [`qymcad_meshfit::EdgeUse`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymEdgeUse {
    /// The edge, its place in `QymRecognisedAsk::edges`.
    pub(crate) edge: u32,
    /// Which way.
    pub(crate) way: Code<QymRunWay>,
}
layout!(QymEdgeUse, size 8, align 4, edge @ 0, way @ 4);

/// A loop of edges bounding a face: [`qymcad_meshfit::FaceLoop`].
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymRecLoop {
    /// The edges in order.
    pub(crate) uses: QymSlice<QymEdgeUse>,
}
layout!(QymRecLoop, size 16, align 8, uses @ 0);

/// A face on a fitted surface: [`qymcad_meshfit::SurfaceFace`].
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymRecSurfaceFace {
    /// The surface.
    pub(crate) surface: QymRecSurface,
    /// Its loops.
    pub(crate) loops: QymSlice<QymRecLoop>,
    /// A point of the region the face must hold.
    pub(crate) inside: QymPoint3,
    /// Whether the surface's own normal points out of the body.
    pub(crate) facing: Code<QymFacing>,
}
layout!(QymRecSurfaceFace, size 192, align 8, surface @ 0, loops @ 144, inside @ 160, facing @ 184);

/// A triangle placed in space: [`qymcad_mesh::Triangle3`], its corners in winding order.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymTriangle3 {
    /// The corners.
    pub(crate) corners: [QymPoint3; 3],
}
layout!(QymTriangle3, size 72, align 8, corners @ 0);

/// A region left as mesh: [`qymcad_meshfit::MeshPatch`].
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymRecMeshFace {
    /// The triangles, wound outward.
    pub(crate) triangles: QymSlice<QymTriangle3>,
}
layout!(QymRecMeshFace, size 16, align 8, triangles @ 0);

/// A face of the recognised body: [`qymcad_meshfit::RecognisedFace`].
#[repr(C, u32)]
#[derive(Clone, Copy)]
#[expect(dead_code, reason = "written by Rust and read by C++ only: rustc sees no read of the payload")]
pub(crate) enum QymRecFace {
    /// A face on a fitted surface.
    Surface(QymRecSurfaceFace) = 1,
    /// Triangles of the mesh.
    Mesh(QymRecMeshFace) = 2,
}
layout!(QymRecFace, size 200, align 8);

/// What lies on the right of an edge: [`qymcad_meshfit::EdgeSide`].
#[repr(C, u32)]
#[derive(Clone, Copy)]
#[expect(dead_code, reason = "written by Rust and read by C++ only: rustc sees no read of the payload")]
pub(crate) enum QymRecSide {
    /// A face, its place in `QymRecognisedAsk::faces`.
    Face {
        /// The place.
        face: u32,
    } = 1,
    /// Nothing: the mesh is open there.
    Open = 2,
}
layout!(QymRecSide, size 8, align 4);

/// Where an edge ends: [`qymcad_meshfit::EdgeEnds`].
#[repr(C, u32)]
#[derive(Clone, Copy)]
#[expect(dead_code, reason = "written by Rust and read by C++ only: rustc sees no read of the payload")]
pub(crate) enum QymRecEnds {
    /// It closes on itself.
    Closed = 1,
    /// Between two corners, their places in `QymRecognisedAsk::vertices`.
    Between {
        /// Where it starts.
        start: u32,
        /// Where it ends.
        end: u32,
    } = 2,
}
layout!(QymRecEnds, size 12, align 4);

/// A circle: [`qymcad_math::measure::Circle3`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymCircle {
    /// The centre.
    pub(crate) centre: QymPoint3,
    /// The normal of its plane, a unit.
    pub(crate) axis: QymVec3,
    /// The radius.
    pub(crate) radius: f64,
}
layout!(QymCircle, size 56, align 8, centre @ 0, axis @ 24, radius @ 48);

/// An ellipse: [`qymcad_meshfit::EdgeEllipse`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymEllipse {
    /// The centre.
    pub(crate) centre: QymPoint3,
    /// Square to its plane.
    pub(crate) normal: QymVec3,
    /// The direction of the major half-axis.
    pub(crate) major_direction: QymVec3,
    /// The major half-axis.
    pub(crate) major: f64,
    /// The minor half-axis.
    pub(crate) minor: f64,
}
layout!(QymEllipse, size 88, align 8, centre @ 0, normal @ 24, major_direction @ 48, major @ 72, minor @ 80);

/// The curve an edge runs along: [`qymcad_meshfit::EdgeCurve`].
#[repr(C, u32)]
#[derive(Clone, Copy)]
#[expect(dead_code, reason = "written by Rust and read by C++ only: rustc sees no read of the payload")]
pub(crate) enum QymRecCurve {
    /// A straight line, its direction the way the points run.
    Line(QymAxis) = 1,
    /// A circle.
    Circle(QymCircle) = 2,
    /// An ellipse.
    Ellipse(QymEllipse) = 3,
    /// Straight between its points.
    Polyline = 4,
    /// A smooth curve through its points.
    Through {
        /// How closely it holds them.
        hold: Code<QymHold>,
    } = 5,
}
layout!(QymRecCurve, size 96, align 8);

/// An edge between two faces: [`qymcad_meshfit::RecognisedEdge`].
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymRecEdge {
    /// The face on its left, its place in `QymRecognisedAsk::faces`.
    pub(crate) left: u32,
    /// What lies on its right.
    pub(crate) right: QymRecSide,
    /// Where it ends.
    pub(crate) ends: QymRecEnds,
    /// The curve.
    pub(crate) curve: QymRecCurve,
    /// The points it runs through; where it has ends, the first and the last are theirs.
    pub(crate) points: QymSlice<QymPoint3>,
}
layout!(QymRecEdge, size 136, align 8, left @ 0, right @ 4, ends @ 12, curve @ 24, points @ 120);

/// `qym_build_recognised`: the recognised faces built and sewn. Faces and edges are labelled Positional.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymRecognisedAsk {
    /// One face per region.
    pub(crate) faces: QymSlice<QymRecFace>,
    /// The edges between them.
    pub(crate) edges: QymSlice<QymRecEdge>,
    /// The corners.
    pub(crate) vertices: QymSlice<QymPoint3>,
    /// The distance of the recognition's tolerance (`qymcad_meshfit::Tolerance`): what an edge curve and the sewing
    /// are held to.
    pub(crate) tolerance: f64,
}
layout!(QymRecognisedAsk, size 56, align 8, faces @ 0, edges @ 16, vertices @ 32, tolerance @ 48);

/// What `qym_build_recognised` reports beside the shape.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymRecognisedOut {
    /// Faces built on their surfaces.
    pub(crate) faces_built: u32,
    /// Faces whose surface would not take their loops.
    pub(crate) faces_refused: u32,
    /// Sides no second face met in the sewing; none means the shell closed.
    pub(crate) free_edges: u32,
    /// Triangles of regions left as mesh that made no face.
    pub(crate) loose_dropped: u32,
}
layout!(QymRecognisedOut, size 16, align 4, faces_built @ 0, faces_refused @ 4, free_edges @ 8, loose_dropped @ 12);

/// The step the body of `qym_try_recognised` is to be drawn at: [`qymcad_kernel_port::MeshStep`]. Both above zero.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymDrawnAt {
    /// The largest distance between a face and its triangles, mm.
    pub(crate) deflection: f64,
    /// The largest turn between the normals of two neighbouring triangles, rad.
    pub(crate) angle: f64,
}
layout!(QymDrawnAt, size 16, align 8, deflection @ 0, angle @ 8);

/// A row of `qym_try_recognised`: what one face of the ask came to ([`qymcad_meshfit::FaceTried`]), in the order of
/// the ask's faces.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymFaceTriedRow {
    /// Whether it was built.
    pub(crate) build: Code<QymFaceBuilt>,
    /// Its sides no second face met in the sewing.
    pub(crate) unsewn: u32,
    /// The area it took of its surface, mm^2; zero where it was not built.
    pub(crate) area: f64,
}
layout!(QymFaceTriedRow, size 16, align 8, build @ 0, unsewn @ 4, area @ 8);

impl QymRow for QymFaceTriedRow {
    const KIND: QymRowKind = QymRowKind::FaceTried;
}
