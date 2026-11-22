//! The requests and answers of the entries that ask, tessellate, name and exchange: question asks and their fixed
//! answers, the rows a list answer holds, the views of the result objects (mesh, edges, naming facts, import) and
//! the export request. An answer is written by the C++ side, so every choice in it is a [`super::Code`] and every
//! optional value carries its own [`QymHas`] state.

use core::marker::PhantomData;

use super::{
    Code, QymAxis, QymBodyKind, QymBoxMethod, QymBoxState, QymCurveShape, QymElement, QymFormat, QymHas, QymJunction,
    QymLabel, QymLengthUnit, QymMark, QymMeasure, QymName, QymOnFace, QymOptIndex, QymOptRgb, QymOptShape, QymOptStr,
    QymOptVec3, QymPlacement, QymPoint3, QymPrecision, QymRgb, QymRoomTag, QymRoundness, QymRowKind, QymShape,
    QymSharing, QymSide, QymSlice, QymStr, QymSurfaceKind, QymTriangle, QymValidity, QymVec3,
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
}
layout!(QymKindOut, size 16, align 4, kind @ 0, solids @ 4, shells @ 8, faces @ 12);

/// `qym_blend_room`: what the faces beside one edge asked hold of a rounding.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymRoomOut {
    /// Measured or not.
    pub(crate) tag: Code<QymRoomTag>,
    /// The largest radius the faces hold, mm, where measured.
    pub(crate) largest: f64,
}
layout!(QymRoomOut, size 16, align 8, tag @ 0, largest @ 8);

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

/// A row of `qym_ask_solids`: one solid in the order of the shape (for the pieces of a split, back to front along
/// the plane's normal).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymSolidRow {
    /// Its centre of mass.
    pub(crate) centre: QymPoint3,
    /// Its volume.
    pub(crate) volume: f64,
}
layout!(QymSolidRow, size 32, align 8, centre @ 0, volume @ 24);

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

/// The answer of `qym_ask_min_round`: the smallest radius of a round face of the shape, for a shell's wall.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymMinRoundOut {
    /// Whether the shape has a round face.
    pub(crate) state: Code<QymHas>,
    /// The radius.
    pub(crate) radius: f64,
}
layout!(QymMinRoundOut, size 16, align 8, state @ 0, radius @ 8);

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

/// The faces of a tessellation: a run of triangles per face, in the order of the shape's unique faces (the place a
/// [`qymcad_kernel_port::FaceIndex`] counts by).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymMeshFace {
    /// Its label.
    pub(crate) label: QymLabel,
    /// The first of its triangles.
    pub(crate) first: u32,
    /// How many; none for a face that did not mesh.
    pub(crate) count: u32,
}
layout!(QymMeshFace, size 40, align 8, label @ 0, first @ 32, count @ 36);

/// What a `QymMesh` holds, valid until it is freed.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymMeshView {
    /// The vertices.
    pub(crate) vertices: QymSlice<QymPoint3>,
    /// The normal of the surface at every vertex, out of the body; one per vertex, zero where it has none.
    pub(crate) normals: QymSlice<QymVec3>,
    /// The triangles, wound outward.
    pub(crate) triangles: QymSlice<QymTriangle>,
    /// The faces.
    pub(crate) faces: QymSlice<QymMeshFace>,
    /// How many faces got no triangle: each is a hole in the display mesh.
    pub(crate) faces_unmeshed: u32,
}
layout!(QymMeshView, size 72, align 8, vertices @ 0, normals @ 16, triangles @ 32, faces @ 48, faces_unmeshed @ 64);

/// The circle of an edge row.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymEdgeCircle {
    /// Circular or other: the rest is read only for a circle.
    pub(crate) shape: Code<QymCurveShape>,
    /// The centre.
    pub(crate) centre: QymPoint3,
    /// The normal of its plane.
    pub(crate) axis: QymVec3,
    /// The radius.
    pub(crate) radius: f64,
}
layout!(QymEdgeCircle, size 64, align 8, shape @ 0, centre @ 8, axis @ 32, radius @ 56);

