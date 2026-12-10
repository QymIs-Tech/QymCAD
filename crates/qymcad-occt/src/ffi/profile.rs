//! The requests of the entries that build a shape from numbers and plane profiles: the profile wire as the C++ side
//! reads it, the tools of prism, revolve, sweep and loft, primitives and the drill of holes. Every request is Rust ->
//! C++ only, so a choice with a payload is a `#[repr(C, u32)]` enum (a tag and a union, mirrored by
//! `cpp/ffi_records.hpp` and `cpp/ffi_asks.hpp`) and a plain choice a [`super::Code`].
//!
//! A tool is built alone; its boolean with the source body is the separate call `qym_build_boolean`, so the door
//! measures the tool the intent check needs. A shape pointer is never null: the C++ side refuses a null one with
//! `BodyNotHeld` naming the input its field documents.

use qymcad_curve2::wire::{ArcRecord, CircleRecord, EdgeRole, OvalRecord, SegmentRecord, WirePoint};

use super::{
    Code, QymAxis, QymClosure, QymCrossing, QymFrame3, QymLoftResult, QymLoftWalls, QymName, QymPlacement, QymShape,
    QymSlice, QymUpToWay, QymWay,
};

/// A clamped cubic B-spline edge of a wire: [`qymcad_curve2::wire::SplineRecord`] with its lists borrowed.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymSplineRecord {
    /// The poles.
    pub(crate) poles: QymSlice<WirePoint>,
    /// The knots, non-decreasing, `poles + 4` of them.
    pub(crate) knots: QymSlice<f64>,
    /// Whether it was made closed.
    pub(crate) closure: Code<QymClosure>,
}
layout!(QymSplineRecord, size 40, align 8, poles @ 0, knots @ 16, closure @ 32);

/// The shape of one wire edge: [`qymcad_curve2::wire::EdgeShape`], the fixed records taken from `qymcad-curve2` as
/// they are.
#[repr(C, u32)]
#[derive(Clone, Copy)]
#[expect(dead_code, reason = "written by Rust and read by C++ only: rustc sees no read of the payload")]
pub(crate) enum QymEdgeShape {
    /// A straight edge.
    Segment(SegmentRecord) = 1,
    /// A circular arc.
    Arc(ArcRecord) = 2,
    /// A whole circle.
    Circle(CircleRecord) = 3,
    /// An ellipse or an arc of one.
    Oval(OvalRecord) = 4,
    /// A cubic B-spline.
    Spline(QymSplineRecord) = 5,
}
layout!(QymEdgeShape, size 72, align 8);
layout!(SegmentRecord, size 32, align 8, from @ 0, to @ 16);
layout!(ArcRecord, size 56, align 8, from @ 0, to @ 16, centre @ 32, turn @ 48);
layout!(CircleRecord, size 24, align 8, centre @ 0, radius @ 16);
layout!(OvalRecord, size 64, align 8, centre @ 0, major @ 16, minor @ 32, start @ 48, sweep @ 56);
layout!(EdgeRole, size 8, align 4);

/// One edge of a wire loop: [`qymcad_curve2::wire::WireEdge`]. A [`EdgeRole::Named`] edge labels the face it sweeps
/// as a role from [`super::QymLabelSource::Recipe`] with `index = face`; a positional edge labels it from
/// [`super::QymLabelSource::WirePlace`].
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymWireEdge {
    /// Its shape.
    pub(crate) shape: QymEdgeShape,
    /// What the face it sweeps is called.
    pub(crate) role: EdgeRole,
}
layout!(QymWireEdge, size 80, align 8, shape @ 0, role @ 72);

/// One loop of a wire, its edges in running order.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymWireLoop {
    /// The edges.
    pub(crate) edges: QymSlice<QymWireEdge>,
}
layout!(QymWireLoop, size 16, align 8, edges @ 0);

/// A plane profile: [`qymcad_curve2::wire::ProfileWire`] in 2D coordinates of its plane. The C++ side refuses a
/// version other than `qymcad_curve2::wire::WIRE_VERSION` with `WireVersion`, welds ends within
/// [`super::QymTolerances::profile_weld`], drops edges of no length, and orients the outer loop counter-clockwise and
/// the holes clockwise.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymWire {
    /// [`qymcad_curve2::wire::ProfileWire::version`].
    pub(crate) version: u32,
    /// The outer loop.
    pub(crate) outer: QymWireLoop,
    /// The holes.
    pub(crate) holes: QymSlice<QymWireLoop>,
}
layout!(QymWire, size 40, align 8, version @ 0, outer @ 8, holes @ 24);

