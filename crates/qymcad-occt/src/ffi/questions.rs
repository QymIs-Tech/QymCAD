//! The requests and answers of the entries that ask: question asks, their fixed answers and the rows a list answer of
//! a question holds (kinds, room, tolerance, volume, validity, marks, bounds, the curvature across an edge, solids,
//! faces, clashes, names held, shares). An answer is written by the C++ side, so every choice in it is a
//! [`super::Code`] and every optional value carries its own [`QymHas`] state.

use super::{
    Code, QymAxis, QymBodyKind, QymBoxMethod, QymBoxState, QymChainReach, QymElement, QymLabel, QymMark, QymMeasure,
    QymName, QymPlacement, QymPoint3, QymPrecision, QymRoomTag, QymRoundness, QymShape, QymSharing, QymSlice,
    QymSurfaceKind, QymValidity, QymVec3,
};

/// `qym_ask_kind`: what a shape is.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymKindOut {
    /// Solid, sheet or empty.
    pub(crate) kind: Code<QymBodyKind>,
    /// How many solids.
    pub(crate) solids: u32,
    /// How many shells.
    pub(crate) shells: u32,
    /// How many faces.
    pub(crate) faces: u32,
    /// How many edges.
    pub(crate) edges: u32,
    /// How many vertices.
    pub(crate) vertices: u32,
    /// How many edges bound one face only, seams not counted.
    pub(crate) free_edges: u32,
    /// How many edges of no length (at a pole, an apex), counted in `edges`.
    pub(crate) degenerated: u32,
    /// How many loops the faces have, each face's own: the faces and their inner loops.
    pub(crate) wires: u32,
}
layout!(
    QymKindOut, size 36, align 4,
    kind @ 0, solids @ 4, shells @ 8, faces @ 12, edges @ 16, vertices @ 20, free_edges @ 24, degenerated @ 28,
    wires @ 32
);

/// `qym_blend_room`: what the faces beside one edge asked hold of a rounding, and the face that holds the least.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymRoomOut {
    /// Measured or not.
    pub(crate) tag: Code<QymRoomTag>,
    /// The largest radius the faces hold, mm, where measured.
    pub(crate) largest: f64,
    /// The name of the face that holds the least; bits 0 where it is not told.
    pub(crate) narrow: QymName,
}
layout!(QymRoomOut, size 24, align 8, tag @ 0, largest @ 8, narrow @ 16);

/// `qym_ask_tolerance`: the largest tolerance of a shape.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymToleranceOut {
    /// The largest tolerance of its vertices, edges and faces, mm.
    pub(crate) largest: f64,
}
layout!(QymToleranceOut, size 8, align 8, largest @ 0);

/// `qym_ask_volume`.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymVolumeAsk {
    /// The shape (input [`super::QymInput::Asked`]).
    pub(crate) shape: *const QymShape,
    /// How exactly.
    pub(crate) precision: Code<QymPrecision>,
}
layout!(QymVolumeAsk, size 16, align 8, shape @ 0, precision @ 8);

/// The answer of `qym_ask_volume`: zero for a sheet and for an empty shape.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymVolumeOut {
    /// The volume.
    pub(crate) volume: f64,
}
layout!(QymVolumeOut, size 8, align 8, volume @ 0);

/// The answer of `qym_ask_validity`: `BRepCheck_Analyzer` with its geometric checks, remembered on the shape.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymValidityOut {
    /// Sound or broken.
    pub(crate) validity: Code<QymValidity>,
}
layout!(QymValidityOut, size 4, align 4, validity @ 0);

/// The answer of `qym_ask_marks`: what a shape holds of what was learnt of it; `validity` is read only when
/// `checked` is known.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymMarksOut {
    /// Whether the check of a sound solid was made.
    pub(crate) checked: Code<QymMark>,
    /// What it found.
    pub(crate) validity: Code<QymValidity>,
    /// Whether the faces the operation that made the shape made or trimmed are known.
    pub(crate) made_faces: Code<QymMark>,
}
layout!(QymMarksOut, size 12, align 4, checked @ 0, validity @ 4, made_faces @ 8);

/// `qym_ask_bounds`.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymBoundsAsk {
    /// The shape (input [`super::QymInput::Asked`]).
    pub(crate) shape: *const QymShape,
    /// How the box is measured.
    pub(crate) method: Code<QymBoxMethod>,
}
layout!(QymBoundsAsk, size 16, align 8, shape @ 0, method @ 8);

/// The answer of `qym_ask_bounds`: [`qymcad_math::Box3`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymBoundsOut {
    /// Empty or spanned.
    pub(crate) state: Code<QymBoxState>,
    /// The lower corner.
    pub(crate) min: QymPoint3,
    /// The upper corner.
    pub(crate) max: QymPoint3,
}
layout!(QymBoundsOut, size 56, align 8, state @ 0, min @ 8, max @ 32);

