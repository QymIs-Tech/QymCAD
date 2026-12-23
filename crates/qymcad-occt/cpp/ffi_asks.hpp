#pragma once
// THE REQUESTS OF THE BUILDING ENTRIES, C++ side: the twins of `src/ffi/profile.rs` and `src/ffi/asks.rs`. Every
// request is read only; a shape pointer in it is checked before use and a null one refused with `BodyNotHeld` naming
// the input its field documents (in parentheses below). What each entry labels its faces with is in the role table of
// `ffi.hpp`.

#include "ffi_records.hpp"

// --- tools from profiles and numbers (build.cpp) ---------------------------------------------------------------------

enum class QymToolEndsTag : uint32_t { Kept = 1, OneSidedCut = 2 };
struct QymOneSidedCut {
    const QymShape* against;  ///< The body the tool cuts (Source).
};
/// What becomes of the ends of a prism tool.
struct QymToolEnds {
    QymToolEndsTag tag;
    union {
        QymOneSidedCut one_sided_cut;
    };
};
QYM_LAYOUT(QymToolEnds, 16, 8);

/// A fixed span along the normal: from `start` (signed) for `length` (above zero).
struct QymSpanReach {
    double start;
    double length;
    QymToolEnds ends;
};
QYM_LAYOUT(QymSpanReach, 32, 8);
QYM_AT(QymSpanReach, ends, 16);

/// Through the whole of `against` (Source), the way given.
struct QymThroughAllReach {
    QymWay way;
    const QymShape* against;
};
QYM_LAYOUT(QymThroughAllReach, 16, 8);
QYM_AT(QymThroughAllReach, against, 8);

/// From `start` up to `face` of `body` (Source); a face not ahead is refused with `FaceNotAhead`.
struct QymUpToFaceReach {
    double start;
    const QymShape* body;
    /// The faces, one or more of the body: each region ends on the one its run meets.
    QymSlice<QymName> faces;
    QymUpToWay way;
    QymCrossing crossing;
};
QYM_LAYOUT(QymUpToFaceReach, 40, 8);
QYM_AT(QymUpToFaceReach, body, 8);
QYM_AT(QymUpToFaceReach, faces, 16);
QYM_AT(QymUpToFaceReach, way, 32);
QYM_AT(QymUpToFaceReach, crossing, 36);

/// From `start` up to `plane`, laid as a face wide enough for any profile.
struct QymUpToPlaneReach {
    double start;
    QymPlane plane;
    QymUpToWay way;
};
QYM_LAYOUT(QymUpToPlaneReach, 64, 8);
QYM_AT(QymUpToPlaneReach, plane, 8);
QYM_AT(QymUpToPlaneReach, way, 56);

enum class QymPrismReachTag : uint32_t { Span = 1, ThroughAll = 2, UpToFace = 3, UpToPlane = 4 };
/// How far a prism tool reaches, resolved here against the body it works on.
struct QymPrismReach {
    QymPrismReachTag tag;
    union {
        QymSpanReach span;
        QymThroughAllReach through_all;
        QymUpToFaceReach up_to_face;
        QymUpToPlaneReach up_to_plane;
    };
};
QYM_LAYOUT(QymPrismReach, 72, 8);

/// `qym_build_prism`.
struct QymPrismAsk {
    QymProfiles profiles;
    QymPrismReach reach;
};
QYM_LAYOUT(QymPrismAsk, 160, 8);
QYM_AT(QymPrismAsk, reach, 88);

/// `qym_build_revolve`: `angle` above zero and at most a whole turn.
struct QymRevolveAsk {
    QymProfiles profiles;
    QymAxis axis;
    double angle;
    QymWay way;
};
QYM_LAYOUT(QymRevolveAsk, 152, 8);
QYM_AT(QymRevolveAsk, axis, 88);
QYM_AT(QymRevolveAsk, angle, 136);
QYM_AT(QymRevolveAsk, way, 144);

/// A path of named edges of `body` (PathBody), end to end.
struct QymEdgesPath {
    const QymShape* body;
    QymSlice<QymName> edges;
};
QYM_LAYOUT(QymEdgesPath, 24, 8);
QYM_AT(QymEdgesPath, edges, 8);

