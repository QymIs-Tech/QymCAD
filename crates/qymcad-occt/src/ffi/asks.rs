//! The requests of the entries that work on held shapes: booleans and copies, blends, shells, the face layer, the
//! helix, a mesh made a body, the tessellation, the healing of a result and the blob. Every request is Rust -> C++
//! only, so a choice with a payload is a `#[repr(C, u32)]` enum (a tag and a union, mirrored by `cpp/ffi_asks.hpp` and
//! `cpp/ffi_walls.hpp`) and a plain choice a [`super::Code`].
//!
//! A shape pointer in a request is never null: the C++ side refuses a null one with `BodyNotHeld` naming the input
//! its field documents. A list of names is a list of [`QymName`]s; a name the shape does not carry is passed over by
//! the entry and counted, and the safe wrapper asks `qym_ask_names_held` first, so a refusal can name the lost.

use super::{
    Code, QymAxis, QymBlendCorners, QymChainReach, QymContinuity, QymFilletSection, QymHand, QymHelixKind,
    QymImageNames, QymJoining, QymMirrorKeeps, QymName, QymOverflow, QymPartial, QymPatternJoins, QymPlacement,
    QymPlane, QymPoint3, QymRadiusTransition, QymShape, QymShellSide, QymSlice, QymTriangle, QymTrianglesHeld, QymVec3,
    QymWire,
};

/// `qym_build_boolean`: a boolean of two shapes, faces that a union leaves split along its seam merged. The base
/// gives every label it holds; the tool gives its Named and Role labels.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymBooleanAsk {
    /// The base (input [`super::QymInput::Source`]).
    pub(crate) base: *const QymShape,
    /// The tool (input [`super::QymInput::Tool`]).
    pub(crate) tool: *const QymShape,
    /// How the tool meets the base.
    pub(crate) joining: Code<QymJoining>,
}
layout!(QymBooleanAsk, size 24, align 8, base @ 0, tool @ 8, joining @ 16);

/// `qym_build_pattern`: copies placed and united by one fuse. Copy `k > 0` labels each face `Instance` with
/// `index = k` after the name of the face it copies.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymPatternAsk {
    /// The source (input [`super::QymInput::Source`]).
    pub(crate) source: *const QymShape,
    /// The placements, the identity first, two or more.
    pub(crate) copies: QymSlice<QymPlacement>,
    /// Whether the copies are united with the source or stand apart.
    pub(crate) joins: Code<QymPatternJoins>,
}
layout!(QymPatternAsk, size 32, align 8, source @ 0, copies @ 8, joins @ 24);

/// `qym_build_mirror`: a mirror about a plane.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymMirrorAsk {
    /// The source (input [`super::QymInput::Source`]).
    pub(crate) source: *const QymShape,
    /// The mirror plane.
    pub(crate) plane: QymPlane,
    /// What is kept.
    pub(crate) keeps: Code<QymMirrorKeeps>,
    /// How the image is labelled (`Instance` with `index = 1`).
    pub(crate) image: Code<QymImageNames>,
}
layout!(QymMirrorAsk, size 64, align 8, source @ 0, plane @ 8, keeps @ 56, image @ 60);

/// `qym_build_gather`: held bodies set side by side in one compound, every label kept.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymGatherAsk {
    /// The bodies, one or more (input [`super::QymInput::Source`]).
    pub(crate) bodies: QymSlice<*const QymShape>,
}
layout!(QymGatherAsk, size 16, align 8, bodies @ 0);

/// `qym_build_move`: a rigid move, its labels kept or turned into those of a copy of a pattern.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymMoveAsk {
    /// The source (input [`super::QymInput::Source`]).
    pub(crate) source: *const QymShape,
    /// The move.
    pub(crate) by: QymPlacement,
    /// The labels kept (`Source`) or those of copy `instance` of a pattern (`Instance`).
    pub(crate) image: Code<QymImageNames>,
    /// The copy of a pattern the labels are those of, from 1; read with `Instance` only.
    pub(crate) instance: u32,
}
layout!(QymMoveAsk, size 112, align 8, source @ 0, by @ 8, image @ 104, instance @ 108);