/// One edge of `qym_edges_list`: [`qymcad_kernel_port::EdgeInfo`] in f64 throughout. Degenerate edges are not
/// listed. Its middle is the point at half its length, the one definition picking and naming both use.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymEdgeRow {
    /// Its label.
    pub(crate) label: QymLabel,
    /// Its first point.
    pub(crate) start: QymPoint3,
    /// Its last point.
    pub(crate) end: QymPoint3,
    /// The point at half its length.
    pub(crate) middle: QymPoint3,
    /// Its direction at the middle, a unit.
    pub(crate) tangent: QymVec3,
    /// Its circle.
    pub(crate) circle: QymEdgeCircle,
    /// The normal of a face beside it at its middle.
    pub(crate) face_normal: QymOptVec3,
    /// Whether its two faces meet smoothly.
    pub(crate) junction: Code<QymJunction>,
    /// Its vertex at the start, in `QymEdgesView::vertices`; a closed edge has the same vertex at both ends.
    pub(crate) start_vertex: QymOptIndex,
    /// Its vertex at the end.
    pub(crate) end_vertex: QymOptIndex,
    /// The first of its polyline points in `QymEdgesView::points`: 24 on an analytic curve, 8 per span of a
    /// B-spline.
    pub(crate) points_first: u32,
    /// How many polyline points.
    pub(crate) points_count: u32,
}
layout!(
    QymEdgeRow, size 256, align 8, label @ 0, start @ 32, end @ 56, middle @ 80, tangent @ 104, circle @ 128,
    face_normal @ 192, junction @ 224, start_vertex @ 228, end_vertex @ 236, points_first @ 244, points_count @ 248,
);

/// What a `QymEdges` holds, valid until it is freed.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymEdgesView {
    /// The edges.
    pub(crate) edges: QymSlice<QymEdgeRow>,
    /// The polyline points of every edge, edge after edge.
    pub(crate) points: QymSlice<QymPoint3>,
    /// The vertices of the shape.
    pub(crate) vertices: QymSlice<QymPoint3>,
}
layout!(QymEdgesView, size 48, align 8, edges @ 0, points @ 16, vertices @ 32);

/// Where a face lies: the point of its surface at the middle of its parametric bounds and the normal there, from the
/// B-rep, so a name made from it does not move with the deflection.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymFacePlaceRow {
    /// The face.
    pub(crate) face: QymLabel,
    /// The point.
    pub(crate) at: QymPoint3,
    /// The normal, out of the material.
    pub(crate) normal: QymVec3,
}
layout!(QymFacePlaceRow, size 80, align 8, face @ 0, at @ 32, normal @ 56);

/// A face sharing its surface object (at the same location) with an earlier face: the pieces of a split face the
/// history did not tell.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymSameSurfaceRow {
    /// The face.
    pub(crate) face: QymLabel,
    /// The first face met on that surface.
    pub(crate) first: QymLabel,
}
layout!(QymSameSurfaceRow, size 64, align 8, face @ 0, first @ 32);

/// The two faces of an edge. A free edge of a sheet pairs its face with the face that stood beside its source edge
/// in the body the sheet was cut from; an edge inside one face, or a seam, pairs the face with itself.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymEdgeFacesRow {
    /// The edge.
    pub(crate) edge: QymLabel,
    /// One face.
    pub(crate) first: QymLabel,
    /// The other.
    pub(crate) second: QymLabel,
}
layout!(QymEdgeFacesRow, size 96, align 8, edge @ 0, first @ 32, second @ 64);

/// A face meeting an end of an edge, apart from the edge's own two: what tells twin edges apart by the recipe.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymEndFaceRow {
    /// The edge.
    pub(crate) edge: QymLabel,
    /// The face.
    pub(crate) face: QymLabel,
}
layout!(QymEndFaceRow, size 64, align 8, edge @ 0, face @ 32);

/// Where an edge stands: its point at half its length (a degenerate edge: its vertex).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymEdgeMiddleRow {
    /// The edge.
    pub(crate) edge: QymLabel,
    /// The point.
    pub(crate) at: QymPoint3,
}
layout!(QymEdgeMiddleRow, size 56, align 8, edge @ 0, at @ 32);