enum class QymSweepPathTag : uint32_t { Sketch = 1, Edges = 2 };
/// The path of a sweep: the outer loop of a sketch wire, or edges of a held body.
struct QymSweepPath {
    QymSweepPathTag tag;
    union {
        QymPlacedWire sketch;
        QymEdgesPath edges;
    };
};
QYM_LAYOUT(QymSweepPath, 120, 8);

/// `qym_build_sweep`.
struct QymSweepAsk {
    QymProfiles profiles;
    QymSweepPath path;
};
QYM_LAYOUT(QymSweepAsk, 208, 8);
QYM_AT(QymSweepAsk, path, 88);

/// `qym_build_loft`: two sections or more, through the sections alone or along a path (`path` null for none).
struct QymLoftAsk {
    QymSlice<QymPlacedWire> sections;
    QymLoftWalls walls;
    QymLoftResult result;
    const QymSweepPath* path;
};
QYM_LAYOUT(QymLoftAsk, 32, 8);
QYM_AT(QymLoftAsk, walls, 16);
QYM_AT(QymLoftAsk, result, 20);
QYM_AT(QymLoftAsk, path, 24);

struct QymBlockSize {
    double x;
    double y;
    double z;
};
struct QymCylinderSize {
    double radius;
    double height;
};
struct QymSphereSize {
    double radius;
};
struct QymConeSize {
    double bottom;
    double top;
    double height;
};
struct QymTorusSize {
    double ring;
    double tube;
};
enum class QymPrimitiveTag : uint32_t { Block = 1, Cylinder = 2, Sphere = 3, Cone = 4, Torus = 5 };
/// A primitive in its own frame: base on z = 0, axis along +Z.
struct QymPrimitiveShape {
    QymPrimitiveTag tag;
    union {
        QymBlockSize block;
        QymCylinderSize cylinder;
        QymSphereSize sphere;
        QymConeSize cone;
        QymTorusSize torus;
    };
};
QYM_LAYOUT(QymPrimitiveShape, 32, 8);

/// `qym_build_primitive`.
struct QymPrimitiveAsk {
    QymPrimitiveShape shape;
    QymPlacement placement;
};
QYM_LAYOUT(QymPrimitiveAsk, 128, 8);
QYM_AT(QymPrimitiveAsk, placement, 32);

struct QymBlindDepth {
    double depth;
};
enum class QymHoleDepthTag : uint32_t { Blind = 1, ThroughAll = 2 };
/// How deep a hole goes.
struct QymHoleDepth {
    QymHoleDepthTag tag;
    union {
        QymBlindDepth blind;
    };
};
QYM_LAYOUT(QymHoleDepth, 16, 8);

struct QymRecessSize {
    double diameter;
    double depth;
};
enum class QymRecessTag : uint32_t { Plain = 1, Counterbore = 2, Countersink = 3 };
/// The step at the top of a hole.
struct QymRecess {
    QymRecessTag tag;
    union {
        QymRecessSize counterbore;
        QymRecessSize countersink;
    };
};
QYM_LAYOUT(QymRecess, 24, 8);

/// What drills a hole.
struct QymHoleTool {
    double diameter;
    QymHoleDepth depth;
    QymRecess recess;
};
QYM_LAYOUT(QymHoleTool, 48, 8);
QYM_AT(QymHoleTool, depth, 8);
QYM_AT(QymHoleTool, recess, 24);

/// `qym_build_hole_tool`: `against` (Source); one frame per site, the drill against `x cross y`.
struct QymHoleAsk {
    const QymShape* against;
    QymHoleTool tool;
    QymSlice<QymFrame3> sites;
};
QYM_LAYOUT(QymHoleAsk, 72, 8);
QYM_AT(QymHoleAsk, tool, 8);
QYM_AT(QymHoleAsk, sites, 56);

// --- whole shapes (boolean.cpp) --------------------------------------------------------------------------------------

/// `qym_build_boolean`: `base` (Source), `tool` (Tool).
struct QymBooleanAsk {
    const QymShape* base;
    const QymShape* tool;
    QymJoining joining;
};
QYM_LAYOUT(QymBooleanAsk, 24, 8);
QYM_AT(QymBooleanAsk, joining, 16);

/// `qym_build_pattern`: `source` (Source); the identity first, two or more placements; the copies united with the
/// source or alone side by side.
struct QymPatternAsk {
    const QymShape* source;
    QymSlice<QymPlacement> copies;
    QymPatternJoins joins;
};
QYM_LAYOUT(QymPatternAsk, 32, 8);
QYM_AT(QymPatternAsk, copies, 8);
QYM_AT(QymPatternAsk, joins, 24);