/// `qym_build_scale`: a shape scaled about the origin (an import brought in at another unit), labels kept.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymScaleAsk {
    /// The source (input [`super::QymInput::Source`]).
    pub(crate) source: *const QymShape,
    /// The factor, above zero.
    pub(crate) factor: f64,
}
layout!(QymScaleAsk, size 16, align 8, source @ 0, factor @ 8);

/// A shape and a plane: `qym_build_split_body`, `qym_build_split_faces` (input [`super::QymInput::Source`]),
/// `qym_ask_split_pieces`, `qym_ask_splits_faces` (input [`super::QymInput::Asked`]).
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymPlaneAsk {
    /// The shape.
    pub(crate) shape: *const QymShape,
    /// The plane.
    pub(crate) plane: QymPlane,
}
layout!(QymPlaneAsk, size 56, align 8, shape @ 0, plane @ 8);

/// `qym_build_take_solid`: one solid of several.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymTakeSolidAsk {
    /// The source (input [`super::QymInput::Source`]).
    pub(crate) source: *const QymShape,
    /// The place, in the order `qym_ask_solids` lists them; past the end refused with `SolidMissing`.
    pub(crate) solid: u32,
}
layout!(QymTakeSolidAsk, size 16, align 8, source @ 0, solid @ 8);

/// `qym_build_trim`: the piece of the source nearest a point, the tool dividing it.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymTrimAsk {
    /// The source (input [`super::QymInput::Source`]).
    pub(crate) source: *const QymShape,
    /// The tool (input [`super::QymInput::Tool`]).
    pub(crate) tool: *const QymShape,
    /// A point on the side kept.
    pub(crate) keep: QymPoint3,
}
layout!(QymTrimAsk, size 40, align 8, source @ 0, tool @ 8, keep @ 16);

/// A radius at a vertex of a variable fillet.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymRadiusAt {
    /// The vertex.
    pub(crate) at: QymPoint3,
    /// The radius there, above zero.
    pub(crate) radius: f64,
}
layout!(QymRadiusAt, size 32, align 8, at @ 0, radius @ 24);

/// A radius at a point along an edge of a variable fillet: [`qymcad_kernel_port::RadiusAlong`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymRadiusAlong {
    /// The edge.
    pub(crate) edge: QymName,
    /// The end of the edge the share is counted from.
    pub(crate) from: QymPoint3,
    /// A point a quarter of the edge on from `from` as the share runs: the way on a closed edge.
    pub(crate) toward: QymPoint3,
    /// The share of the edge's length from `from`, strictly between 0 and 1.
    pub(crate) share: f64,
    /// The radius there, above zero.
    pub(crate) radius: f64,
}
layout!(QymRadiusAlong, size 72, align 8, edge @ 0, from @ 8, toward @ 32, share @ 56, radius @ 64);

/// The radii of a variable fillet: at vertices and at points along the edges.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymVertexRadii {
    /// The radius at ends not listed.
    pub(crate) fallback: f64,
    /// The radii at vertices.
    pub(crate) at: QymSlice<QymRadiusAt>,
    /// How near a vertex of the body a listed point matches it: 1e-6 mm, the point coming from a rebuild of the same
    /// body ([`qymcad_kernel_port::RadiusAt::at`]).
    pub(crate) within: f64,
    /// The radii at points along the edges.
    pub(crate) along: QymSlice<QymRadiusAlong>,
    /// How the radius goes between two given.
    pub(crate) transition: Code<QymRadiusTransition>,
}
layout!(QymVertexRadii, size 56, align 8, fallback @ 0, at @ 8, within @ 24, along @ 32, transition @ 48);

