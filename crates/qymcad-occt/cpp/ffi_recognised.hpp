#pragma once
// THE REQUEST OF `qym_build_recognised` AND `qym_try_recognised`, C++ side: the twins of `src/ffi/recognised.rs`, a
// `qymcad_meshfit::Recognition` laid out field for field, and the row of the trial. Places (`uint32_t`) index the lists
// of the ask: faces, edges, vertices.

#include "ffi_records.hpp"

/// A cylinder.
struct QymCylinder {
    QymAxis axis;
    double radius;
};
QYM_LAYOUT(QymCylinder, 56, 8);
QYM_AT(QymCylinder, radius, 48);

/// A cone from its tip; `axis` runs from the tip into the cone.
struct QymCone {
    QymPoint3 apex;
    QymVec3 axis;
    double half_angle;
};
QYM_LAYOUT(QymCone, 56, 8);
QYM_AT(QymCone, half_angle, 48);

/// A sphere.
struct QymSphere {
    QymPoint3 centre;
    double radius;
};
QYM_LAYOUT(QymSphere, 32, 8);

/// A torus; `axis` square to its middle plane.
struct QymTorus {
    QymPoint3 centre;
    QymVec3 axis;
    double major;
    double minor;
};
QYM_LAYOUT(QymTorus, 64, 8);
QYM_AT(QymTorus, minor, 56);

/// A screw motion: a point at angle t from `reference`, turning right-handed, rises `rise * t` along the axis.
struct QymScrew {
    QymAxis axis;
    QymVec3 reference;
    double rise;
};
QYM_LAYOUT(QymScrew, 80, 8);
QYM_AT(QymScrew, reference, 48);
QYM_AT(QymScrew, rise, 72);

/// A span of angles, whole turns included.
struct QymAngleSpan {
    double from;
    double to;
};
QYM_LAYOUT(QymAngleSpan, 16, 8);

/// A span of lengths.
struct QymLengthSpan {
    double from;
    double to;
};
QYM_LAYOUT(QymLengthSpan, 16, 8);

/// A straight profile screwed about an axis: `radial * r + axial * (z - rise * t) = offset`.
struct QymHelixFace {
    QymScrew screw;
    double radial;
    double axial;
    double offset;
    QymAngleSpan turn;
    QymLengthSpan reach;
};
QYM_LAYOUT(QymHelixFace, 136, 8);
QYM_AT(QymHelixFace, radial, 80);
QYM_AT(QymHelixFace, turn, 104);
QYM_AT(QymHelixFace, reach, 120);

/// A circle screwed about an axis.
struct QymRoundHelixFace {
    QymScrew screw;
    double middle;
    double height;
    double round;
    QymAngleSpan turn;
    QymAngleSpan circle;
};
QYM_LAYOUT(QymRoundHelixFace, 136, 8);
QYM_AT(QymRoundHelixFace, middle, 80);
QYM_AT(QymRoundHelixFace, circle, 120);

/// A round wire wound about an axis.
struct QymCoilFace {
    QymScrew screw;
    double radius;
    double lift;
    double wire;
    QymAngleSpan turn;
};
QYM_LAYOUT(QymCoilFace, 120, 8);
QYM_AT(QymCoilFace, turn, 104);

/// Where a flattened region starts along one axis and how long it runs.
struct QymParamSpan {
    double start;
    double length;
};
QYM_LAYOUT(QymParamSpan, 16, 8);

/// How a region was laid flat: `u = (q . first - u.start) / u.length`, `v` likewise along `second`.
struct QymSplineFrame {
    QymVec3 first;
    QymVec3 second;
    QymParamSpan u;
    QymParamSpan v;
};
QYM_LAYOUT(QymSplineFrame, 80, 8);
QYM_AT(QymSplineFrame, u, 48);
QYM_AT(QymSplineFrame, v, 64);

/// A bicubic B-spline wall on clamped knots, poles row by row (`poles_u` along u in a row).
struct QymSplineFace {
    uint32_t poles_u;
    uint32_t poles_v;
    QymSlice<double> knots_u;
    QymSlice<double> knots_v;
    QymSlice<QymPoint3> poles;
    QymSplineFrame frame;
};
QYM_LAYOUT(QymSplineFace, 136, 8);
QYM_AT(QymSplineFace, knots_u, 8);
QYM_AT(QymSplineFace, knots_v, 24);
QYM_AT(QymSplineFace, poles, 40);
QYM_AT(QymSplineFace, frame, 56);

/// A wall the kernel fills from its border and the samples.
struct QymFreeFace {
    QymVec3 normal;
    QymSlice<QymPoint3> samples;
};
QYM_LAYOUT(QymFreeFace, 40, 8);
QYM_AT(QymFreeFace, samples, 24);

enum class QymRecSurfaceTag : uint32_t {
    Plane = 1,
    Cylinder = 2,
    Cone = 3,
    Sphere = 4,
    Torus = 5,
    Helix = 6,
    RoundHelix = 7,
    Coil = 8,
    Spline = 9,
    Free = 10,
};
/// The surface of a face.
struct QymRecSurface {
    QymRecSurfaceTag tag;
    union {
        QymPlane plane;
        QymCylinder cylinder;
        QymCone cone;
        QymSphere sphere;
        QymTorus torus;
        QymHelixFace helix;
        QymRoundHelixFace round_helix;
        QymCoilFace coil;
        QymSplineFace spline;
        QymFreeFace free_form;
    };
};
QYM_LAYOUT(QymRecSurface, 144, 8);