/// `qym_build_gather`: held bodies (Source), one or more, set side by side.
struct QymGatherAsk {
    QymSlice<const QymShape*> bodies;
};
QYM_LAYOUT(QymGatherAsk, 16, 8);

/// `qym_build_mirror`: `source` (Source).
struct QymMirrorAsk {
    const QymShape* source;
    QymPlane plane;
    QymMirrorKeeps keeps;
    QymImageNames image;
};
QYM_LAYOUT(QymMirrorAsk, 64, 8);
QYM_AT(QymMirrorAsk, plane, 8);
QYM_AT(QymMirrorAsk, keeps, 56);
QYM_AT(QymMirrorAsk, image, 60);

/// `qym_build_move`: `source` (Source), its labels kept (`Source`) or turned into those of copy `instance` of a
/// pattern (`Instance`, from 1), as `qym_build_pattern` labels that copy: a pattern of features laid a copy at a
/// time.
struct QymMoveAsk {
    const QymShape* source;
    QymPlacement by;
    QymImageNames image;
    uint32_t instance;
};
QYM_LAYOUT(QymMoveAsk, 112, 8);
QYM_AT(QymMoveAsk, by, 8);
QYM_AT(QymMoveAsk, image, 104);
QYM_AT(QymMoveAsk, instance, 108);

/// `qym_build_scale`: `source` (Source), about the origin.
struct QymScaleAsk {
    const QymShape* source;
    double factor;
};
QYM_LAYOUT(QymScaleAsk, 16, 8);
QYM_AT(QymScaleAsk, factor, 8);

/// A shape and a plane: the split entries (Source) and the plane questions (Asked).
struct QymPlaneAsk {
    const QymShape* shape;
    QymPlane plane;
};
QYM_LAYOUT(QymPlaneAsk, 56, 8);
QYM_AT(QymPlaneAsk, plane, 8);

/// `qym_build_take_solid`: `source` (Source).
struct QymTakeSolidAsk {
    const QymShape* source;
    uint32_t solid;
};
QYM_LAYOUT(QymTakeSolidAsk, 16, 8);
QYM_AT(QymTakeSolidAsk, solid, 8);

// --- blends (blend.cpp, blend_limit.cpp) -----------------------------------------------------------------------------

/// A radius at a vertex of a variable fillet.
struct QymRadiusAt {
    QymPoint3 at;
    double radius;
};
QYM_LAYOUT(QymRadiusAt, 32, 8);
QYM_AT(QymRadiusAt, radius, 24);

/// A radius at a point along an edge: the edge, the end the share is counted from, the share of its length, strictly
/// between 0 and 1, and the radius there.
struct QymRadiusAlong {
    QymName edge;
    QymPoint3 from;
    QymPoint3 toward;
    double share;
    double radius;
};
QYM_LAYOUT(QymRadiusAlong, 72, 8);
QYM_AT(QymRadiusAlong, from, 8);
QYM_AT(QymRadiusAlong, toward, 32);
QYM_AT(QymRadiusAlong, share, 56);
QYM_AT(QymRadiusAlong, radius, 64);

/// Radii of a variable fillet: `fallback` at ends not listed; a point matches a vertex within `within`; the radii at
/// points along the edges, carried between those given by `transition`.
struct QymVertexRadii {
    double fallback;
    QymSlice<QymRadiusAt> at;
    double within;
    QymSlice<QymRadiusAlong> along;
    QymRadiusTransition transition;
};
QYM_LAYOUT(QymVertexRadii, 56, 8);
QYM_AT(QymVertexRadii, at, 8);
QYM_AT(QymVertexRadii, within, 24);
QYM_AT(QymVertexRadii, along, 32);
QYM_AT(QymVertexRadii, transition, 48);

/// The radius of one edge given a radius of its own, by the edge's name.
struct QymEdgeRadiusRow {
    QymName edge;
    double radius;
};
QYM_LAYOUT(QymEdgeRadiusRow, 16, 8);
QYM_AT(QymEdgeRadiusRow, radius, 8);

