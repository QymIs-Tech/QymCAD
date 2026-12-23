#pragma once
// THE REQUESTS AND ANSWERS OF THE ASKING, TESSELLATING, NAMING AND EXCHANGING ENTRIES, C++ side: the twins of
// `src/ffi/answers.rs`. An answer is written only when the entry returns `Ok`; every optional value carries its
// `QymHas` state and is written `Absent` with a zeroed value rather than left as it was.

#include "ffi_records.hpp"

/// A tessellation; defined in `mesh.cpp`.
struct QymMesh;
/// An edge listing; defined in `mesh.cpp`.
struct QymEdges;
/// The naming facts of a shape; defined in `naming.cpp`.
struct QymNamingFacts;
/// An exact file read; defined in `exchange.cpp`.
struct QymImport;

// --- questions (questions.cpp) ---------------------------------------------------------------------------------------

/// `qym_ask_kind`.
struct QymKindOut {
    QymBodyKind kind;
    uint32_t solids;
    uint32_t shells;
    uint32_t faces;
    uint32_t edges;
    uint32_t vertices;
    uint32_t free_edges;   ///< edges bounding one face only, seams not counted
    uint32_t degenerated;  ///< edges of no length at a pole or an apex, counted in `edges`
    uint32_t wires;        ///< the loops of the faces, each face's own: the faces and their inner loops
};
QYM_LAYOUT(QymKindOut, 36, 4);
QYM_AT(QymKindOut, faces, 12);
QYM_AT(QymKindOut, free_edges, 24);
QYM_AT(QymKindOut, degenerated, 28);
QYM_AT(QymKindOut, wires, 32);

/// `qym_blend_room`: what the faces beside one edge asked hold of a rounding, and the name of the face that holds the
/// least (bits 0 where it is not told: a face with no name, an edge measured at its stations).
struct QymRoomOut {
    QymRoomTag tag;
    double largest;
    QymName narrow;
};
QYM_LAYOUT(QymRoomOut, 24, 8);
QYM_AT(QymRoomOut, largest, 8);
QYM_AT(QymRoomOut, narrow, 16);

/// `qym_ask_tolerance`: the largest tolerance of the shape's vertices, edges and faces, mm.
struct QymToleranceOut {
    double largest;
};
QYM_LAYOUT(QymToleranceOut, 8, 8);

/// `qym_ask_volume`: `shape` (Asked).
struct QymVolumeAsk {
    const QymShape* shape;
    QymPrecision precision;
};
QYM_LAYOUT(QymVolumeAsk, 16, 8);
QYM_AT(QymVolumeAsk, precision, 8);

/// Zero for a sheet and an empty shape.
struct QymVolumeOut {
    double volume;
};
QYM_LAYOUT(QymVolumeOut, 8, 8);

/// `qym_ask_validity`.
struct QymValidityOut {
    QymValidity validity;
};
QYM_LAYOUT(QymValidityOut, 4, 4);

/// `qym_ask_marks`: what a shape holds of what was learnt of it. `validity` is read only when `checked` is Known.
struct QymMarksOut {
    QymMark checked;
    QymValidity validity;
    QymMark made_faces;
};
QYM_LAYOUT(QymMarksOut, 12, 4);
QYM_AT(QymMarksOut, validity, 4);
QYM_AT(QymMarksOut, made_faces, 8);

/// `qym_ask_bounds`: `shape` (Asked).
struct QymBoundsAsk {
    const QymShape* shape;
    QymBoxMethod method;
};
QYM_LAYOUT(QymBoundsAsk, 16, 8);

/// A box, or `Empty` with zeroed corners.
struct QymBoundsOut {
    QymBoxState state;
    QymPoint3 min;
    QymPoint3 max;
};
QYM_LAYOUT(QymBoundsOut, 56, 8);
QYM_AT(QymBoundsOut, min, 8);
QYM_AT(QymBoundsOut, max, 32);

/// `qym_ask_edge_curvature`: `shape` (Asked), the edge by its name, how many stations along it.
struct QymEdgeCurvatureAsk {
    const QymShape* shape;
    QymName edge;
    uint32_t stations;
};
QYM_LAYOUT(QymEdgeCurvatureAsk, 24, 8);
QYM_AT(QymEdgeCurvatureAsk, stations, 16);