/// The radius of one edge of a fillet given a radius of its own, by the edge's name.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymEdgeRadiusRow {
    /// The edge.
    pub(crate) edge: QymName,
    /// Its radius, above zero.
    pub(crate) radius: f64,
}
layout!(QymEdgeRadiusRow, size 16, align 8, edge @ 0, radius @ 8);

/// The span of one edge of a partial fillet given a span of its own, by the edge's name.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymEdgeSpanRow {
    /// The edge.
    pub(crate) edge: QymName,
    /// Where its span starts, a share of its length from its start.
    pub(crate) start: f64,
    /// Where it ends, after `start`.
    pub(crate) end: f64,
}
layout!(QymEdgeSpanRow, size 24, align 8, edge @ 0, start @ 8, end @ 16);

/// The radii of a fillet given per edge.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymEdgeRadii {
    /// The radius of an edge not listed.
    pub(crate) fallback: f64,
    /// The edges given a radius of their own.
    pub(crate) at: QymSlice<QymEdgeRadiusRow>,
}
layout!(QymEdgeRadii, size 24, align 8, fallback @ 0, at @ 8);

/// The radius of a fillet: [`qymcad_kernel_port::FilletRadius`].
#[repr(C, u32)]
#[derive(Clone, Copy)]
#[expect(dead_code, reason = "written by Rust and read by C++ only: rustc sees no read of the payload")]
pub(crate) enum QymFilletRadius {
    /// One radius on every edge.
    Constant {
        /// The radius.
        radius: f64,
    } = 1,
    /// Radii at vertices and along the edges.
    Varied(QymVertexRadii) = 2,
    /// A chord across the edge.
    Chord {
        /// The width, mm.
        width: f64,
    } = 3,
    /// A radius run out to zero at the ends of a contour that cannot end at it.
    RunOut {
        /// The radius, mm.
        radius: f64,
        /// The share of the end edge the radius runs out over.
        over: f64,
    } = 4,
    /// A radius per edge.
    PerEdge(QymEdgeRadii) = 5,
    /// A leg on each face, the first on the reference face.
    TwoLegs(QymTwoLegs) = 6,
    /// A chord turned about its middle, its legs found edge by edge from the angle between the faces.
    TiltedChord(QymTiltedChord) = 7,
}
layout!(QymFilletRadius, size 64, align 8);

/// `qym_build_fillet`: edges rounded. Edge `k` of `edges` labels its surface `Blend` with `index = k` after the
/// edge's name, the patch at its start / end `Corner` with `index = k`, `piece` 0 / 1. Every edge of the body is
/// listed by the Rust side when the person asked for every edge.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymFilletAsk {
    /// The body (input [`super::QymInput::Source`]).
    pub(crate) source: *const QymShape,
    /// The edges, by name.
    pub(crate) edges: QymSlice<QymName>,
    /// The radius.
    pub(crate) radius: QymFilletRadius,
    /// How far along tangent edges it reaches.
    pub(crate) chain: Code<QymChainReach>,
    /// The curve across it.
    pub(crate) section: Code<QymFilletSection>,
    /// How far from a corner of three or more each rounding stops, mm; zero for the corner as they meet there.
    pub(crate) setback: f64,
    /// The shoulder of a conic section, in (0, 1); read only for [`QymFilletSection::Conic`].
    pub(crate) rho: f64,
    /// What it does where its contact runs off its face.
    pub(crate) overflow: Code<QymOverflow>,
    /// How much of each edge it rounds.
    pub(crate) partial: Code<QymPartial>,
    /// Where the span of each edge starts, a share of its length; read only for [`QymPartial::Span`].
    pub(crate) part_start: f64,
    /// Where it ends, a share of its length from its start, after `part_start`; read only for [`QymPartial::Span`].
    pub(crate) part_end: f64,
    /// The edges given a span of their own; read only for [`QymPartial::Span`].
    pub(crate) own_spans: QymSlice<QymEdgeSpanRow>,
    /// The edges whose first leg lies on the other face of their pair; read only for [`QymFilletRadius::TwoLegs`].
    pub(crate) turned: QymSlice<QymName>,
}
layout!(
    QymFilletAsk,
    size 168,
    align 8,
    source @ 0,
    edges @ 8,
    radius @ 24,
    chain @ 88,
    section @ 92,
    setback @ 96,
    rho @ 104,
    overflow @ 112,
    partial @ 116,
    part_start @ 120,
    part_end @ 128,
    own_spans @ 136,
    turned @ 152
);