/// An edge with one face on both sides, and where it stands on that face in millionths of the face's parametric
/// range: along the seam then across it, or along U then V for an edge inside.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymEdgeOnFaceRow {
    /// The edge.
    pub(crate) edge: QymLabel,
    /// What kind of edge.
    pub(crate) kind: Code<QymOnFace>,
    /// The first place, 0 to 1 000 000.
    pub(crate) along: u32,
    /// The second place, 0 to 1 000 000.
    pub(crate) across: u32,
}
layout!(QymEdgeOnFaceRow, size 48, align 8, edge @ 0, kind @ 32, along @ 36, across @ 40);

/// A piece of a face the operation split: the label of the face it was cut from and its place among the pieces as
/// the history gave it, from 1.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymFaceSplitRow {
    /// The piece.
    pub(crate) face: QymLabel,
    /// The face it was cut from.
    pub(crate) split_of: QymLabel,
    /// Its place among the pieces.
    pub(crate) index: u32,
}
layout!(QymFaceSplitRow, size 72, align 8, face @ 0, split_of @ 32, index @ 64);

/// A label that gave way when two faces merged.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymAbsorbedRow {
    /// The label that gave way.
    pub(crate) loser: QymLabel,
    /// The label of the merged face.
    pub(crate) winner: QymLabel,
}
layout!(QymAbsorbedRow, size 64, align 8, loser @ 0, winner @ 32);

/// What a `QymNamingFacts` holds, gathered in one walk of the shape, valid until it is freed.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymNamingFactsView {
    /// Where each labelled face lies.
    pub(crate) face_places: QymSlice<QymFacePlaceRow>,
    /// The faces on one surface.
    pub(crate) same_surfaces: QymSlice<QymSameSurfaceRow>,
    /// The faces of each labelled edge.
    pub(crate) edge_faces: QymSlice<QymEdgeFacesRow>,
    /// The faces at the ends of each labelled edge.
    pub(crate) end_faces: QymSlice<QymEndFaceRow>,
    /// Where each labelled edge stands.
    pub(crate) edge_middles: QymSlice<QymEdgeMiddleRow>,
    /// The edges with one face on both sides.
    pub(crate) edges_on_face: QymSlice<QymEdgeOnFaceRow>,
    /// The pieces of split faces.
    pub(crate) face_splits: QymSlice<QymFaceSplitRow>,
    /// The labels absorbed by merges.
    pub(crate) absorbed: QymSlice<QymAbsorbedRow>,
}
layout!(
    QymNamingFactsView, size 128, align 8, face_places @ 0, same_surfaces @ 16, edge_faces @ 32, end_faces @ 48,
    edge_middles @ 64, edges_on_face @ 80, face_splits @ 96, absorbed @ 112,
);

/// `qym_naming_piece_sides`: which side of each face beside it a piece of a split face lies on.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymPieceSidesAsk {
    /// The shape (input [`super::QymInput::Asked`]).
    pub(crate) shape: *const QymShape,
    /// The pieces.
    pub(crate) pieces: QymSlice<QymLabel>,
}
layout!(QymPieceSidesAsk, size 24, align 8, shape @ 0, pieces @ 8);

/// A row of `qym_naming_piece_sides`, taken at the middle of an edge between the two faces.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymPieceSideRow {
    /// The piece.
    pub(crate) piece: QymLabel,
    /// The face beside it.
    pub(crate) beside: QymLabel,
    /// The side of that face the piece lies on.
    pub(crate) side: Code<QymSide>,
}
layout!(QymPieceSideRow, size 72, align 8, piece @ 0, beside @ 32, side @ 64);

/// One label replaced by another.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymRelabel {
    /// The label it was.
    pub(crate) from: QymLabel,
    /// The label it becomes.
    pub(crate) to: QymLabel,
}
layout!(QymRelabel, size 64, align 8, from @ 0, to @ 32);