/// The span of one edge of a partial fillet given a span of its own, by the edge's name.
struct QymEdgeSpanRow {
    QymName edge;
    double start;
    double end;
};
QYM_LAYOUT(QymEdgeSpanRow, 24, 8);
QYM_AT(QymEdgeSpanRow, start, 8);
QYM_AT(QymEdgeSpanRow, end, 16);

/// Radii per edge: `fallback` for an edge not listed.
struct QymEdgeRadii {
    double fallback;
    QymSlice<QymEdgeRadiusRow> at;
};
QYM_LAYOUT(QymEdgeRadii, 24, 8);
QYM_AT(QymEdgeRadii, at, 8);

struct QymPickedFace {
    QymName face;
};
enum class QymReferenceFaceTag : uint32_t {
    FirstSide = 1,
    SecondSide = 2,
    Face = 3,
    FirstByWalk = 4,
    SecondByWalk = 5,
};
/// The face of an edge an asymmetric chamfer or fillet measures its first leg on.
struct QymReferenceFace {
    QymReferenceFaceTag tag;
    union {
        QymPickedFace face;
    };
};
QYM_LAYOUT(QymReferenceFace, 16, 8);

/// A leg on each face: `first` on the reference face (a chamfer of two distances, a fillet of two legs).
struct QymTwoLegs {
    double first;
    double second;
    QymReferenceFace from;
};
QYM_LAYOUT(QymTwoLegs, 32, 8);
QYM_AT(QymTwoLegs, from, 16);

/// A chord turned about its middle: `tilt` radians, positive lengthening the leg on the face `from` names.
struct QymTiltedChord {
    double width;
    double tilt;
    QymReferenceFace from;
};
QYM_LAYOUT(QymTiltedChord, 32, 8);
QYM_AT(QymTiltedChord, from, 16);

struct QymConstantRadius {
    double radius;
};
struct QymChordWidth {
    double width;
};
struct QymRunOut {
    double radius;
    double over;
};
enum class QymFilletRadiusTag : uint32_t {
    Constant = 1,
    Varied = 2,
    Chord = 3,
    RunOut = 4,
    PerEdge = 5,
    TwoLegs = 6,
    TiltedChord = 7,
};
/// The radius of a fillet.
struct QymFilletRadius {
    QymFilletRadiusTag tag;
    union {
        QymConstantRadius constant;
        QymVertexRadii varied;
        QymChordWidth chord;
        QymRunOut run_out;
        QymEdgeRadii per_edge;
        QymTwoLegs two_legs;
        QymTiltedChord tilted_chord;
    };
};
QYM_LAYOUT(QymFilletRadius, 64, 8);

/// `qym_build_fillet`: `source` (Source).
struct QymFilletAsk {
    const QymShape* source;
    QymSlice<QymName> edges;
    QymFilletRadius radius;
    QymChainReach chain;
    QymFilletSection section;  ///< the curve across the fillet
    double setback;  ///< how far from a corner of three or more each rounding stops; 0: as they meet there
    double rho;  ///< the shoulder of a conic section, in (0, 1); read only for `Conic`
    QymOverflow overflow;  ///< what it does where its contact runs off its face
    QymPartial partial;  ///< how much of each edge it rounds
    double part_start;  ///< where the span of each edge starts, a share of its length; read only for `Span`
    double part_end;  ///< where it ends, a share of its length from its start, after `part_start`; read only for `Span`
    QymSlice<QymEdgeSpanRow> own_spans;  ///< the edges given a span of their own; read only for `Span`
    /// the edges whose first leg lies on the other face of their pair; read only for `TwoLegs`
    QymSlice<QymName> turned;
};
QYM_LAYOUT(QymFilletAsk, 168, 8);
QYM_AT(QymFilletAsk, edges, 8);
QYM_AT(QymFilletAsk, radius, 24);
QYM_AT(QymFilletAsk, chain, 88);
QYM_AT(QymFilletAsk, section, 92);
QYM_AT(QymFilletAsk, setback, 96);
QYM_AT(QymFilletAsk, rho, 104);
QYM_AT(QymFilletAsk, overflow, 112);
QYM_AT(QymFilletAsk, partial, 116);
QYM_AT(QymFilletAsk, part_start, 120);
QYM_AT(QymFilletAsk, part_end, 128);
QYM_AT(QymFilletAsk, own_spans, 136);
QYM_AT(QymFilletAsk, turned, 152);