/// A wire on its plane: [`qymcad_kernel_port::PlacedWire`].
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymPlacedWire {
    /// The plane, its X and Y the wire's axes.
    pub(crate) plane: QymFrame3,
    /// The wire.
    pub(crate) wire: QymWire,
}
layout!(QymPlacedWire, size 112, align 8, plane @ 0, wire @ 72);

/// The regions of a profile operation on one plane: [`qymcad_kernel_port::Profiles`]. Regions that touch are fused
/// in the plane before the sweep. Region `k` labels its caps `CapStart` / `CapEnd` with `index = k`.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymProfiles {
    /// The sketch plane.
    pub(crate) plane: QymFrame3,
    /// One wire per region.
    pub(crate) regions: QymSlice<QymWire>,
}
layout!(QymProfiles, size 88, align 8, plane @ 0, regions @ 72);

/// What becomes of the ends of a prism tool: [`qymcad_kernel_port::ToolEnds`].
#[repr(C, u32)]
#[derive(Clone, Copy)]
#[expect(dead_code, reason = "written by Rust and read by C++ only: rustc sees no read of the payload")]
pub(crate) enum QymToolEnds {
    /// As drawn.
    Kept = 1,
    /// A one-sided cut: an end on a face of `against` is carried past it, an end on the sketch plane set back by a
    /// micrometre (a private constant of `build.cpp`, measured: the kernel leaves a cap over a coinciding end).
    OneSidedCut {
        /// The body the tool cuts (input [`super::QymInput::Source`]).
        against: *const QymShape,
    } = 2,
}
layout!(QymToolEnds, size 16, align 8);

/// A fixed span of a prism tool along the normal of its plane.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymSpanReach {
    /// Where the tool starts along the normal, signed.
    pub(crate) start: f64,
    /// How long it is, above zero.
    pub(crate) length: f64,
    /// What becomes of its ends.
    pub(crate) ends: QymToolEnds,
}
layout!(QymSpanReach, size 32, align 8, start @ 0, length @ 8, ends @ 16);

/// A prism tool through the whole of a body.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymThroughAllReach {
    /// Which way from the plane.
    pub(crate) way: Code<QymWay>,
    /// The body it reaches through (input [`super::QymInput::Source`]).
    pub(crate) against: *const QymShape,
}
layout!(QymThroughAllReach, size 16, align 8, way @ 0, against @ 8);

/// A prism tool up to a face of a held body.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymUpToFaceReach {
    /// Where the tool starts along the normal, signed.
    pub(crate) start: f64,
    /// The body holding the face (input [`super::QymInput::Source`]).
    pub(crate) body: *const QymShape,
    /// The faces, one or more of the body: each region ends on the one its run meets, the first where it meets none;
    /// a face only on the other side of `start` from `way`, or on it, is passed over, and none left is refused with
    /// `FaceNotAhead`.
    pub(crate) faces: QymSlice<QymName>,
    /// Which way from the plane.
    pub(crate) way: Code<QymUpToWay>,
    /// Which crossing of the face the tool stops at.
    pub(crate) crossing: Code<QymCrossing>,
}
layout!(QymUpToFaceReach, size 40, align 8, start @ 0, body @ 8, faces @ 16, way @ 32, crossing @ 36);

/// A prism tool up to a plane, laid as a face wide enough for any profile.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymUpToPlaneReach {
    /// Where the tool starts along the normal, signed.
    pub(crate) start: f64,
    /// The plane.
    pub(crate) plane: super::QymPlane,
    /// Which way from the plane.
    pub(crate) way: Code<QymUpToWay>,
}
layout!(QymUpToPlaneReach, size 64, align 8, start @ 0, plane @ 8, way @ 56);

/// How far a prism tool reaches: [`qymcad_kernel_port::PrismReach`], resolved by the C++ side.
#[repr(C, u32)]
#[derive(Clone, Copy)]
#[expect(dead_code, reason = "written by Rust and read by C++ only: rustc sees no read of the payload")]
pub(crate) enum QymPrismReach {
    /// A fixed span.
    Span(QymSpanReach) = 1,
    /// Through the whole body.
    ThroughAll(QymThroughAllReach) = 2,
    /// Up to a face.
    UpToFace(QymUpToFaceReach) = 3,
    /// Up to a plane.
    UpToPlane(QymUpToPlaneReach) = 4,
}
layout!(QymPrismReach, size 72, align 8);