/// `qym_ask_edge_curvature`: the edge of `shape` by its name, how many stations along it.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymEdgeCurvatureAsk {
    /// The shape (input [`super::QymInput::Asked`]).
    pub(crate) shape: *const QymShape,
    /// The edge.
    pub(crate) edge: QymName,
    /// How many stations, 1 to 1000.
    pub(crate) stations: u32,
}
layout!(QymEdgeCurvatureAsk, size 24, align 8, shape @ 0, edge @ 8, stations @ 16);

/// A row of `qym_ask_edge_curvature`: a station of the edge, the direction across it in the tangent plane of its first
/// face, and the normal curvature of each of its faces that way, signed to the face's outward normal.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymCurvatureRow {
    /// The point of the edge.
    pub(crate) at: QymPoint3,
    /// The direction across the edge.
    pub(crate) across: QymVec3,
    /// The label of the first face.
    pub(crate) first_face: QymLabel,
    /// Its normal curvature across the edge, 1/mm.
    pub(crate) first: f64,
    /// The label of the second face.
    pub(crate) second_face: QymLabel,
    /// Its normal curvature across the edge, 1/mm.
    pub(crate) second: f64,
}
layout!(
    QymCurvatureRow, size 128, align 8,
    at @ 0, across @ 24, first_face @ 48, first @ 80, second_face @ 88, second @ 120
);

/// `qym_ask_blend_ribbon`: the edge of `shape` by its name, the radius of the rounding asked of it, how many stations
/// along it.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymBlendRibbonAsk {
    /// The shape (input [`super::QymInput::Asked`]).
    pub(crate) shape: *const QymShape,
    /// The edge.
    pub(crate) edge: QymName,
    /// The radius, mm, above zero.
    pub(crate) radius: f64,
    /// How many stations, 1 to 1000.
    pub(crate) stations: u32,
}
layout!(QymBlendRibbonAsk, size 32, align 8, shape @ 0, edge @ 8, radius @ 16, stations @ 24);

/// A row of `qym_ask_blend_ribbon`: a station of the edge, the centre of the ball of the radius rolling along it there,
/// and the points it touches the first and the second face at.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymRibbonRow {
    /// The point of the edge.
    pub(crate) at: QymPoint3,
    /// The centre of the ball.
    pub(crate) centre: QymPoint3,
    /// Where it touches the first face.
    pub(crate) first: QymPoint3,
    /// Where it touches the second face.
    pub(crate) second: QymPoint3,
}
layout!(QymRibbonRow, size 96, align 8, at @ 0, centre @ 24, first @ 48, second @ 72);

/// A row of `qym_ask_chamfer_legs`: an edge of an asymmetric chamfer, its middle, the direction from there into the
/// face its first leg lies on, and the label of that face.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymLegRow {
    /// The middle of the edge.
    pub(crate) at: QymPoint3,
    /// The direction from it into the face of the first leg.
    pub(crate) into: QymVec3,
    /// The direction of the edge there.
    pub(crate) along: QymVec3,
    /// The edge, by the name it was asked by.
    pub(crate) edge: QymName,
    /// The label of the face of the first leg.
    pub(crate) face: QymLabel,
}
layout!(QymLegRow, size 112, align 8, at @ 0, into @ 24, along @ 48, edge @ 72, face @ 80);

/// A row of `qym_ask_solids`: one solid in the order of the shape (for the pieces of a split, back to front along
/// the plane's normal).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymSolidRow {
    /// Its centre of mass.
    pub(crate) centre: QymPoint3,
    /// Its volume.
    pub(crate) volume: f64,
    /// Its face of the least name; a label of no kind where no face of it is named.
    pub(crate) mark: QymLabel,
}
layout!(QymSolidRow, size 64, align 8, centre @ 0, volume @ 24, mark @ 32);

/// The answer of `qym_ask_face_axis`: [`qymcad_kernel_port::FaceAxis`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymFaceAxisOut {
    /// Round or not.
    pub(crate) state: Code<QymRoundness>,
    /// The axis of a round face.
    pub(crate) axis: QymAxis,
}
layout!(QymFaceAxisOut, size 56, align 8, state @ 0, axis @ 8);

/// A row of `qym_ask_faces`: [`qymcad_kernel_port::FaceInfo`], one per face in the order of the shape.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymFaceRow {
    /// Its label.
    pub(crate) face: QymLabel,
    /// The kind of its surface.
    pub(crate) kind: Code<QymSurfaceKind>,
    /// The point of its surface at the middle of its parametric bounds, from the B-rep.
    pub(crate) at: QymPoint3,
    /// The normal there, out of the material.
    pub(crate) normal: QymVec3,
    /// The normal of its surface at the middle of the surface's own parameter bounds, out of the material; zero when
    /// there is none.
    pub(crate) surface_normal: QymVec3,
    /// The axis of a round face: read with the row, so the axes of a body take one walk of its faces.
    pub(crate) axis: QymFaceAxisOut,
}
layout!(QymFaceRow, size 168, align 8, face @ 0, kind @ 32, at @ 40, normal @ 64, surface_normal @ 88, axis @ 112);