/// An edge as a loop runs it.
struct QymEdgeUse {
    uint32_t edge;
    QymRunWay way;
};
QYM_LAYOUT(QymEdgeUse, 8, 4);
QYM_AT(QymEdgeUse, way, 4);

/// A loop of edges; the face lies on its left seen from outside.
struct QymRecLoop {
    QymSlice<QymEdgeUse> uses;
};
QYM_LAYOUT(QymRecLoop, 16, 8);

/// A face on a fitted surface.
struct QymRecSurfaceFace {
    QymRecSurface surface;
    QymSlice<QymRecLoop> loops;
    QymPoint3 inside;
    QymFacing facing;
};
QYM_LAYOUT(QymRecSurfaceFace, 192, 8);
QYM_AT(QymRecSurfaceFace, loops, 144);
QYM_AT(QymRecSurfaceFace, inside, 160);
QYM_AT(QymRecSurfaceFace, facing, 184);

/// A triangle placed in space, corners in winding order.
struct QymTriangle3 {
    QymPoint3 corners[3];
};
QYM_LAYOUT(QymTriangle3, 72, 8);

/// A region left as mesh.
struct QymRecMeshFace {
    QymSlice<QymTriangle3> triangles;
};
QYM_LAYOUT(QymRecMeshFace, 16, 8);

enum class QymRecFaceTag : uint32_t { Surface = 1, Mesh = 2 };
/// A face of the recognised body.
struct QymRecFace {
    QymRecFaceTag tag;
    union {
        QymRecSurfaceFace surface;
        QymRecMeshFace mesh;
    };
};
QYM_LAYOUT(QymRecFace, 200, 8);

struct QymRecSideFace {
    uint32_t face;
};
enum class QymRecSideTag : uint32_t { Face = 1, Open = 2 };
/// What lies on the right of an edge.
struct QymRecSide {
    QymRecSideTag tag;
    union {
        QymRecSideFace face;
    };
};
QYM_LAYOUT(QymRecSide, 8, 4);

struct QymRecBetween {
    uint32_t start;
    uint32_t end;
};
enum class QymRecEndsTag : uint32_t { Closed = 1, Between = 2 };
/// Where an edge ends.
struct QymRecEnds {
    QymRecEndsTag tag;
    union {
        QymRecBetween between;
    };
};
QYM_LAYOUT(QymRecEnds, 12, 4);

/// A circle; `axis` square to its plane.
struct QymCircle {
    QymPoint3 centre;
    QymVec3 axis;
    double radius;
};
QYM_LAYOUT(QymCircle, 56, 8);

/// An ellipse.
struct QymEllipse {
    QymPoint3 centre;
    QymVec3 normal;
    QymVec3 major_direction;
    double major;
    double minor;
};
QYM_LAYOUT(QymEllipse, 88, 8);
QYM_AT(QymEllipse, major, 72);
QYM_AT(QymEllipse, minor, 80);

struct QymRecThrough {
    QymHold hold;
};
enum class QymRecCurveTag : uint32_t { Line = 1, Circle = 2, Ellipse = 3, Polyline = 4, Through = 5 };
/// The curve an edge runs along.
struct QymRecCurve {
    QymRecCurveTag tag;
    union {
        QymAxis line;
        QymCircle circle;
        QymEllipse ellipse;
        QymRecThrough through;
    };
};
QYM_LAYOUT(QymRecCurve, 96, 8);

/// An edge between two faces.
struct QymRecEdge {
    uint32_t left;
    QymRecSide right;
    QymRecEnds ends;
    QymRecCurve curve;
    QymSlice<QymPoint3> points;
};
QYM_LAYOUT(QymRecEdge, 136, 8);
QYM_AT(QymRecEdge, right, 4);
QYM_AT(QymRecEdge, ends, 12);
QYM_AT(QymRecEdge, curve, 24);
QYM_AT(QymRecEdge, points, 120);

/// `qym_build_recognised`: `tolerance` is what an edge curve and the sewing are held to.
struct QymRecognisedAsk {
    QymSlice<QymRecFace> faces;
    QymSlice<QymRecEdge> edges;
    QymSlice<QymPoint3> vertices;
    double tolerance;
};
QYM_LAYOUT(QymRecognisedAsk, 56, 8);
QYM_AT(QymRecognisedAsk, tolerance, 48);

/// What `qym_build_recognised` reports beside the shape.
struct QymRecognisedOut {
    uint32_t faces_built;
    uint32_t faces_refused;
    uint32_t free_edges;
    uint32_t loose_dropped;
};
QYM_LAYOUT(QymRecognisedOut, 16, 4);

/// `qym_try_recognised`: the step the body is to be drawn at, `deflection` (mm) and `angle` (rad), both above zero.
struct QymDrawnAt {
    double deflection;
    double angle;
};
QYM_LAYOUT(QymDrawnAt, 16, 8);
QYM_AT(QymDrawnAt, angle, 8);

/// A row of `qym_try_recognised`: what one face of the ask came to, in the order of the ask's faces.
struct QymFaceTriedRow {
    QymFaceBuilt build;
    /// Its sides no second face met in the sewing.
    uint32_t unsewn;
    /// The area it took of its surface (mm^2); zero where it was not built.
    double area;
};
QYM_LAYOUT(QymFaceTriedRow, 16, 8);
QYM_AT(QymFaceTriedRow, unsewn, 4);
QYM_AT(QymFaceTriedRow, area, 8);