/// A leg on the reference face and the angle of the bevel from it.
struct QymLegAndAngle {
    double leg;
    double angle;
    QymReferenceFace from;
};
QYM_LAYOUT(QymLegAndAngle, 32, 8);
QYM_AT(QymLegAndAngle, from, 16);

struct QymEqualLeg {
    double leg;
};
enum class QymChamferSizeTag : uint32_t { Equal = 1, TwoLegs = 2, LegAndAngle = 3 };
/// The size of a chamfer.
struct QymChamferSize {
    QymChamferSizeTag tag;
    union {
        QymEqualLeg equal;
        QymTwoLegs two_legs;
        QymLegAndAngle leg_and_angle;
    };
};
QYM_LAYOUT(QymChamferSize, 40, 8);

/// `qym_build_chamfer`: `source` (Source).
/// A size of a chamfer given one edge by its name.
struct QymEdgeChamferRow {
    QymName edge;
    QymChamferSize size;
};
QYM_LAYOUT(QymEdgeChamferRow, 48, 8);
QYM_AT(QymEdgeChamferRow, size, 8);

struct QymChamferAsk {
    const QymShape* source;
    QymSlice<QymName> edges;
    QymChamferSize size;
    QymChainReach chain;
    double setback;  ///< how far from a corner of three each bevel stops, a smooth patch between; 0: the flat corner
    QymSlice<QymEdgeChamferRow> own;  ///< the edges given a size of their own; every other edge takes `size`
    QymSlice<QymName> turned;  ///< the edges whose first leg lies on the other face of their pair than the side names
    QymOverflow overflow;  ///< what it does where its contact runs off its face
    QymPartial partial;  ///< how much of each edge it bevels
    double part_start;  ///< where the span of each edge starts, a share of its length; read only for `Span`
    double part_end;  ///< where it ends, a share of its length from its start, after `part_start`; read only for `Span`
    QymSlice<QymEdgeSpanRow> own_spans;  ///< the edges given a span of their own; read only for `Span`
};
QYM_LAYOUT(QymChamferAsk, 152, 8);
QYM_AT(QymChamferAsk, size, 24);
QYM_AT(QymChamferAsk, chain, 64);
QYM_AT(QymChamferAsk, setback, 72);
QYM_AT(QymChamferAsk, own, 80);
QYM_AT(QymChamferAsk, turned, 96);
QYM_AT(QymChamferAsk, overflow, 112);
QYM_AT(QymChamferAsk, partial, 116);
QYM_AT(QymChamferAsk, part_start, 120);
QYM_AT(QymChamferAsk, part_end, 128);
QYM_AT(QymChamferAsk, own_spans, 136);

enum class QymBlendLimitTag : uint32_t { Fillet = 1, Chamfer = 2, LegAndAngle = 3 };
/// The blend a limiting construction builds.
struct QymBlendLimit {
    QymBlendLimitTag tag;
    union {
        QymConstantRadius fillet;
        QymTwoLegs chamfer;
        QymLegAndAngle leg_and_angle;
    };
};
QYM_LAYOUT(QymBlendLimit, 40, 8);

/// `qym_build_blend_limit`: `source` (Source).
struct QymBlendLimitAsk {
    const QymShape* source;
    QymSlice<QymName> edges;
    QymBlendLimit blend;
    QymChainReach chain;
    QymBlendCorners corners;
    QymSlice<QymName> turned;  ///< the edges of a bevel whose first leg lies on the other face of their pair
    QymSlice<QymEdgeChamferRow> own;  ///< the edges of a bevel given a size of their own; every other takes `blend`
};
QYM_LAYOUT(QymBlendLimitAsk, 104, 8);
QYM_AT(QymBlendLimitAsk, blend, 24);
QYM_AT(QymBlendLimitAsk, chain, 64);
QYM_AT(QymBlendLimitAsk, corners, 68);
QYM_AT(QymBlendLimitAsk, turned, 72);
QYM_AT(QymBlendLimitAsk, own, 88);

/// One edge rounded alone at one radius, for `qym_fillet_alone`.
struct QymAloneTry {
    QymName edge;
    double radius;
};
QYM_LAYOUT(QymAloneTry, 16, 8);
QYM_AT(QymAloneTry, radius, 8);