/// A row of `qym_ask_edge_curvature` (`QymRowKind::Curvature`): a station of the edge, the direction across it in the
/// tangent plane of its first face, and the normal curvature of each face that way, signed to its outward normal.
struct QymCurvatureRow {
    QymPoint3 at;
    QymVec3 across;
    QymLabel first_face;
    double first;
    QymLabel second_face;
    double second;
};
QYM_LAYOUT(QymCurvatureRow, 128, 8);
QYM_AT(QymCurvatureRow, across, 24);
QYM_AT(QymCurvatureRow, first_face, 48);
QYM_AT(QymCurvatureRow, first, 80);
QYM_AT(QymCurvatureRow, second_face, 88);
QYM_AT(QymCurvatureRow, second, 120);

/// `qym_ask_blend_ribbon`: `shape` (Asked), the edge by its name, the radius of the rounding asked of it, how many
/// stations along it.
struct QymBlendRibbonAsk {
    const QymShape* shape;
    QymName edge;
    double radius;
    uint32_t stations;
};
QYM_LAYOUT(QymBlendRibbonAsk, 32, 8);
QYM_AT(QymBlendRibbonAsk, edge, 8);
QYM_AT(QymBlendRibbonAsk, radius, 16);
QYM_AT(QymBlendRibbonAsk, stations, 24);

/// A row of `qym_ask_blend_ribbon` (`QymRowKind::Ribbon`): a station of the edge, the centre of the ball of the radius
/// rolling along it there, and the points it touches the first and the second face at.
struct QymRibbonRow {
    QymPoint3 at;
    QymPoint3 centre;
    QymPoint3 first;
    QymPoint3 second;
};
QYM_LAYOUT(QymRibbonRow, 96, 8);
QYM_AT(QymRibbonRow, centre, 24);
QYM_AT(QymRibbonRow, first, 48);
QYM_AT(QymRibbonRow, second, 72);

/// A row of `qym_ask_chamfer_legs` (`QymRowKind::LegFace`): an edge of an asymmetric chamfer, the middle of it, the
/// direction from there into the face its first leg lies on, the direction of the edge there, and the label of that
/// face.
struct QymLegRow {
    QymPoint3 at;
    QymVec3 into;
    QymVec3 along;
    QymName edge;
    QymLabel face;
};
QYM_LAYOUT(QymLegRow, 112, 8);
QYM_AT(QymLegRow, into, 24);
QYM_AT(QymLegRow, along, 48);
QYM_AT(QymLegRow, edge, 72);
QYM_AT(QymLegRow, face, 80);

/// A row of `qym_ask_solids` (`QymRowKind::Solid`).
struct QymSolidRow {
    QymPoint3 centre;
    double volume;
    /// Its face of the least name; a label of no kind where no face of it is named.
    QymLabel mark;
};
QYM_LAYOUT(QymSolidRow, 64, 8);
QYM_AT(QymSolidRow, volume, 24);
QYM_AT(QymSolidRow, mark, 32);

/// The axis of a round face.
struct QymFaceAxisOut {
    QymRoundness state;
    QymAxis axis;
};
QYM_LAYOUT(QymFaceAxisOut, 56, 8);
QYM_AT(QymFaceAxisOut, axis, 8);

/// A row of `qym_ask_faces` (`QymRowKind::Face`).
struct QymFaceRow {
    QymLabel face;
    QymSurfaceKind kind;
    QymPoint3 at;
    QymVec3 normal;
    QymVec3 surface_normal;
    QymFaceAxisOut axis;
};
QYM_LAYOUT(QymFaceRow, 168, 8);
QYM_AT(QymFaceRow, kind, 32);
QYM_AT(QymFaceRow, at, 40);
QYM_AT(QymFaceRow, normal, 64);
QYM_AT(QymFaceRow, surface_normal, 88);
QYM_AT(QymFaceRow, axis, 112);

/// `qym_ask_face_axis`, `qym_ask_face_edges`: `shape` (Asked); a face it does not carry is `FacesNotFound`.
struct QymFaceAsk {
    const QymShape* shape;
    QymName face;
};
QYM_LAYOUT(QymFaceAsk, 16, 8);

/// `qym_ask_blend_chain`: `shape` (Asked); the edges a blend of `edges` reaching as `chain` asks takes, one row a
/// label.
struct QymBlendChainAsk {
    const QymShape* shape;
    QymSlice<QymName> edges;
    QymChainReach chain;
};
QYM_LAYOUT(QymBlendChainAsk, 32, 8);
QYM_AT(QymBlendChainAsk, edges, 8);
QYM_AT(QymBlendChainAsk, chain, 24);

/// `qym_ask_full_round`: `shape` (Asked), the edges of the face a full round replaces.
struct QymFullRoundAsk {
    const QymShape* shape;
    QymSlice<QymName> edges;
};
QYM_LAYOUT(QymFullRoundAsk, 24, 8);
QYM_AT(QymFullRoundAsk, edges, 8);