/// The face of an edge an asymmetric chamfer measures from: [`qymcad_kernel_port::ReferenceFace`].
#[repr(C, u32)]
#[derive(Clone, Copy)]
#[expect(dead_code, reason = "written by Rust and read by C++ only: rustc sees no read of the payload")]
pub(crate) enum QymReferenceFace {
    /// The first face of the edge's pair.
    FirstSide = 1,
    /// The second face.
    SecondSide = 2,
    /// A face picked by hand.
    Face {
        /// The face.
        face: QymName,
    } = 3,
    /// The first face of the pair by the walk of the body, as the released program laid it.
    FirstByWalk = 4,
    /// The second face by the walk.
    SecondByWalk = 5,
}
layout!(QymReferenceFace, size 16, align 8);

/// A leg on each face of an edge.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymTwoLegs {
    /// The leg on the reference face.
    pub(crate) first: f64,
    /// The leg on the other face.
    pub(crate) second: f64,
    /// The reference face.
    pub(crate) from: QymReferenceFace,
}
layout!(QymTwoLegs, size 32, align 8, first @ 0, second @ 8, from @ 16);

/// A chord turned about its middle.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymTiltedChord {
    /// The width across the edge, mm.
    pub(crate) width: f64,
    /// The turn from even, radians: positive lengthens the leg on the reference face.
    pub(crate) tilt: f64,
    /// The reference face.
    pub(crate) from: QymReferenceFace,
}
layout!(QymTiltedChord, size 32, align 8, width @ 0, tilt @ 8, from @ 16);

/// A leg and the angle of the bevel from the reference face.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymLegAndAngle {
    /// The leg on the reference face.
    pub(crate) leg: f64,
    /// The angle, strictly between zero and a quarter turn.
    pub(crate) angle: f64,
    /// The reference face.
    pub(crate) from: QymReferenceFace,
}
layout!(QymLegAndAngle, size 32, align 8, leg @ 0, angle @ 8, from @ 16);

/// The size of a chamfer: [`qymcad_kernel_port::ChamferSize`].
#[repr(C, u32)]
#[derive(Clone, Copy)]
#[expect(dead_code, reason = "written by Rust and read by C++ only: rustc sees no read of the payload")]
pub(crate) enum QymChamferSize {
    /// One leg on both faces.
    Equal {
        /// The leg.
        leg: f64,
    } = 1,
    /// A leg on each face.
    TwoLegs(QymTwoLegs) = 2,
    /// A leg and an angle.
    LegAndAngle(QymLegAndAngle) = 3,
}
layout!(QymChamferSize, size 40, align 8);

/// A size of a chamfer given one edge by its name.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymEdgeChamferRow {
    /// The edge.
    pub(crate) edge: QymName,
    /// Its size.
    pub(crate) size: QymChamferSize,
}
layout!(QymEdgeChamferRow, size 48, align 8, edge @ 0, size @ 8);