/// `qym_fillet_alone`: `source` (Source); `took` has one place a try.
struct QymAloneAsk {
    const QymShape* source;
    QymSlice<QymAloneTry> tries;
    QymChainReach chain;
    QymFilletSection section;  ///< the curve across each rounding tried
    double rho;  ///< the shoulder of a conic section, in (0, 1); read only for `Conic`
    QymOverflow overflow;  ///< what each rounding tried does where its contact runs off its face
};
QYM_LAYOUT(QymAloneAsk, 48, 8);
QYM_AT(QymAloneAsk, tries, 8);
QYM_AT(QymAloneAsk, chain, 24);
QYM_AT(QymAloneAsk, section, 28);
QYM_AT(QymAloneAsk, rho, 32);
QYM_AT(QymAloneAsk, overflow, 40);

// --- walls of a thickness (shell.cpp) --------------------------------------------------------------------------------

/// `qym_build_shell`: `source` (Source).
struct QymShellAsk {
    const QymShape* source;
    double thickness;
    QymShellSide side;
    QymSlice<QymName> open;
    QymChainReach chain;  ///< whether the faces opened take along the roundings tangent to their rims
};
QYM_LAYOUT(QymShellAsk, 48, 8);
QYM_AT(QymShellAsk, thickness, 8);
QYM_AT(QymShellAsk, side, 16);
QYM_AT(QymShellAsk, open, 24);
QYM_AT(QymShellAsk, chain, 40);

/// What a shell built tells beside its body: how many inner edges a rounding thicker than the wall asked rounded r - t
/// stay sharp, their rounding not built.
struct QymShellNotes {
    uint32_t inner_sharp;
};
QYM_LAYOUT(QymShellNotes, 4, 4);
QYM_AT(QymShellNotes, inner_sharp, 0);

struct QymJoinInto {
    const QymShape* body;  ///< The body the plate joins (Join).
};
enum class QymPlateJoinTag : uint32_t { Apart = 1, Into = 2 };
/// Where a thickened plate goes.
struct QymPlateJoin {
    QymPlateJoinTag tag;
    union {
        QymJoinInto into;
    };
};
QYM_LAYOUT(QymPlateJoin, 16, 8);

/// `qym_build_thicken`: `source` (Source); `thickness` signed, positive along the face's normal.
struct QymThickenAsk {
    const QymShape* source;
    QymName face;
    double thickness;
    QymPlateJoin join;
};
QYM_LAYOUT(QymThickenAsk, 40, 8);
QYM_AT(QymThickenAsk, face, 8);
QYM_AT(QymThickenAsk, thickness, 16);
QYM_AT(QymThickenAsk, join, 24);

/// `qym_build_offset_faces`: `source` (Source); `distance` signed.
struct QymOffsetAsk {
    const QymShape* source;
    QymSlice<QymName> faces;
    double distance;
};
QYM_LAYOUT(QymOffsetAsk, 32, 8);
QYM_AT(QymOffsetAsk, distance, 24);

// --- the face layer (faces.cpp) --------------------------------------------------------------------------------------

/// `qym_build_draft`: `source` (Source).
struct QymDraftAsk {
    const QymShape* source;
    QymSlice<QymName> faces;
    double angle;
    QymVec3 pull;
    QymPlane neutral;
};
QYM_LAYOUT(QymDraftAsk, 104, 8);
QYM_AT(QymDraftAsk, angle, 24);
QYM_AT(QymDraftAsk, pull, 32);
QYM_AT(QymDraftAsk, neutral, 56);

/// `qym_build_push_face`: `source` (Source); `distance` not zero, positive adds material.
struct QymPushAsk {
    const QymShape* source;
    QymName face;
    double distance;
};
QYM_LAYOUT(QymPushAsk, 24, 8);
QYM_AT(QymPushAsk, distance, 16);

/// `qym_build_remove_faces`, `qym_build_copy_faces`: `source` (Source).
struct QymFaceSetAsk {
    const QymShape* source;
    QymSlice<QymName> faces;
};
QYM_LAYOUT(QymFaceSetAsk, 24, 8);

/// `qym_build_trim`: `source` (Source), `tool` (Tool).
struct QymTrimAsk {
    const QymShape* source;
    const QymShape* tool;
    QymPoint3 keep;
};
QYM_LAYOUT(QymTrimAsk, 40, 8);
QYM_AT(QymTrimAsk, keep, 16);