/// A face of a shape by name: `qym_ask_face_axis`, `qym_ask_face_edges`. A name the shape does not carry is refused
/// with `FacesNotFound` (`missing = 1`).
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymFaceAsk {
    /// The shape (input [`super::QymInput::Asked`]).
    pub(crate) shape: *const QymShape,
    /// The face.
    pub(crate) face: QymName,
}
layout!(QymFaceAsk, size 16, align 8, shape @ 0, face @ 8);

/// `qym_ask_blend_chain`: the edges a blend of `edges` reaching as `chain` asks takes.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymBlendChainAsk {
    /// The shape (input [`super::QymInput::Asked`]).
    pub(crate) shape: *const QymShape,
    /// The edges asked.
    pub(crate) edges: QymSlice<QymName>,
    /// How far along tangent edges the blend reaches.
    pub(crate) chain: Code<QymChainReach>,
}
layout!(QymBlendChainAsk, size 32, align 8, shape @ 0, edges @ 8, chain @ 24);

/// `qym_ask_full_round`: the edges of `shape` of the face a full round replaces.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymFullRoundAsk {
    /// The shape (input [`super::QymInput::Asked`]).
    pub(crate) shape: *const QymShape,
    /// The edges of the face.
    pub(crate) edges: QymSlice<QymName>,
}
layout!(QymFullRoundAsk, size 24, align 8, shape @ 0, edges @ 8);

/// The answer of `qym_ask_full_round`: the radius inscribed in the face and its two sides, and the two edges it shares
/// with them.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymFullRoundOut {
    /// The radius, mm.
    pub(crate) radius: f64,
    /// The edge of the face with its first side.
    pub(crate) first: QymName,
    /// The edge of the face with its second side.
    pub(crate) second: QymName,
}
layout!(QymFullRoundOut, size 24, align 8, radius @ 0, first @ 8, second @ 16);

/// A shape placed for a clash question.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymPlacedShape {
    /// The shape (input [`super::QymInput::Asked`]).
    pub(crate) shape: *const QymShape,
    /// Where it stands in the assembly.
    pub(crate) place: QymPlacement,
}
layout!(QymPlacedShape, size 104, align 8, shape @ 0, place @ 8);

/// `qym_ask_interference`: the volume two placed shapes share, measured on copies.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymClashAsk {
    /// One shape.
    pub(crate) first: QymPlacedShape,
    /// The other.
    pub(crate) second: QymPlacedShape,
}
layout!(QymClashAsk, size 208, align 8, first @ 0, second @ 104);

/// The answer of `qym_ask_interference`: [`qymcad_kernel_port::Overlap`] before its 1e-3 mm^3 floor, which the Rust
/// side applies.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymInterferenceOut {
    /// Measured or not.
    pub(crate) state: Code<QymMeasure>,
    /// The shared volume.
    pub(crate) volume: f64,
}
layout!(QymInterferenceOut, size 16, align 8, state @ 0, volume @ 8);

/// `qym_ask_names_held`: which names a shape carries among its faces or edges.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymNamesAsk {
    /// The shape (input [`super::QymInput::Asked`]).
    pub(crate) shape: *const QymShape,
    /// Faces or edges.
    pub(crate) element: Code<QymElement>,
    /// The names.
    pub(crate) names: QymSlice<QymName>,
}
layout!(QymNamesAsk, size 32, align 8, shape @ 0, element @ 8, names @ 16);

/// The answer of `qym_ask_names_held` beside the rows of the names missing.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymNamesHeldOut {
    /// How many elements of that kind the shape holds under a name of the document.
    pub(crate) held: u32,
}
layout!(QymNamesHeldOut, size 4, align 4, held @ 0);

/// Two shapes: `qym_ask_shares`.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymPairAsk {
    /// One (input [`super::QymInput::Asked`]).
    pub(crate) first: *const QymShape,
    /// The other (input [`super::QymInput::Asked`]).
    pub(crate) second: *const QymShape,
}
layout!(QymPairAsk, size 16, align 8, first @ 0, second @ 8);

/// `qym_blend_kept_in`: a result of a blend and the body it blends.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymBlendKeptAsk {
    /// The body blended (input [`super::QymInput::Source`]).
    pub(crate) source: *const QymShape,
    /// The result (input [`super::QymInput::Asked`]).
    pub(crate) made: *const QymShape,
    /// The size of the blend, mm.
    pub(crate) reach: f64,
}
layout!(QymBlendKeptAsk, size 24, align 8, source @ 0, made @ 8, reach @ 16);

/// The answer of `qym_ask_shares`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymShareOut {
    /// Shares or apart.
    pub(crate) sharing: Code<QymSharing>,
}
layout!(QymShareOut, size 4, align 4, sharing @ 0);