/// `qym_build_chamfer`: edges bevelled, labelled as a fillet's are.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymChamferAsk {
    /// The body (input [`super::QymInput::Source`]).
    pub(crate) source: *const QymShape,
    /// The edges, by name.
    pub(crate) edges: QymSlice<QymName>,
    /// The size.
    pub(crate) size: QymChamferSize,
    /// How far along tangent edges it reaches.
    pub(crate) chain: Code<QymChainReach>,
    /// How far from a corner of three each bevel stops, a smooth patch between; 0: the flat corner.
    pub(crate) setback: f64,
    /// The edges given a size of their own; every other edge takes `size`.
    pub(crate) own: QymSlice<QymEdgeChamferRow>,
    /// The edges whose first leg lies on the other face of their pair than the side names.
    pub(crate) turned: QymSlice<QymName>,
    /// What it does where its contact runs off its face.
    pub(crate) overflow: Code<QymOverflow>,
    /// How much of each edge it bevels.
    pub(crate) partial: Code<QymPartial>,
    /// Where the span of each edge starts, a share of its length; read only for [`QymPartial::Span`].
    pub(crate) part_start: f64,
    /// Where it ends, a share of its length from its start, after `part_start`; read only for [`QymPartial::Span`].
    pub(crate) part_end: f64,
    /// The edges given a span of their own; read only for [`QymPartial::Span`].
    pub(crate) own_spans: QymSlice<QymEdgeSpanRow>,
}
layout!(
    QymChamferAsk,
    size 152,
    align 8,
    source @ 0,
    edges @ 8,
    size @ 24,
    chain @ 64,
    setback @ 72,
    own @ 80,
    turned @ 96,
    overflow @ 112,
    partial @ 116,
    part_start @ 120,
    part_end @ 128,
    own_spans @ 136
);

/// The blend a limiting construction builds as the prisms it takes off.
#[repr(C, u32)]
#[derive(Clone, Copy)]
#[expect(dead_code, reason = "written by Rust and read by C++ only: rustc sees no read of the payload")]
pub(crate) enum QymBlendLimit {
    /// A fillet of a radius.
    Fillet {
        /// The radius.
        radius: f64,
    } = 1,
    /// A chamfer of two legs.
    Chamfer(QymTwoLegs) = 2,
    /// A chamfer of a leg and an angle.
    LegAndAngle(QymLegAndAngle) = 3,
}
layout!(QymBlendLimit, size 40, align 8);

/// `qym_build_blend_limit`: the exact construction of a blend refused at its size, for straight edges between planar
/// faces meeting convexly and sharing no vertex; anything else is refused with `BlendNotBuilt`. Labelled as a
/// fillet's are.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymBlendLimitAsk {
    /// The body (input [`super::QymInput::Source`]).
    pub(crate) source: *const QymShape,
    /// The edges, by name.
    pub(crate) edges: QymSlice<QymName>,
    /// The blend.
    pub(crate) blend: QymBlendLimit,
    /// How far along tangent edges the blend reaches.
    pub(crate) chain: Code<QymChainReach>,
    /// How the bevels meet where edges asked share a vertex.
    pub(crate) corners: Code<QymBlendCorners>,
    /// The edges of a bevel whose first leg lies on the other face of their pair.
    pub(crate) turned: QymSlice<QymName>,
    /// The edges of a bevel given a size of their own; every other edge takes `blend`.
    pub(crate) own: QymSlice<QymEdgeChamferRow>,
}
layout!(
    QymBlendLimitAsk,
    size 104,
    align 8,
    source @ 0,
    edges @ 8,
    blend @ 24,
    chain @ 64,
    corners @ 68,
    turned @ 72,
    own @ 88
);

/// One edge rounded alone at one radius, for `qym_fillet_alone`.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymAloneTry {
    /// The edge, by name.
    pub(crate) edge: QymName,
    /// The radius, mm.
    pub(crate) radius: f64,
}
layout!(QymAloneTry, size 16, align 8, edge @ 0, radius @ 8);

/// `qym_fillet_alone`: every edge of `tries` rounded alone at its radius, as `qym_build_fillet` of it alone would
/// round it; whether each took is written to the place of its try (1 took, 0 refused).
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymAloneAsk {
    /// The body (input [`super::QymInput::Source`]).
    pub(crate) source: *const QymShape,
    /// The tries.
    pub(crate) tries: QymSlice<QymAloneTry>,
    /// How far along tangent edges each try reaches.
    pub(crate) chain: Code<QymChainReach>,
    /// The curve across each rounding tried.
    pub(crate) section: Code<QymFilletSection>,
    /// The shoulder of a conic section, in (0, 1); read only for [`QymFilletSection::Conic`].
    pub(crate) rho: f64,
    /// What each rounding tried does where its contact runs off its face.
    pub(crate) overflow: Code<QymOverflow>,
}
layout!(QymAloneAsk, size 48, align 8, source @ 0, tries @ 8, chain @ 24, section @ 28, rho @ 32, overflow @ 40);