/// `qym_build_prism`: the tool of a prism. Its walls are labelled `Wall`, its caps `CapStart` / `CapEnd`. The
/// boolean with the source is the separate call `qym_build_boolean`, so the door measures the tool.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymPrismAsk {
    /// The regions.
    pub(crate) profiles: QymProfiles,
    /// How far.
    pub(crate) reach: QymPrismReach,
}
layout!(QymPrismAsk, size 160, align 8, profiles @ 0, reach @ 88);

/// `qym_build_revolve`: the tool of a revolve, walls labelled `Revolved`. An axis across the plane is refused with
/// `AxisAcrossProfilePlane`, a profile crossing the axis with `ProfileCrossesAxis`.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymRevolveAsk {
    /// The regions.
    pub(crate) profiles: QymProfiles,
    /// The axis in the world.
    pub(crate) axis: QymAxis,
    /// The angle, above zero and at most a whole turn.
    pub(crate) angle: f64,
    /// Which way it turns from the plane.
    pub(crate) way: Code<QymWay>,
}
layout!(QymRevolveAsk, size 152, align 8, profiles @ 0, axis @ 88, angle @ 136, way @ 144);

/// A path of edges of a held body.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymEdgesPath {
    /// The body (input [`super::QymInput::PathBody`]).
    pub(crate) body: *const QymShape,
    /// The edges, end to end.
    pub(crate) edges: QymSlice<QymName>,
}
layout!(QymEdgesPath, size 24, align 8, body @ 0, edges @ 8);

/// The path of a sweep: [`qymcad_kernel_port::SweepPath`].
#[repr(C, u32)]
#[derive(Clone, Copy)]
#[expect(dead_code, reason = "written by Rust and read by C++ only: rustc sees no read of the payload")]
pub(crate) enum QymSweepPath {
    /// A chain of curves of a path sketch: the outer loop of the wire.
    Sketch(QymPlacedWire) = 1,
    /// A chain of edges of a held body.
    Edges(QymEdgesPath) = 2,
}
layout!(QymSweepPath, size 120, align 8);

/// `qym_build_sweep`: the tool of a sweep, walls labelled `Swept`. The profile stays where it is drawn when the path
/// starts on its plane; otherwise it is carried to the start of the path by the smallest rotation.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymSweepAsk {
    /// The regions.
    pub(crate) profiles: QymProfiles,
    /// The path.
    pub(crate) path: QymSweepPath,
}
layout!(QymSweepAsk, size 208, align 8, profiles @ 0, path @ 88);

/// `qym_build_loft`: a loft through sections, walls labelled `Lofted` after the edges of the first section, the caps
/// of a solid `CapStart` / `CapEnd` with `index = 0`.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymLoftAsk {
    /// The sections in order, two or more.
    pub(crate) sections: QymSlice<QymPlacedWire>,
    /// How they are joined.
    pub(crate) walls: Code<QymLoftWalls>,
    /// What it makes.
    pub(crate) result: Code<QymLoftResult>,
    /// The path it runs along; null through the sections alone.
    pub(crate) path: *const QymSweepPath,
}
layout!(QymLoftAsk, size 32, align 8, sections @ 0, walls @ 16, result @ 20, path @ 24);

/// The size of a block.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymBlockSize {
    /// Along X.
    pub(crate) x: f64,
    /// Along Y.
    pub(crate) y: f64,
    /// Along Z.
    pub(crate) z: f64,
}
layout!(QymBlockSize, size 24, align 8, x @ 0, y @ 8, z @ 16);

/// The size of a cylinder.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymCylinderSize {
    /// The radius.
    pub(crate) radius: f64,
    /// The height.
    pub(crate) height: f64,
}
layout!(QymCylinderSize, size 16, align 8, radius @ 0, height @ 8);

/// The size of a cone or frustum.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymConeSize {
    /// The radius at the base.
    pub(crate) bottom: f64,
    /// The radius at the top.
    pub(crate) top: f64,
    /// The height.
    pub(crate) height: f64,
}
layout!(QymConeSize, size 24, align 8, bottom @ 0, top @ 8, height @ 16);