/// The answer of `qym_ask_full_round`: the radius inscribed in the face and its two sides, and the two edges the face
/// shares with them.
struct QymFullRoundOut {
    double radius;
    QymName first;
    QymName second;
};
QYM_LAYOUT(QymFullRoundOut, 24, 8);
QYM_AT(QymFullRoundOut, first, 8);
QYM_AT(QymFullRoundOut, second, 16);


/// A shape (Asked) placed in an assembly.
struct QymPlacedShape {
    const QymShape* shape;
    QymPlacement place;
};
QYM_LAYOUT(QymPlacedShape, 104, 8);
QYM_AT(QymPlacedShape, place, 8);

/// `qym_ask_interference`.
struct QymClashAsk {
    QymPlacedShape first;
    QymPlacedShape second;
};
QYM_LAYOUT(QymClashAsk, 208, 8);
QYM_AT(QymClashAsk, second, 104);

/// The shared volume, or `Unmeasured`: "could not measure" is not "clear of each other".
struct QymInterferenceOut {
    QymMeasure state;
    double volume;
};
QYM_LAYOUT(QymInterferenceOut, 16, 8);
QYM_AT(QymInterferenceOut, volume, 8);

/// `qym_ask_names_held`: `shape` (Asked).
struct QymNamesAsk {
    const QymShape* shape;
    QymElement element;
    QymSlice<QymName> names;
};
QYM_LAYOUT(QymNamesAsk, 32, 8);
QYM_AT(QymNamesAsk, element, 8);
QYM_AT(QymNamesAsk, names, 16);

/// How many elements of the kind asked carry a `Named` label.
struct QymNamesHeldOut {
    uint32_t held;
};
QYM_LAYOUT(QymNamesHeldOut, 4, 4);

/// `qym_blend_kept_in`: `source` (Source), `made` (Asked), `reach` mm.
struct QymBlendKeptAsk {
    const QymShape* source;
    const QymShape* made;
    double reach;
};
QYM_LAYOUT(QymBlendKeptAsk, 24, 8);
QYM_AT(QymBlendKeptAsk, reach, 16);

/// `qym_ask_shares`: every one (Asked).
struct QymSharesAsk {
    QymSlice<const QymShape*> shapes;
};
QYM_LAYOUT(QymSharesAsk, 16, 8);

// --- tessellation and edges (mesh.cpp) -------------------------------------------------------------------------------

/// A face of a tessellation: a run of `count` triangles from `first`, in the order of the shape's unique faces.
struct QymMeshFace {
    QymLabel label;
    uint32_t first;
    uint32_t count;
};
QYM_LAYOUT(QymMeshFace, 40, 8);
QYM_AT(QymMeshFace, first, 32);
QYM_AT(QymMeshFace, count, 36);

/// What a `QymMesh` holds: one normal per vertex (zero where it has none), triangles wound outward.
struct QymMeshView {
    QymSlice<QymPoint3> vertices;
    QymSlice<QymVec3> normals;
    QymSlice<QymTriangle> triangles;
    QymSlice<QymMeshFace> faces;
    uint32_t faces_unmeshed;
};
QYM_LAYOUT(QymMeshView, 72, 8);
QYM_AT(QymMeshView, faces, 48);
QYM_AT(QymMeshView, faces_unmeshed, 64);

/// The circle of an edge, read only when `shape` is `Circular`.
struct QymEdgeCircle {
    QymCurveShape shape;
    QymPoint3 centre;
    QymVec3 axis;
    double radius;
};
QYM_LAYOUT(QymEdgeCircle, 64, 8);
QYM_AT(QymEdgeCircle, centre, 8);
QYM_AT(QymEdgeCircle, axis, 32);
QYM_AT(QymEdgeCircle, radius, 56);

/// One edge of `qym_edges_list`; its middle is the point at half its length.
struct QymEdgeRow {
    QymLabel label;
    QymPoint3 start;
    QymPoint3 end;
    QymPoint3 middle;
    QymVec3 tangent;
    QymEdgeCircle circle;
    QymOptVec3 face_normal;
    QymJunction junction;
    QymOptIndex start_vertex;
    QymOptIndex end_vertex;
    uint32_t points_first;
    uint32_t points_count;
    /// The faces on its two sides as the shape holds them now, each its label; a seam has its one face first, and a
    /// side with no face, or a face with no label, is zeroed (a label of no kind).
    QymLabel first_face;
    QymLabel second_face;
};
QYM_LAYOUT(QymEdgeRow, 320, 8);
QYM_AT(QymEdgeRow, start, 32);
QYM_AT(QymEdgeRow, end, 56);
QYM_AT(QymEdgeRow, middle, 80);
QYM_AT(QymEdgeRow, tangent, 104);
QYM_AT(QymEdgeRow, circle, 128);
QYM_AT(QymEdgeRow, face_normal, 192);
QYM_AT(QymEdgeRow, junction, 224);
QYM_AT(QymEdgeRow, start_vertex, 228);
QYM_AT(QymEdgeRow, end_vertex, 236);
QYM_AT(QymEdgeRow, points_first, 244);
QYM_AT(QymEdgeRow, points_count, 248);
QYM_AT(QymEdgeRow, first_face, 256);
QYM_AT(QymEdgeRow, second_face, 288);