/// `qym_build_shell`: faces opened, walls left; each inner wall labelled `ShellWall` after the name of the face it
/// is the image of.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymShellAsk {
    /// The body (input [`super::QymInput::Source`]).
    pub(crate) source: *const QymShape,
    /// The wall thickness, above zero.
    pub(crate) thickness: f64,
    /// Which way the wall goes.
    pub(crate) side: Code<QymShellSide>,
    /// The faces opened.
    pub(crate) open: QymSlice<QymName>,
    /// Whether the faces opened take along the roundings tangent to their rims.
    pub(crate) chain: Code<QymChainReach>,
}
layout!(QymShellAsk, size 48, align 8, source @ 0, thickness @ 8, side @ 16, open @ 24, chain @ 40);

/// What `qym_build_shell` tells beside the body it hands out.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(crate) struct QymShellNotes {
    /// How many inner edges a rounding thicker than the wall asked rounded r - t stay sharp.
    pub(crate) inner_sharp: u32,
}
layout!(QymShellNotes, size 4, align 4, inner_sharp @ 0);

/// Where a thickened plate goes: [`qymcad_kernel_port::PlateJoin`].
#[repr(C, u32)]
#[derive(Clone, Copy)]
#[expect(dead_code, reason = "written by Rust and read by C++ only: rustc sees no read of the payload")]
pub(crate) enum QymPlateJoin {
    /// A body of its own.
    Apart = 1,
    /// United with a held body.
    Into {
        /// The body (input [`super::QymInput::Join`]).
        body: *const QymShape,
    } = 2,
}
layout!(QymPlateJoin, size 16, align 8);

/// What of a face a plate is raised from.
#[repr(C, u32)]
#[derive(Clone, Copy)]
#[expect(dead_code, reason = "written by Rust and read by C++ only: rustc sees no read of the payload")]
pub(crate) enum QymPlateOf {
    /// The face whole.
    Whole = 1,
    /// Each sheet of the face that looks one way along a direction, a solid of its own, less what another hides.
    Parted {
        /// The direction.
        along: QymVec3,
        /// A point of the plane the face is seen from.
        from: QymPoint3,
    } = 2,
}
layout!(QymPlateOf, size 56, align 8);

/// `qym_build_thicken`: a face made a plate; the offset side labelled `Thickened` after the face, each wall
/// `ThickenWall` after the boundary edge it is swept from.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymThickenAsk {
    /// The body holding the face (input [`super::QymInput::Source`]).
    pub(crate) source: *const QymShape,
    /// The face.
    pub(crate) face: QymName,
    /// The thickness, signed: positive along the face's normal.
    pub(crate) thickness: f64,
    /// Where the plate goes.
    pub(crate) join: QymPlateJoin,
    /// What of the face it is raised from.
    pub(crate) of: QymPlateOf,
}
layout!(QymThickenAsk, size 96, align 8, source @ 0, face @ 8, thickness @ 16, join @ 24, of @ 40);

/// `qym_build_offset_faces`: faces offset into a sheet, each labelled `Instance` `index 0` after its source face.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymOffsetAsk {
    /// The body (input [`super::QymInput::Source`]).
    pub(crate) source: *const QymShape,
    /// The faces.
    pub(crate) faces: QymSlice<QymName>,
    /// The distance along the normals, signed.
    pub(crate) distance: f64,
}
layout!(QymOffsetAsk, size 32, align 8, source @ 0, faces @ 8, distance @ 24);

