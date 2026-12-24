#pragma once
// THE RECORDS OF THE BRIDGE, C++ side: the twins of `src/ffi/base.rs`, `src/ffi/profile.rs`, `src/ffi/asks.rs` and
// `src/ffi/recognised.rs`, field for field. Every record carries `static_assert`s of its size, alignment and field
// offsets with the numbers the Rust side checks with `layout!`, so a record changed on one side only does not build.
//
// A Rust `#[repr(C, u32)]` request enum is a tag and an anonymous union here: `tag` says which member is read. Units:
// lengths millimetres, angles radians, volumes mm^3. The bridge is laid out for 64-bit targets only.

#include <atomic>
#include <cstddef>
#include <cstdint>

#include "ffi_codes.hpp"

#define QYM_LAYOUT(T, size, align) \
    static_assert(sizeof(T) == (size) && alignof(T) == (align), #T " differs from its Rust twin")
#define QYM_AT(T, field, offset) \
    static_assert(offsetof(T, field) == (offset), #T "::" #field " differs from its Rust twin")

static_assert(sizeof(void*) == 8 && sizeof(size_t) == 8, "the bridge is laid out for 64-bit targets only");

/// A shape the C++ side holds; defined in `common.hpp`, opaque to Rust.
struct QymShape;
/// A list of fixed-size rows an entry hands out; defined in `common.hpp`, opaque to Rust.
struct QymRows;

// --- geometry --------------------------------------------------------------------------------------------------------

/// A point in space.
struct QymPoint3 {
    double x;
    double y;
    double z;
};
QYM_LAYOUT(QymPoint3, 24, 8);

/// A direction or a displacement; a direction needed as a unit is refused when not longer than `gp::Resolution()`.
struct QymVec3 {
    double x;
    double y;
    double z;
};
QYM_LAYOUT(QymVec3, 24, 8);

/// A right-handed frame; its third axis is `x cross y`.
struct QymFrame3 {
    QymPoint3 origin;
    QymVec3 x;
    QymVec3 y;
};
QYM_LAYOUT(QymFrame3, 72, 8);
QYM_AT(QymFrame3, x, 24);
QYM_AT(QymFrame3, y, 48);

/// An infinite plane.
struct QymPlane {
    QymPoint3 origin;
    QymVec3 normal;
};
QYM_LAYOUT(QymPlane, 48, 8);
QYM_AT(QymPlane, normal, 24);

/// An infinite line with a direction.
struct QymAxis {
    QymPoint3 origin;
    QymVec3 direction;
};
QYM_LAYOUT(QymAxis, 48, 8);
QYM_AT(QymAxis, direction, 24);

/// A rigid placement: `p -> x_axis * p.x + y_axis * p.y + z_axis * p.z + shift`; as a `gp_Trsf` the axes are the
/// first three columns and the shift the fourth (`qym_trsf` in `common.hpp`).
struct QymPlacement {
    QymVec3 x_axis;
    QymVec3 y_axis;
    QymVec3 z_axis;
    QymVec3 shift;
};
QYM_LAYOUT(QymPlacement, 96, 8);
QYM_AT(QymPlacement, y_axis, 24);
QYM_AT(QymPlacement, z_axis, 48);
QYM_AT(QymPlacement, shift, 72);

/// A colour in the standard RGB space, one byte a channel.
struct QymRgb {
    uint8_t r;
    uint8_t g;
    uint8_t b;
};
QYM_LAYOUT(QymRgb, 3, 1);

/// One triangle: three vertex places in winding order, counter-clockwise seen from outside.
struct QymTriangle {
    uint32_t corners[3];
};
QYM_LAYOUT(QymTriangle, 12, 4);

// --- lists, text, names, labels, options -----------------------------------------------------------------------------

/// A list borrowed for one call (Rust -> C++) or held by a result object until it is freed (C++ -> Rust). A list of
/// one or more items never has a null `ptr`: an entry refuses one with `KernelFault` and never writes one.
template <class T>
struct QymSlice {
    const T* ptr;
    size_t len;
};
QYM_LAYOUT(QymSlice<uint8_t>, 16, 8);
QYM_AT(QymSlice<uint8_t>, len, 8);

/// Text as length-prefixed UTF-8; no terminating zero is written or read.
struct QymStr {
    const char* ptr;
    size_t len;
};
QYM_LAYOUT(QymStr, 16, 8);
QYM_AT(QymStr, len, 8);

/// A name of the document: the bits of a `NameId`.
struct QymName {
    uint64_t bits;
};
QYM_LAYOUT(QymName, 8, 8);

/// What a face or an edge of a held shape is called (see `src/ffi/base.rs` and the role table in `ffi.hpp`). Build
/// one with the helpers of `common.hpp` (`qym_positional`, `qym_role`, `qym_role_after`, `qym_role_wire`,
/// `qym_named`), which zero the fields a kind does not read.
struct QymLabel {
    QymLabelKind kind;
    QymFaceRole role;
    uint32_t index;
    uint32_t piece;
    QymLabelSource source;
    QymName name;
};
QYM_LAYOUT(QymLabel, 32, 8);
QYM_AT(QymLabel, role, 4);
QYM_AT(QymLabel, index, 8);
QYM_AT(QymLabel, piece, 12);
QYM_AT(QymLabel, source, 16);
QYM_AT(QymLabel, name, 24);

/// A place in a list that may hold none.
struct QymOptIndex {
    QymHas state;
    uint32_t index;
};
QYM_LAYOUT(QymOptIndex, 8, 4);
QYM_AT(QymOptIndex, index, 4);

/// A colour that may be absent.
struct QymOptRgb {
    QymHas state;
    QymRgb rgb;
};
QYM_LAYOUT(QymOptRgb, 8, 4);
QYM_AT(QymOptRgb, rgb, 4);

/// Text that may be absent.
struct QymOptStr {
    QymHas state;
    QymStr text;
};
QYM_LAYOUT(QymOptStr, 24, 8);
QYM_AT(QymOptStr, text, 8);

/// A direction that may be absent.
struct QymOptVec3 {
    QymHas state;
    QymVec3 value;
};
QYM_LAYOUT(QymOptVec3, 32, 8);
QYM_AT(QymOptVec3, value, 8);

/// A shape that may be absent; not null when present.
struct QymOptShape {
    QymHas state;
    const QymShape* shape;
};
QYM_LAYOUT(QymOptShape, 16, 8);
QYM_AT(QymOptShape, shape, 8);

// --- the call: context and status ------------------------------------------------------------------------------------

/// The tolerances of sameness, handed in from `qymcad_math::tol`: the bridge owns none of its own.
struct QymTolerances {
    double same_point;    ///< `tol::SAME_POINT`: two points this close are one.
    double profile_weld;  ///< `tol::PROFILE_WELD`: profile edge ends this close are joined.
    double weld;          ///< `tol::WELD`: the gap a sewing of faces closes.
    double rough_volume;  ///< `tol::ROUGH_VOLUME`: the share a volume read to a percent may stand off.
    double held;          ///< `tol::HELD`: the largest tolerance a result may hold.
    double parallel;      ///< `tol::PARALLEL`, radians: two directions within this angle are parallel.
    double tangent;       ///< `tol::TANGENT`, radians: two normals within this angle are one way.
};
QYM_LAYOUT(QymTolerances, 56, 8);
QYM_AT(QymTolerances, profile_weld, 8);
QYM_AT(QymTolerances, weld, 16);
QYM_AT(QymTolerances, rough_volume, 24);
QYM_AT(QymTolerances, held, 32);
QYM_AT(QymTolerances, parallel, 40);
QYM_AT(QymTolerances, tangent, 48);

/// Whether the person asked the work of a call to stop: `asked(data)` answers, from any thread of the pool; no hook
/// (`asked` null) where nobody can stop the call.
struct QymStopHook {
    uint8_t (*asked)(const void* data);
    const void* data;
};
QYM_LAYOUT(QymStopHook, 16, 8);
QYM_AT(QymStopHook, data, 8);

/// The work a call did the caller counts: the bodies copied whole before a work that may write into them, from any
/// thread of the pool.
struct QymWorkTally {
    std::atomic<uint64_t> copies;
    std::atomic<uint64_t> blend_pairs;   ///< pairs of stripes a blend looked at
    std::atomic<uint64_t> blend_curves;  ///< curves of faces a blend hatched
    std::atomic<uint64_t> blend_faces;   ///< faces whose bounds or classifier a blend made
    std::atomic<uint64_t> faces_meshed;  ///< faces the display mesh laid anew
    std::atomic<uint64_t> faces_integrated;  ///< faces integrated over for a rough volume or told a crack or none
};
QYM_LAYOUT(QymWorkTally, 48, 8);

/// What every working entry is called with: how its booleans run, the tolerances it compares by, whether to stop, and
/// where its work is counted (none where nobody counts it).
struct QymContext {
    QymParallel parallel;
    QymTolerances tolerances;
    QymStopHook stop;
    QymWorkTally* tally;
};
QYM_LAYOUT(QymContext, 88, 8);
QYM_AT(QymContext, tolerances, 8);
QYM_AT(QymContext, stop, 64);
QYM_AT(QymContext, tally, 80);

/// The bytes of text a status holds, so the detail record is 1024 bytes in all.
constexpr size_t QYM_DETAIL_TEXT = 1020;

/// Developer detail in the kernel's own words (`"where: what"`), written into the record so a `catch` allocates
/// nothing; cut at the last whole UTF-8 character that fits (`qym_write_detail` in `common.hpp`).
struct QymDetail {
    uint32_t len;
    char text[QYM_DETAIL_TEXT];
};
QYM_LAYOUT(QymDetail, 1024, 4);
QYM_AT(QymDetail, text, 4);

// The payloads of the reasons, one record per shape of payload (the doc of each is on its Rust twin).
struct QymInputFacts { QymInput input; };
struct QymSizeFacts { QymSizeName size; };
struct QymNamedFacts { QymNamed what; };
struct QymLostFacts { uint32_t missing; uint32_t held; };
struct QymPathLostFacts { uint32_t missing; };
struct QymFilletTooBigFacts { double radius; uint32_t smooth_skipped; };
struct QymRadiusFacts { double radius; };
struct QymLegFacts { double leg; };
struct QymScopeFacts { QymEdgeScope scope; QymBlendCame came; };
QYM_LAYOUT(QymScopeFacts, 8, 4);
QYM_AT(QymScopeFacts, came, 4);
struct QymBeyondFacts { double beyond; };
struct QymCeilingFacts { double tolerance; double ceiling; };
struct QymVolumeFacts { double before; double after; };
struct QymOverRoundFacts { double thickness; double round; };
struct QymShellsFacts { uint32_t shells; };
struct QymShellStageFacts { QymShellStage stage; QymOffsetCause cause; };
QYM_LAYOUT(QymShellStageFacts, 8, 4);
QYM_AT(QymShellStageFacts, cause, 4);
struct QymPushStageFacts { QymPushStage stage; };
struct QymHelixStageFacts { QymHelixStage stage; };
struct QymRecogniseStageFacts { QymRecogniseStage stage; };
struct QymAngleFacts { double angle; };
struct QymPieceCountFacts { uint32_t asked; uint32_t got; };
struct QymSolidMissingFacts { uint32_t solid; uint32_t solids; };
struct QymFreeFacts { uint32_t free; };
struct QymBoundaryFacts { uint32_t found; uint32_t asked; };
struct QymStartsFacts { uint32_t starts; uint32_t limit; };
struct QymRecessFacts { double recess; double hole; };
struct QymSizeAgainstFacts { double asked; double against; };
struct QymWireVersionFacts { uint32_t got; };
struct QymSectionsFacts { uint32_t given; };
struct QymSectionFacts { uint32_t section; uint32_t of; };
struct QymPathFaultFacts { QymPathFault fault; };
struct QymFaceFacts { QymName face; };
struct QymAngleOpenFacts { double angle; double most; };
QYM_LAYOUT(QymLostFacts, 8, 4);
QYM_LAYOUT(QymFaceFacts, 8, 8);
QYM_LAYOUT(QymAngleOpenFacts, 16, 8);
QYM_AT(QymAngleOpenFacts, most, 8);
QYM_LAYOUT(QymFilletTooBigFacts, 16, 8);
QYM_AT(QymFilletTooBigFacts, smooth_skipped, 8);
QYM_LAYOUT(QymVolumeFacts, 16, 8);
QYM_LAYOUT(QymRecessFacts, 16, 8);
QYM_LAYOUT(QymSizeAgainstFacts, 16, 8);
QYM_AT(QymSizeAgainstFacts, against, 8);

/// The facts of a status: the member named after its reason. Written only through the helpers of `common.hpp`, which
/// value-initialise the whole status first and assign the fields of one member one by one, so every byte is
/// initialised whichever member the Rust side reads.
union QymReasonFacts {
    QymInputFacts body_not_held;
    QymSizeFacts not_above_zero;
    QymNamedFacts nothing_named;
    QymLostFacts edges_not_found;
    QymLostFacts faces_not_found;
    QymPathLostFacts path_edges_lost;
    QymFilletTooBigFacts fillet_radius_too_big;
    QymRadiusFacts fillet_edges_one_by_one;
    QymLegFacts chamfer_too_big;
    QymScopeFacts blend_not_built;
    QymBeyondFacts blend_past_body;
    QymCeilingFacts tolerance_over_ceiling;
    QymFaceFacts chamfer_reference_apart;
    QymAngleOpenFacts chamfer_angle_open;
    QymVolumeFacts blend_volume_wrong;
    QymOverRoundFacts shell_thickness_over_round;
    QymShellsFacts shell_of_multi_shell_body;
    QymShellStageFacts shell_not_built;
    QymAngleFacts draft_failed;
    QymAngleFacts draft_face_cannot_tilt;
    QymPushStageFacts push_not_built;
    QymPieceCountFacts split_piece_count;
    QymSolidMissingFacts solid_missing;
    QymRadiusFacts offset_past_radius;
    QymFreeFacts surface_does_not_close;
    QymBoundaryFacts patch_boundary_open;
    QymHelixStageFacts helix_not_built;
    QymStartsFacts too_many_starts;
    QymRecessFacts recess_not_wider;
    QymWireVersionFacts wire_version;
    QymSectionsFacts loft_needs_two_sections;
    QymSectionFacts section_not_closed;
    QymPathFaultFacts path_broken;
    QymVolumeFacts nothing_removed;
    QymVolumeFacts nothing_added;
    QymRecogniseStageFacts mesh_not_recognised;
    QymSizeAgainstFacts hole_wider_than_face;
    QymSizeAgainstFacts auger_outer_not_above_shaft;
    QymSizeAgainstFacts thread_not_of_face;
};
QYM_LAYOUT(QymReasonFacts, 16, 8);

/// What every entry returns: `Ok` and every output written, or the reason, its facts and the kernel's words and no
/// output written. Made only by the helpers of `common.hpp`.
struct QymStatus {
    QymReason reason;
    QymReasonFacts facts;
    QymDetail detail;
};
QYM_LAYOUT(QymStatus, 1048, 8);
QYM_AT(QymStatus, facts, 8);
QYM_AT(QymStatus, detail, 24);

/// A row list as Rust reads it: the kind and size of its rows (checked against the record Rust expects) and the rows.
struct QymRowsView {
    QymRowKind kind;
    size_t row_size;
    size_t count;
    const void* data;
};
QYM_LAYOUT(QymRowsView, 32, 8);
QYM_AT(QymRowsView, row_size, 8);
QYM_AT(QymRowsView, count, 16);
QYM_AT(QymRowsView, data, 24);

/// What the process is set up with, once.
struct QymProcessInit {
    uint32_t pool_threads;
};
QYM_LAYOUT(QymProcessInit, 4, 4);

/// The version of OCCT the bridge was built against.
struct QymVersionOut {
    uint32_t major;
    uint32_t minor;
    uint32_t maintenance;
};
QYM_LAYOUT(QymVersionOut, 12, 4);

// --- the profile wire: the fixed records of `qymcad-curve2::wire`, version 1 -----------------------------------------

/// A point of a wire record, 2D in the frame of its plane.
struct QymWirePoint {
    double x;
    double y;
};
QYM_LAYOUT(QymWirePoint, 16, 8);

/// A straight edge.
struct QymSegmentRecord {
    QymWirePoint from;
    QymWirePoint to;
};
QYM_LAYOUT(QymSegmentRecord, 32, 8);

/// Which way an arc runs about its centre (`qymcad-curve2`'s own numbers).
enum class QymWireTurn : uint32_t { CounterClockwise = 1, Clockwise = 2 };

/// A circular arc by its ends and centre.
struct QymArcRecord {
    QymWirePoint from;
    QymWirePoint to;
    QymWirePoint centre;
    QymWireTurn turn;
};
QYM_LAYOUT(QymArcRecord, 56, 8);
QYM_AT(QymArcRecord, centre, 32);
QYM_AT(QymArcRecord, turn, 48);

/// A whole circle.
struct QymCircleRecord {
    QymWirePoint centre;
    double radius;
};
QYM_LAYOUT(QymCircleRecord, 24, 8);

/// An ellipse or an arc of one: semi-axes as displacements, eccentric angles, the sweep signed (`2 pi`: whole).
struct QymOvalRecord {
    QymWirePoint centre;
    QymWirePoint major;
    QymWirePoint minor;
    double start;
    double sweep;
};
QYM_LAYOUT(QymOvalRecord, 64, 8);
QYM_AT(QymOvalRecord, start, 48);
QYM_AT(QymOvalRecord, sweep, 56);

/// A clamped cubic B-spline: `knots.len == poles.len + 4`.
struct QymSplineRecord {
    QymSlice<QymWirePoint> poles;
    QymSlice<double> knots;
    QymClosure closure;
};
QYM_LAYOUT(QymSplineRecord, 40, 8);
QYM_AT(QymSplineRecord, knots, 16);
QYM_AT(QymSplineRecord, closure, 32);

enum class QymEdgeShapeTag : uint32_t { Segment = 1, Arc = 2, Circle = 3, Oval = 4, Spline = 5 };
/// The shape of one wire edge.
struct QymEdgeShape {
    QymEdgeShapeTag tag;
    union {
        QymSegmentRecord segment;
        QymArcRecord arc;
        QymCircleRecord circle;
        QymOvalRecord oval;
        QymSplineRecord spline;
    };
};
QYM_LAYOUT(QymEdgeShape, 72, 8);

/// What the face an edge sweeps is called (`qymcad-curve2`'s own numbers: 0 positional, 1 named).
enum class QymEdgeRoleTag : uint32_t { Positional = 0, Named = 1 };
struct QymEdgeRoleNamed {
    uint32_t face;  ///< The place of the edge's source in the recipe: the `index` of the Role label of its face.
};
struct QymEdgeRole {
    QymEdgeRoleTag tag;
    union {
        QymEdgeRoleNamed named;
    };
};
QYM_LAYOUT(QymEdgeRole, 8, 4);

/// One edge of a wire loop.
struct QymWireEdge {
    QymEdgeShape shape;
    QymEdgeRole role;
};
QYM_LAYOUT(QymWireEdge, 80, 8);
QYM_AT(QymWireEdge, role, 72);

/// One loop, edges in running order.
struct QymWireLoop {
    QymSlice<QymWireEdge> edges;
};
QYM_LAYOUT(QymWireLoop, 16, 8);

/// The version of the wire records read (`qymcad_curve2::wire::WIRE_VERSION`); another is refused with `WireVersion`.
constexpr uint32_t QYM_WIRE_VERSION = 1;

/// A plane profile: the outer loop and the holes, in 2D coordinates of its plane.
struct QymWire {
    uint32_t version;
    QymWireLoop outer;
    QymSlice<QymWireLoop> holes;
};
QYM_LAYOUT(QymWire, 40, 8);
QYM_AT(QymWire, outer, 8);
QYM_AT(QymWire, holes, 24);

/// A wire on its plane.
struct QymPlacedWire {
    QymFrame3 plane;
    QymWire wire;
};
QYM_LAYOUT(QymPlacedWire, 112, 8);
QYM_AT(QymPlacedWire, wire, 72);

/// The regions of a profile operation on one plane; region `k` labels its caps with `index = k`.
struct QymProfiles {
    QymFrame3 plane;
    QymSlice<QymWire> regions;
};
QYM_LAYOUT(QymProfiles, 88, 8);
QYM_AT(QymProfiles, regions, 72);