/// What a `QymEdges` holds.
struct QymEdgesView {
    QymSlice<QymEdgeRow> edges;
    QymSlice<QymPoint3> points;
    QymSlice<QymPoint3> vertices;
};
QYM_LAYOUT(QymEdgesView, 48, 8);

// --- naming (naming.cpp) ---------------------------------------------------------------------------------------------

struct QymFacePlaceRow {
    QymLabel face;
    QymPoint3 at;
    QymVec3 normal;
};
QYM_LAYOUT(QymFacePlaceRow, 80, 8);
QYM_AT(QymFacePlaceRow, at, 32);
QYM_AT(QymFacePlaceRow, normal, 56);

struct QymSameSurfaceRow {
    QymLabel face;
    QymLabel first;
};
QYM_LAYOUT(QymSameSurfaceRow, 64, 8);

struct QymEdgeFacesRow {
    QymLabel edge;
    QymLabel first;
    QymLabel second;
};
QYM_LAYOUT(QymEdgeFacesRow, 96, 8);
QYM_AT(QymEdgeFacesRow, second, 64);

struct QymEndFaceRow {
    QymLabel edge;
    QymLabel face;
};
QYM_LAYOUT(QymEndFaceRow, 64, 8);

struct QymEdgeMiddleRow {
    QymLabel edge;
    QymPoint3 at;
};
QYM_LAYOUT(QymEdgeMiddleRow, 56, 8);

struct QymEdgeOnFaceRow {
    QymLabel edge;
    QymOnFace kind;
    uint32_t along;
    uint32_t across;
};
QYM_LAYOUT(QymEdgeOnFaceRow, 48, 8);
QYM_AT(QymEdgeOnFaceRow, kind, 32);
QYM_AT(QymEdgeOnFaceRow, along, 36);
QYM_AT(QymEdgeOnFaceRow, across, 40);

struct QymFaceSplitRow {
    QymLabel face;
    QymLabel split_of;
    uint32_t index;
};
QYM_LAYOUT(QymFaceSplitRow, 72, 8);
QYM_AT(QymFaceSplitRow, index, 64);

struct QymAbsorbedRow {
    QymLabel loser;
    QymLabel winner;
};
QYM_LAYOUT(QymAbsorbedRow, 64, 8);

/// What a `QymNamingFacts` holds, gathered in one walk of the shape.
struct QymNamingFactsView {
    QymSlice<QymFacePlaceRow> face_places;
    QymSlice<QymSameSurfaceRow> same_surfaces;
    QymSlice<QymEdgeFacesRow> edge_faces;
    QymSlice<QymEndFaceRow> end_faces;
    QymSlice<QymEdgeMiddleRow> edge_middles;
    QymSlice<QymEdgeOnFaceRow> edges_on_face;
    QymSlice<QymFaceSplitRow> face_splits;
    QymSlice<QymAbsorbedRow> absorbed;
};
QYM_LAYOUT(QymNamingFactsView, 128, 8);
QYM_AT(QymNamingFactsView, absorbed, 112);

/// `qym_naming_piece_sides`: `shape` (Asked).
struct QymPieceSidesAsk {
    const QymShape* shape;
    QymSlice<QymLabel> pieces;
};
QYM_LAYOUT(QymPieceSidesAsk, 24, 8);

/// A row of `qym_naming_piece_sides` (`QymRowKind::PieceSide`).
struct QymPieceSideRow {
    QymLabel piece;
    QymLabel beside;
    QymSide side;
};
QYM_LAYOUT(QymPieceSideRow, 72, 8);
QYM_AT(QymPieceSideRow, side, 64);

/// One label replaced by another.
struct QymRelabel {
    QymLabel from;
    QymLabel to;
};
QYM_LAYOUT(QymRelabel, 64, 8);

/// `qym_naming_relabel`: `shape` (Source) owned by the caller and not landed, changed in place.
struct QymRelabelAsk {
    QymShape* shape;
    QymSlice<QymRelabel> faces;
    QymSlice<QymRelabel> edges;
};
QYM_LAYOUT(QymRelabelAsk, 40, 8);
QYM_AT(QymRelabelAsk, edges, 24);