/// `qym_naming_relabel`: the labels of a shape the caller owns replaced in place, the split and absorbed records
/// cleared (they are told once).
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymRelabelAsk {
    /// The shape, owned by the caller and not yet landed (input [`super::QymInput::Source`]).
    pub(crate) shape: *mut QymShape,
    /// The face labels replaced.
    pub(crate) faces: QymSlice<QymRelabel>,
    /// The edge labels replaced.
    pub(crate) edges: QymSlice<QymRelabel>,
}
layout!(QymRelabelAsk, size 40, align 8, shape @ 0, faces @ 8, edges @ 24);

/// The answer of `qym_naming_relabel`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymRelabelOut {
    /// How many faces changed label.
    pub(crate) faces: u32,
    /// How many edges changed label.
    pub(crate) edges: u32,
}
layout!(QymRelabelOut, size 8, align 4, faces @ 0, edges @ 4);

/// The answer of `qym_naming_unshare_edges`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymUnshareOut {
    /// How many edges that wore a label another edge also wore got a Positional label of their own.
    pub(crate) given: u32,
}
layout!(QymUnshareOut, size 4, align 4, given @ 0);

/// The answer of the healing entries.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymHealOut {
    /// How many faces were changed or taken out.
    pub(crate) changed: u32,
}
layout!(QymHealOut, size 4, align 4, changed @ 0);

/// `qym_exchange_read`: a STEP file read from its bytes; an IGES file from the path of a file holding them.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymReadAsk {
    /// The format to read as.
    pub(crate) format: Code<QymFormat>,
    /// The bytes of the file.
    pub(crate) bytes: QymSlice<u8>,
    /// A file holding the same bytes, for a format OCCT reads only from a path (IGES); empty for STEP.
    pub(crate) path: QymStr,
}
layout!(QymReadAsk, size 40, align 8, format @ 0, bytes @ 8, path @ 24);

/// A colour a file gives one face of a solid it reads.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymReadFaceColourRow {
    /// The place of the face in the order of the solid's tessellation.
    pub(crate) face: u32,
    /// Its colour.
    pub(crate) colour: QymRgb,
}
layout!(QymReadFaceColourRow, size 8, align 4, face @ 0, colour @ 4);

/// One node of a tree read: [`qymcad_kernel_port::ImportNode`].
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymImportNodeRow {
    /// The name the file gives it, UTF-8 (IGES names read as UTF-8 or Windows-1251).
    pub(crate) name: QymOptStr,
    /// Its parent.
    pub(crate) parent: QymOptIndex,
    /// Where it stands in its parent.
    pub(crate) place: QymPlacement,
    /// The solid it carries, in `QymImportView::solids`.
    pub(crate) solid: QymOptIndex,
    /// Its colour.
    pub(crate) colour: QymOptRgb,
    /// The node of the first occurrence of the product it repeats.
    pub(crate) repeat_of: QymOptIndex,
    /// The first of its face colours in `QymImportView::face_colours`.
    pub(crate) face_colours_first: u32,
    /// How many face colours.
    pub(crate) face_colours_count: u32,
}
layout!(
    QymImportNodeRow, size 160, align 8, name @ 0, parent @ 24, place @ 32, solid @ 128, colour @ 136, repeat_of @ 144,
    face_colours_first @ 152, face_colours_count @ 156,
);

/// What a `QymImport` holds, valid until it is freed. The solids are shapes the import owns, labelled Positional;
/// the caller reads them (blob, tessellation) and never frees them.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymImportView {
    /// The nodes, each naming its parent by place.
    pub(crate) nodes: QymSlice<QymImportNodeRow>,
    /// The face colours of every node, node after node.
    pub(crate) face_colours: QymSlice<QymReadFaceColourRow>,
    /// The solids.
    pub(crate) solids: QymSlice<*const QymShape>,
}
layout!(QymImportView, size 48, align 8, nodes @ 0, face_colours @ 16, solids @ 32);

/// A colour of one face of a body written out.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymWriteFaceColourRow {
    /// The face.
    pub(crate) face: QymName,
    /// Its colour.
    pub(crate) colour: QymRgb,
}
layout!(QymWriteFaceColourRow, size 16, align 8, face @ 0, colour @ 8);