/// `qym_build_patch`: `source` (Source).
struct QymPatchAsk {
    const QymShape* source;
    QymSlice<QymName> edges;
    QymContinuity continuity;
};
QYM_LAYOUT(QymPatchAsk, 32, 8);
QYM_AT(QymPatchAsk, continuity, 24);

/// `qym_build_replace_faces`: `source` (Source), `surface` (Surface); sewn within the context's `weld`.
struct QymReplaceAsk {
    const QymShape* source;
    QymSlice<QymName> faces;
    const QymShape* surface;
};
QYM_LAYOUT(QymReplaceAsk, 32, 8);
QYM_AT(QymReplaceAsk, surface, 24);

/// `qym_build_stitch`: two sheets or more (Sheet).
struct QymStitchAsk {
    QymSlice<const QymShape*> sheets;
    double gap;
};
QYM_LAYOUT(QymStitchAsk, 24, 8);
QYM_AT(QymStitchAsk, gap, 16);

// --- the helix (helical.cpp) -----------------------------------------------------------------------------------------

/// How the helix rises.
struct QymHelixPitch {
    double lead;
    uint32_t starts;
    QymHand hand;
};
QYM_LAYOUT(QymHelixPitch, 16, 8);
QYM_AT(QymHelixPitch, starts, 8);
QYM_AT(QymHelixPitch, hand, 12);

/// How far it runs and eases in and out.
struct QymHelixRun {
    double length;
    double lead_in;
    double lead_out;
};
QYM_LAYOUT(QymHelixRun, 24, 8);

/// `qym_build_helical`: `source` (Source); the profile in the plane of the axis, X along it, Y outward.
struct QymHelicalAsk {
    const QymShape* source;
    QymAxis axis;
    double radius;
    QymWire profile;
    QymHelixPitch pitch;
    QymHelixRun run;
    QymHelixKind kind;
    double crest_relief;
};
QYM_LAYOUT(QymHelicalAsk, 160, 8);
QYM_AT(QymHelicalAsk, axis, 8);
QYM_AT(QymHelicalAsk, radius, 56);
QYM_AT(QymHelicalAsk, profile, 64);
QYM_AT(QymHelicalAsk, pitch, 104);
QYM_AT(QymHelicalAsk, run, 120);
QYM_AT(QymHelicalAsk, kind, 144);
QYM_AT(QymHelicalAsk, crest_relief, 152);

// --- triangles, healing, blob (mesh.cpp, heal.cpp, blob.cpp) ---------------------------------------------------------

/// `qym_build_from_mesh`.
struct QymFromMeshAsk {
    QymSlice<QymPoint3> vertices;
    QymSlice<QymTriangle> triangles;
};
QYM_LAYOUT(QymFromMeshAsk, 32, 8);
QYM_AT(QymFromMeshAsk, triangles, 16);

/// `qym_mesh_tessellate`: `shape` (Asked); `deflection`, `angle` and `fallback` (rad) above zero. A face left without
/// triangles at an angle finer than `fallback` is tried at `fallback` as well. `held` says what becomes of the triangles
/// the shape holds already.
struct QymTessellateAsk {
    const QymShape* shape;
    double deflection;
    double angle;
    double fallback;
    QymTrianglesHeld held;
};
QYM_LAYOUT(QymTessellateAsk, 40, 8);
QYM_AT(QymTessellateAsk, deflection, 8);
QYM_AT(QymTessellateAsk, angle, 16);
QYM_AT(QymTessellateAsk, fallback, 24);
QYM_AT(QymTessellateAsk, held, 32);

/// `qym_mesh_strays`: `shape` (Asked), tessellated before; `within` above zero: a point farther from the surface point
/// at its own parameters than this is measured to the nearest one.
struct QymStraysAsk {
    const QymShape* shape;
    double within;
};
QYM_LAYOUT(QymStraysAsk, 16, 8);
QYM_AT(QymStraysAsk, within, 8);

/// `qym_heal_drop_slivers`: `shape` (Source) owned by the caller and not landed, changed in place.
struct QymSliverAsk {
    QymShape* shape;
    double width;
};
QYM_LAYOUT(QymSliverAsk, 16, 8);
QYM_AT(QymSliverAsk, width, 8);

/// `qym_blob_read`.
struct QymBytesAsk {
    QymSlice<uint8_t> bytes;
};
QYM_LAYOUT(QymBytesAsk, 16, 8);