/// `qym_build_draft`: faces tilted about a neutral plane; each side face a tilt makes labelled `DraftSide` after the
/// face tilted.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymDraftAsk {
    /// The body (input [`super::QymInput::Source`]).
    pub(crate) source: *const QymShape,
    /// The faces to tilt.
    pub(crate) faces: QymSlice<QymName>,
    /// The lean, strictly between zero and a quarter turn.
    pub(crate) angle: f64,
    /// The direction the mould is drawn in.
    pub(crate) pull: QymVec3,
    /// The plane where the faces keep their size.
    pub(crate) neutral: QymPlane,
}
layout!(QymDraftAsk, size 104, align 8, source @ 0, faces @ 8, angle @ 24, pull @ 32, neutral @ 56);

/// `qym_build_push_face`: one face pushed along its own normal.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymPushAsk {
    /// The body (input [`super::QymInput::Source`]).
    pub(crate) source: *const QymShape,
    /// The face.
    pub(crate) face: QymName,
    /// The distance, not zero: positive adds material.
    pub(crate) distance: f64,
}
layout!(QymPushAsk, size 24, align 8, source @ 0, face @ 8, distance @ 16);

/// A set of faces of a body: `qym_build_remove_faces`, `qym_build_copy_faces` (copies labelled `Instance`
/// `index 0` after their source face).
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymFaceSetAsk {
    /// The body (input [`super::QymInput::Source`]).
    pub(crate) source: *const QymShape,
    /// The faces.
    pub(crate) faces: QymSlice<QymName>,
}
layout!(QymFaceSetAsk, size 24, align 8, source @ 0, faces @ 8);

/// `qym_build_patch`: a surface spanned over edges, labelled `Patch` `index 0`.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymPatchAsk {
    /// The body (input [`super::QymInput::Source`]).
    pub(crate) source: *const QymShape,
    /// The boundary edges.
    pub(crate) edges: QymSlice<QymName>,
    /// How it meets the faces beside.
    pub(crate) continuity: Code<QymContinuity>,
}
layout!(QymPatchAsk, size 32, align 8, source @ 0, edges @ 8, continuity @ 24);

/// `qym_build_replace_faces`: faces replaced by a held sheet, sewn within [`super::QymTolerances::weld`].
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymReplaceAsk {
    /// The body (input [`super::QymInput::Source`]).
    pub(crate) source: *const QymShape,
    /// The faces replaced.
    pub(crate) faces: QymSlice<QymName>,
    /// The sheet (input [`super::QymInput::Surface`]).
    pub(crate) surface: *const QymShape,
}
layout!(QymReplaceAsk, size 32, align 8, source @ 0, faces @ 8, surface @ 24);

/// `qym_build_stitch`: sheets stitched into one; a surface that closes becomes a solid.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymStitchAsk {
    /// The sheets, two or more (input [`super::QymInput::Sheet`]).
    pub(crate) sheets: QymSlice<*const QymShape>,
    /// The largest gap between edges that are joined.
    pub(crate) gap: f64,
}
layout!(QymStitchAsk, size 24, align 8, sheets @ 0, gap @ 16);

/// How a helix rises: [`qymcad_kernel_port::HelixPitch`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymHelixPitch {
    /// The rise of one turn.
    pub(crate) lead: f64,
    /// How many starts; past the builder's limit refused with `TooManyStarts`.
    pub(crate) starts: u32,
    /// Which way it turns.
    pub(crate) hand: Code<QymHand>,
}
layout!(QymHelixPitch, size 16, align 8, lead @ 0, starts @ 8, hand @ 12);

/// How far a helix runs: [`qymcad_kernel_port::HelixRun`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymHelixRun {
    /// The length along the axis.
    pub(crate) length: f64,
    /// The run-out at the start.
    pub(crate) lead_in: f64,
    /// The run-out at the end.
    pub(crate) lead_out: f64,
}
layout!(QymHelixRun, size 24, align 8, length @ 0, lead_in @ 8, lead_out @ 16);