/// The size of a torus.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymTorusSize {
    /// The radius of the ring.
    pub(crate) ring: f64,
    /// The radius of the tube.
    pub(crate) tube: f64,
}
layout!(QymTorusSize, size 16, align 8, ring @ 0, tube @ 8);

/// A primitive in its own frame: [`qymcad_kernel_port::PrimitiveShape`].
#[repr(C, u32)]
#[derive(Clone, Copy)]
#[expect(dead_code, reason = "written by Rust and read by C++ only: rustc sees no read of the payload")]
pub(crate) enum QymPrimitiveShape {
    /// A block, one corner at the origin.
    Block(QymBlockSize) = 1,
    /// A cylinder.
    Cylinder(QymCylinderSize) = 2,
    /// A sphere centred at the origin.
    Sphere {
        /// The radius.
        radius: f64,
    } = 3,
    /// A cone or frustum.
    Cone(QymConeSize) = 4,
    /// A torus in the XY plane; a tube not thinner than the ring is refused with `TorusThroughItself`.
    Torus(QymTorusSize) = 5,
}
layout!(QymPrimitiveShape, size 32, align 8);

/// `qym_build_primitive`: a primitive placed in the world. Caps `CapStart` (z = 0) and `CapEnd` (the top), the round
/// side `Side` `index 0`; the four walls of a block `Side` `index 0..3`: y = 0, x = X, y = Y, x = 0.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymPrimitiveAsk {
    /// The shape.
    pub(crate) shape: QymPrimitiveShape,
    /// Where its own frame stands.
    pub(crate) placement: QymPlacement,
}
layout!(QymPrimitiveAsk, size 128, align 8, shape @ 0, placement @ 32);

/// How deep a hole goes: [`qymcad_kernel_port::HoleDepth`].
#[repr(C, u32)]
#[derive(Clone, Copy)]
#[expect(dead_code, reason = "written by Rust and read by C++ only: rustc sees no read of the payload")]
pub(crate) enum QymHoleDepth {
    /// To a depth from the site along the drill.
    Blind {
        /// The depth, above zero.
        depth: f64,
    } = 1,
    /// Through the whole body the tool is made against.
    ThroughAll = 2,
}
layout!(QymHoleDepth, size 16, align 8);

/// The size of a recess.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymRecessSize {
    /// The diameter at the top, above the hole's.
    pub(crate) diameter: f64,
    /// How deep.
    pub(crate) depth: f64,
}
layout!(QymRecessSize, size 16, align 8, diameter @ 0, depth @ 8);

/// The step at the top of a hole: [`qymcad_kernel_port::Recess`].
#[repr(C, u32)]
#[derive(Clone, Copy)]
#[expect(dead_code, reason = "written by Rust and read by C++ only: rustc sees no read of the payload")]
pub(crate) enum QymRecess {
    /// No step.
    Plain = 1,
    /// A cylinder wider than the hole.
    Counterbore(QymRecessSize) = 2,
    /// A cone from a wider diameter down to the hole's.
    Countersink(QymRecessSize) = 3,
}
layout!(QymRecess, size 24, align 8);

/// What drills a hole: [`qymcad_kernel_port::HoleTool`].
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymHoleTool {
    /// The diameter of the bore.
    pub(crate) diameter: f64,
    /// How deep.
    pub(crate) depth: QymHoleDepth,
    /// The step at the top; one not wider than the bore is refused with `RecessNotWider`.
    pub(crate) recess: QymRecess,
}
layout!(QymHoleTool, size 48, align 8, diameter @ 0, depth @ 8, recess @ 24);

/// `qym_build_hole_tool`: the drill of every site fused into one tool; the cut is `qym_build_boolean`. Site `k`
/// labels its bore `Hole` with `index = k` and its other faces `HoleTool` with `index = k`, `piece` a
/// [`super::QymDrillSurface`].
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymHoleAsk {
    /// The body the holes go into, for the extent of a through hole (input [`super::QymInput::Source`]).
    pub(crate) against: *const QymShape,
    /// The tool.
    pub(crate) tool: QymHoleTool,
    /// One frame per site: its origin on the face, the drill running against its normal (`x cross y`).
    pub(crate) sites: QymSlice<QymFrame3>,
}
layout!(QymHoleAsk, size 72, align 8, against @ 0, tool @ 8, sites @ 56);