/// One node of a tree written: [`qymcad_kernel_port::ExportNode`].
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymExportNodeRow {
    /// The name, written as given: the Rust side spells a STEP name past ASCII as ISO 10303-21 holds it.
    pub(crate) name: QymStr,
    /// Its parent.
    pub(crate) parent: QymOptIndex,
    /// Where it stands in its parent.
    pub(crate) place: QymPlacement,
    /// The body of a part (input [`super::QymInput::Asked`]).
    pub(crate) body: QymOptShape,
    /// The node whose product it repeats.
    pub(crate) same_as: QymOptIndex,
    /// Its colour.
    pub(crate) colour: QymOptRgb,
    /// The first of its face colours in `QymWriteAsk::face_colours`.
    pub(crate) face_colours_first: u32,
    /// How many face colours.
    pub(crate) face_colours_count: u32,
}
layout!(
    QymExportNodeRow, size 160, align 8, name @ 0, parent @ 16, place @ 24, body @ 120, same_as @ 136, colour @ 144,
    face_colours_first @ 152, face_colours_count @ 156,
);

/// `qym_exchange_write`: a tree written as the bytes of a file. STEP keeps the tree (products, occurrences, names,
/// colours); IGES writes every part at its place in the world.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymWriteAsk {
    /// The format.
    pub(crate) format: Code<QymFormat>,
    /// The unit the file is written in.
    pub(crate) unit: Code<QymLengthUnit>,
    /// The nodes, each naming its parent by place.
    pub(crate) nodes: QymSlice<QymExportNodeRow>,
    /// The face colours of every node, node after node.
    pub(crate) face_colours: QymSlice<QymWriteFaceColourRow>,
}
layout!(QymWriteAsk, size 40, align 8, format @ 0, unit @ 4, nodes @ 8, face_colours @ 24);

/// A record a [`QymRows`] can hold, by the kind the C++ side tags its rows with.
pub(crate) trait QymRow: Copy {
    /// The kind of rows of this record.
    const KIND: QymRowKind;
}

impl QymRow for u8 {
    const KIND: QymRowKind = QymRowKind::Byte;
}

impl QymRow for QymPoint3 {
    const KIND: QymRowKind = QymRowKind::Point;
}

impl QymRow for QymLabel {
    const KIND: QymRowKind = QymRowKind::Label;
}

impl QymRow for QymName {
    const KIND: QymRowKind = QymRowKind::Name;
}

impl QymRow for QymSolidRow {
    const KIND: QymRowKind = QymRowKind::Solid;
}

impl QymRow for QymFaceRow {
    const KIND: QymRowKind = QymRowKind::Face;
}

impl QymRow for QymPieceSideRow {
    const KIND: QymRowKind = QymRowKind::PieceSide;
}

/// A tessellation the C++ side holds: read through `qym_mesh_view`, freed by `qym_mesh_free`.
#[repr(C)]
pub(crate) struct QymMesh {
    /// No size: the record is the C++ side's.
    _opaque: [u8; 0],
    /// Not `Send`, not `Sync`.
    _owned_there: PhantomData<*mut u8>,
}

/// An edge listing the C++ side holds: read through `qym_edges_view`, freed by `qym_edges_free`.
#[repr(C)]
pub(crate) struct QymEdges {
    /// No size: the record is the C++ side's.
    _opaque: [u8; 0],
    /// Not `Send`, not `Sync`.
    _owned_there: PhantomData<*mut u8>,
}

/// The naming facts of a shape the C++ side holds: read through `qym_naming_facts_view`, freed by
/// `qym_naming_facts_free`.
#[repr(C)]
pub(crate) struct QymNamingFacts {
    /// No size: the record is the C++ side's.
    _opaque: [u8; 0],
    /// Not `Send`, not `Sync`.
    _owned_there: PhantomData<*mut u8>,
}

/// An exact file read, its tree and its solids, held by the C++ side: read through `qym_import_view`, freed by
/// `qym_import_free` (which frees its solids too).
#[repr(C)]
pub(crate) struct QymImport {
    /// No size: the record is the C++ side's.
    _opaque: [u8; 0],
    /// Not `Send`, not `Sync`.
    _owned_there: PhantomData<*mut u8>,
}