/// `qym_build_helical`: a helical groove or rib cut from or united with the source, the reliefs and lead-ins cut too.
/// Edge `e` of the profile, start `s` labels its faces `ThreadGroove` with `index = e`, `piece = s` from
/// [`super::QymLabelSource::WirePlace`]; the reliefs `ThreadRelief` with `index` a [`super::QymReliefKind`] and
/// `piece` a [`super::QymHelixEnd`].
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymHelicalAsk {
    /// The body (input [`super::QymInput::Source`]).
    pub(crate) source: *const QymShape,
    /// The axis in the world.
    pub(crate) axis: QymAxis,
    /// The radius of the surface the profile is swept on.
    pub(crate) radius: f64,
    /// The axial section: X along the axis, Y outward; exact segments and arcs.
    pub(crate) profile: QymWire,
    /// How it rises.
    pub(crate) pitch: QymHelixPitch,
    /// How far it runs.
    pub(crate) run: QymHelixRun,
    /// Groove or rib.
    pub(crate) kind: Code<QymHelixKind>,
    /// How far the whole profile is moved in radially.
    pub(crate) crest_relief: f64,
}
layout!(
    QymHelicalAsk, size 160, align 8, source @ 0, axis @ 8, radius @ 56, profile @ 64, pitch @ 104, run @ 120,
    kind @ 144, crest_relief @ 152,
);

/// `qym_build_from_mesh`: a mesh made a body of its flat faces, sewn; a solid where it closes. The triangles of the
/// mesh are kept as the triangulation of its planar faces. Faces and edges are labelled Positional.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymFromMeshAsk {
    /// The vertices.
    pub(crate) vertices: QymSlice<QymPoint3>,
    /// The triangles, wound outward.
    pub(crate) triangles: QymSlice<QymTriangle>,
}
layout!(QymFromMeshAsk, size 32, align 8, vertices @ 0, triangles @ 16);

/// `qym_mesh_tessellate`: a shape triangulated at a deflection (the port's one rule, or the export's own).
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymTessellateAsk {
    /// The shape (input [`super::QymInput::Asked`]).
    pub(crate) shape: *const QymShape,
    /// The largest distance between a face and its triangles, above zero.
    pub(crate) deflection: f64,
    /// The largest turn between the normals of two neighbouring triangles, rad, above zero.
    pub(crate) angle: f64,
    /// The turn a face left without triangles at a finer `angle` is tried at once more, rad, above zero.
    pub(crate) fallback: f64,
    /// What becomes of the triangles the shape holds already.
    pub(crate) held: Code<QymTrianglesHeld>,
}
layout!(QymTessellateAsk, size 40, align 8, shape @ 0, deflection @ 8, angle @ 16, fallback @ 24, held @ 32);

/// `qym_mesh_strays`: how far the triangles a shape was given last stray from its faces.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymStraysAsk {
    /// The shape, tessellated before (input [`super::QymInput::Asked`]).
    pub(crate) shape: *const QymShape,
    /// The distance past which a point is measured to the nearest point of its surface, above zero, mm.
    pub(crate) within: f64,
}
layout!(QymStraysAsk, size 16, align 8, shape @ 0, within @ 8);

/// `qym_heal_drop_slivers`: faces narrower than a width taken out of a shape the caller owns, in place.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymSliverAsk {
    /// The shape, owned by the caller and not yet landed (input [`super::QymInput::Source`]).
    pub(crate) shape: *mut QymShape,
    /// The width under which a face is a crack: 1e-5 mm for every result, the strip of a step back for a sized one.
    pub(crate) width: f64,
}
layout!(QymSliverAsk, size 16, align 8, shape @ 0, width @ 8);

/// The bytes of a blob: `qym_blob_read`.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymBytesAsk {
    /// The bytes.
    pub(crate) bytes: QymSlice<u8>,
}
layout!(QymBytesAsk, size 16, align 8, bytes @ 0);