struct QymRelabelOut {
    uint32_t faces;
    uint32_t edges;
};
QYM_LAYOUT(QymRelabelOut, 8, 4);

struct QymUnshareOut {
    uint32_t given;
};
QYM_LAYOUT(QymUnshareOut, 4, 4);

/// The answer of the healing entries: faces changed or taken out.
struct QymHealOut {
    uint32_t changed;
};
QYM_LAYOUT(QymHealOut, 4, 4);

// --- exchange (exchange.cpp) -----------------------------------------------------------------------------------------

/// `qym_exchange_read`: a STEP file as bytes; an IGES file from the path of a file holding them.
struct QymReadAsk {
    QymFormat format;
    QymSlice<uint8_t> bytes;
    /// A file holding the same bytes, for a format OCCT reads only from a path (IGES); empty for STEP.
    QymStr path;
};
QYM_LAYOUT(QymReadAsk, 40, 8);
QYM_AT(QymReadAsk, bytes, 8);
QYM_AT(QymReadAsk, path, 24);

/// A colour of one face of a read solid, by the place of the face in the order of its tessellation.
struct QymReadFaceColourRow {
    uint32_t face;
    QymRgb colour;
};
QYM_LAYOUT(QymReadFaceColourRow, 8, 4);
QYM_AT(QymReadFaceColourRow, colour, 4);

/// One node of a tree read.
struct QymImportNodeRow {
    QymOptStr name;
    QymOptIndex parent;
    QymPlacement place;
    QymOptIndex solid;
    QymOptRgb colour;
    QymOptIndex repeat_of;
    uint32_t face_colours_first;
    uint32_t face_colours_count;
};
QYM_LAYOUT(QymImportNodeRow, 160, 8);
QYM_AT(QymImportNodeRow, parent, 24);
QYM_AT(QymImportNodeRow, place, 32);
QYM_AT(QymImportNodeRow, solid, 128);
QYM_AT(QymImportNodeRow, colour, 136);
QYM_AT(QymImportNodeRow, repeat_of, 144);
QYM_AT(QymImportNodeRow, face_colours_first, 152);
QYM_AT(QymImportNodeRow, face_colours_count, 156);

/// One solid read: its blob (`qym_blob_write`), the box of its points and how many faces it has; the bytes are the
/// import's.
struct QymReadSolidRow {
    QymSlice<uint8_t> blob;
    QymBoundsOut box;
    uint64_t faces;
};
QYM_LAYOUT(QymReadSolidRow, 80, 8);
QYM_AT(QymReadSolidRow, box, 16);
QYM_AT(QymReadSolidRow, faces, 72);

/// What a `QymImport` holds.
struct QymImportView {
    QymSlice<QymImportNodeRow> nodes;
    QymSlice<QymReadFaceColourRow> face_colours;
    QymSlice<QymReadSolidRow> solids;
};
QYM_LAYOUT(QymImportView, 48, 8);

/// A colour of one face of a body written, by name.
struct QymWriteFaceColourRow {
    QymName face;
    QymRgb colour;
};
QYM_LAYOUT(QymWriteFaceColourRow, 16, 8);
QYM_AT(QymWriteFaceColourRow, colour, 8);

/// One node of a tree written; `body` (Asked) when present; `name` written as given.
struct QymExportNodeRow {
    QymStr name;
    QymOptIndex parent;
    QymPlacement place;
    QymOptShape body;
    QymOptIndex same_as;
    QymOptRgb colour;
    uint32_t face_colours_first;
    uint32_t face_colours_count;
};
QYM_LAYOUT(QymExportNodeRow, 160, 8);
QYM_AT(QymExportNodeRow, parent, 16);
QYM_AT(QymExportNodeRow, place, 24);
QYM_AT(QymExportNodeRow, body, 120);
QYM_AT(QymExportNodeRow, same_as, 136);
QYM_AT(QymExportNodeRow, colour, 144);
QYM_AT(QymExportNodeRow, face_colours_first, 152);

/// `qym_exchange_write`.
struct QymWriteAsk {
    QymFormat format;
    QymLengthUnit unit;
    QymSlice<QymExportNodeRow> nodes;
    QymSlice<QymWriteFaceColourRow> face_colours;
};
QYM_LAYOUT(QymWriteAsk, 40, 8);
QYM_AT(QymWriteAsk, unit, 4);
QYM_AT(QymWriteAsk, nodes, 8);
QYM_AT(QymWriteAsk, face_colours, 24);
