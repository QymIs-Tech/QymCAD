#pragma once
// THE CODES OF THE BRIDGE: every enum a record carries across the C ABI, with the numbers of `src/ffi/codes.rs` and
// `src/ffi/recognised.rs`, written from them. A code crosses as a `uint32_t`; Rust reads it through `Code<T>`, so an
// unknown number decodes to nothing rather than to an invalid enum. Every code starts at 1: a zeroed field is no
// value of any code, so a record left unfilled is told apart from a record filled with the first variant.
//
// The two layouts owned by `qymcad-curve2` keep their own numbers: `QymEdgeRoleTag` (0 positional, 1 named) and
// `QymWireTurn` (1 counter-clockwise, 2 clockwise), declared with the wire records in `ffi_records.hpp`.

#include <cstdint>

/// What a status says: `QymReason::Ok`, one code per `RefusalReason` variant in the order of the port's enum, and three
/// codes of the exchange entries that map to `ExchangeError`. The facts of a code with a payload are the member of
/// `QymReasonFacts` named after it.
enum class QymReason : uint32_t {
    Ok = 1,  ///< The entry did its work; its outputs are written.
    NeedsSourceBody = 2,  ///< `RefusalReason::NeedsSourceBody`.
    SourceUnused = 3,  ///< `RefusalReason::SourceUnused`.
    BodyNotHeld = 4,  ///< `RefusalReason::BodyNotHeld`.
    NeedsSolid = 5,  ///< `RefusalReason::NeedsSolid`.
    NotAboveZero = 6,  ///< `RefusalReason::NotAboveZero`.
    NothingNamed = 7,  ///< `RefusalReason::NothingNamed`.
    EdgesNotFound = 8,  ///< `RefusalReason::EdgesNotFound`.
    FacesNotFound = 9,  ///< `RefusalReason::FacesNotFound`.
    PathEdgesLost = 10,  ///< `RefusalReason::PathEdgesLost`.
    PathEdgesApart = 11,  ///< `RefusalReason::PathEdgesApart`.
    AllEdgesSmooth = 12,  ///< `RefusalReason::AllEdgesSmooth`.
    BodyHasNoEdges = 13,  ///< `RefusalReason::BodyHasNoEdges`.
    FilletRadiusTooBig = 14,  ///< `RefusalReason::FilletRadiusTooBig`.
    FilletEdgesOneByOne = 15,  ///< `RefusalReason::FilletEdgesOneByOne`.
    ChamferTooBig = 16,  ///< `RefusalReason::ChamferTooBig`.
    BlendNotBuilt = 18,  ///< `RefusalReason::BlendNotBuilt`.
    BlendSeamStuck = 19,  ///< `RefusalReason::BlendSeamStuck`.
    BlendPastBody = 20,  ///< `RefusalReason::BlendPastBody`.
    BlendVolumeWrong = 21,  ///< `RefusalReason::BlendVolumeWrong`.
    ShellThicknessOverRound = 22,  ///< `RefusalReason::ShellThicknessOverRound`.
    ShellOfMultiShellBody = 23,  ///< `RefusalReason::ShellOfMultiShellBody`.
    ShellNotBuilt = 24,  ///< `RefusalReason::ShellNotBuilt`.
    ThickenNotBuilt = 25,  ///< `RefusalReason::ThickenNotBuilt`.
    PlateNotJoined = 26,  ///< `RefusalReason::PlateNotJoined`.
    DraftFailed = 27,  ///< `RefusalReason::DraftFailed`.
    DraftFaceCannotTilt = 28,  ///< `RefusalReason::DraftFaceCannotTilt`.
    PushCurvedFace = 29,  ///< `RefusalReason::PushCurvedFace`.
    PushNotBuilt = 30,  ///< `RefusalReason::PushNotBuilt`.
    RemoveFacesNotClosed = 31,  ///< `RefusalReason::RemoveFacesNotClosed`.
    RemovedNoFace = 32,  ///< `RefusalReason::RemovedNoFace`.
    PlaneCrossesNoFace = 33,  ///< `RefusalReason::PlaneCrossesNoFace`.
    SplitPieceCount = 34,  ///< `RefusalReason::SplitPieceCount`.
    SolidMissing = 35,  ///< `RefusalReason::SolidMissing`.
    TrimDividesNothing = 36,  ///< `RefusalReason::TrimDividesNothing`.
    TrimKeepsNothing = 37,  ///< `RefusalReason::TrimKeepsNothing`.
    MirrorOfHollowBody = 38,  ///< `RefusalReason::MirrorOfHollowBody`.
    OffsetPastRadius = 39,  ///< `RefusalReason::OffsetPastRadius`.
    SurfaceDoesNotClose = 40,  ///< `RefusalReason::SurfaceDoesNotClose`.
    StitchNothingJoined = 41,  ///< `RefusalReason::StitchNothingJoined`.
    PatchBoundaryOpen = 42,  ///< `RefusalReason::PatchBoundaryOpen`.
    PatchNotBuilt = 43,  ///< `RefusalReason::PatchNotBuilt`.
    HelixProfilePastAxis = 44,  ///< `RefusalReason::HelixProfilePastAxis`.
    HelixTooShort = 45,  ///< `RefusalReason::HelixTooShort`.
    HelixNotBuilt = 46,  ///< `RefusalReason::HelixNotBuilt`.
    TooManyStarts = 47,  ///< `RefusalReason::TooManyStarts`.
    RecessNotWider = 48,  ///< `RefusalReason::RecessNotWider`.
    TorusThroughItself = 49,  ///< `RefusalReason::TorusThroughItself`.
    NoProfile = 50,  ///< `RefusalReason::NoProfile`.
    ProfileNotClosed = 51,  ///< `RefusalReason::ProfileNotClosed`.
    WireVersion = 52,  ///< `RefusalReason::WireVersion`.
    ProfileCrossesAxis = 53,  ///< `RefusalReason::ProfileCrossesAxis`.
    AxisAcrossProfilePlane = 54,  ///< `RefusalReason::AxisAcrossProfilePlane`.
    LoftNeedsTwoSections = 55,  ///< `RefusalReason::LoftNeedsTwoSections`.
    SectionNotClosed = 56,  ///< `RefusalReason::SectionNotClosed`.
    LoftNotBuilt = 57,  ///< `RefusalReason::LoftNotBuilt`.
    PathBroken = 58,  ///< `RefusalReason::PathBroken`.
    SweepNotBuilt = 59,  ///< `RefusalReason::SweepNotBuilt`.
    SweepProfileLost = 60,  ///< `RefusalReason::SweepProfileLost`.
    FaceNotAhead = 61,  ///< `RefusalReason::FaceNotAhead`.
    NothingRemoved = 62,  ///< `RefusalReason::NothingRemoved`.
    NothingAdded = 63,  ///< `RefusalReason::NothingAdded`.
    NothingInCommon = 64,  ///< `RefusalReason::NothingInCommon`.
    EmptyResult = 65,  ///< `RefusalReason::EmptyResult`.
    BrokenSolid = 66,  ///< `RefusalReason::BrokenSolid`.
    MeshNotSewn = 67,  ///< `RefusalReason::MeshNotSewn`.
    MeshNotRecognised = 68,  ///< `RefusalReason::MeshNotRecognised`.
    ShapeBytesUnreadable = 69,  ///< `RefusalReason::ShapeBytesUnreadable`.
    NotTessellated = 70,  ///< `RefusalReason::NotTessellated`.
    Stopped = 71,  ///< `RefusalReason::Stopped`.
    KernelFault = 72,  ///< `RefusalReason::KernelFault`.
    HoleWiderThanFace = 73,  ///< `RefusalReason::HoleWiderThanFace`.
    AugerOuterNotAboveShaft = 74,  ///< `RefusalReason::AugerOuterNotAboveShaft`.
    ThreadNotOfFace = 75,  ///< `RefusalReason::ThreadNotOfFace`.
    ToleranceOverCeiling = 76,  ///< `RefusalReason::ToleranceOverCeiling`.
    ChamferReferenceApart = 77,  ///< `RefusalReason::ChamferReferenceApart`.
    ChamferAngleOpen = 78,  ///< `RefusalReason::ChamferAngleOpen`.
    FilletChordTangent = 79,  ///< `RefusalReason::ChordFacesTangent`.
    FileNotReadable = 80,  ///< `ExchangeError::NotReadable`: the bytes are not a file of the format.
    FileNothingInside = 81,  ///< `ExchangeError::NothingInside`: the file was read and holds no shape.
    FileWriteFailed = 82,  ///< `ExchangeError::WriteFailed`: the writer failed.
    FilletRadiiAlongOneChain = 83,  ///< `RefusalReason::FilletRadiiAlongOneChain`.
    ChamferSizesAlongOneChain = 84,  ///< `RefusalReason::ChamferSizesAlongOneChain`.
    // 85 is retired: a stop inside a tangent chain is cut flat, whatever angle its faces meet at
    FullRoundNotFound = 86,  ///< `RefusalReason::FullRoundNotFound`.
    // 87 is retired: sections of different counts of holes are lofted, a hole without a pair closed to a point
    BodyTooLoose = 88,  ///< `RefusalReason::BodyTooLoose`.
    FilletChordTilt = 89,  ///< `RefusalReason::ChordTiltPastFaces`.
};

/// `InputBody`: which shape of a request was not there.
enum class QymInput : uint32_t {
    Source = 1,  ///< The body the operation works on.
    Tool = 2,  ///< The tool of a boolean or a trim.
    Surface = 3,  ///< The sheet that replaces faces.
    Sheet = 4,  ///< A sheet to stitch.
    Join = 5,  ///< The body a plate joins.
    PathBody = 6,  ///< The body whose edges a sweep runs along.
    Asked = 7,  ///< A body a question asks about.
};

/// `SizeName`.
enum class QymSizeName : uint32_t {
    Radius = 1,  ///< A radius of a fillet or a primitive.
    Leg = 2,  ///< A leg of a chamfer.
    Distance = 3,  ///< A distance.
    Thickness = 4,  ///< A thickness.
    Lead = 5,  ///< The lead of a helix.
    Length = 6,  ///< A length along an axis.
    SurfaceRadius = 7,  ///< The radius of the surface a helix is swept on.
    Depth = 8,  ///< A depth.
    Diameter = 9,  ///< A diameter.
    Height = 10,  ///< A height.
    Angle = 11,  ///< An angle.
    Starts = 12,  ///< A count of starts.
    Chord = 13,  ///< The chord of a rounding.
};

/// `Named`: what a request named none of.
enum class QymNamed : uint32_t {
    Edges = 1,  ///< Edges to blend.
    Faces = 2,  ///< Faces to act on.
    PathEdges = 3,  ///< Edges of a sweep path.
    BoundaryEdges = 4,  ///< Edges bounding a patch.
    Sites = 5,  ///< Sites of holes.
    Sheets = 6,  ///< Sheets to stitch.
    Copies = 7,  ///< Placements of a pattern beyond the first.
};

/// `EdgeScope`.
enum class QymEdgeScope : uint32_t {
    EveryEdge = 1,  ///< Every edge of the body.
    TheseEdges = 2,  ///< The edges asked.
};

/// What the faces beside an edge hold of a rounding, measured before any build (`qym_blend_room`).
enum class QymRoomTag : uint32_t {
    Unbounded = 0,  ///< not measured: the kernel tells
    Holds = 1,      ///< up to `QymRoomOut::largest`
};

/// How a variable radius goes between two radii given along an edge.
enum class QymRadiusTransition : uint32_t {
    Smooth = 1,  ///< Smoothly, flat at every radius given.
    Straight = 2,  ///< In proportion to the length.
};

/// How the bevels of the exact construction meet where edges asked share a vertex.
enum class QymBlendCorners : uint32_t {
    Apart = 1,  ///< No two edges asked share a vertex: refused where they do.
    Mitred = 2,  ///< The bevels meet along mitre lines, carried past the vertex to cross one another.
};

/// How much of each edge a fillet rounds: the whole edge, or a span of it between two shares of its length.
enum class QymPartial : uint32_t {
    Whole = 1,  ///< The whole edge.
    Span = 2,  ///< The span the request's shares bound.
};

/// What a blend does where its contact runs off its face past an edge: rolls along the edge, or keeps to the surface
/// of its face and is cut by the face it runs into.
enum class QymOverflow : uint32_t {
    KeepEdge = 1,  ///< Rolls along the edge: the kernel's own behaviour.
    KeepSurface = 2,  ///< Keeps to the surface of its face, cut by the face it runs into.
    Auto = 3,  ///< The whole blend rolled along its edges if that builds, else kept to the surface.
};

/// How far along tangent edges a blend reaches: the chain of edges tangent to the one asked, or the edges asked only.
enum class QymChainReach : uint32_t {
    Tangent = 1,  ///< Every edge tangent to an edge asked, as the kernel always reached.
    Asked = 2,  ///< The edges asked only; a blend stops where its neighbour is tangent and not asked.
};

/// The curve across a fillet: the arc of its radius, a conic of a shoulder, or a curve continuous in curvature.
enum class QymFilletSection : uint32_t {
    Circular = 1,  ///< The arc of the radius.
    Conic = 2,  ///< A conic of the shoulder the request carries.
    CurvatureContinuous = 3,  ///< A curve continuous in curvature with its faces.
};

/// How far a blend refused came: not built by the kernel, or built and not a sound solid.
enum class QymBlendCame : uint32_t {
    NotBuilt = 1,  ///< The kernel did not build it, and said no more.
    NotSound = 2,  ///< Built, and not a sound solid.
    NoStart = 3,  ///< No start of the rounding was found on the faces: the size is past what they hold.
    WalkStopped = 4,  ///< The rounding was begun and stopped along its edge.
    Twisted = 5,  ///< The surface of the rounding came out twisted.
    Corner = 6,  ///< The roundings could not be joined at a vertex where they meet.
    Unasked = 7,  ///< Nothing was handed to the kernel: a run-out with no end to run out at, or no other law.
    Crossing = 8,  ///< The roundings of neighbouring edges were built and cross one another.
    FaceEaten = 9,  ///< The roundings met across a face they ate whole and left no sound body.
    OverCeiling = 10,  ///< Built sound, and it left a tolerance past the ceiling of its body.
};

/// What the kernel told of one edge asked of a blend it did not build, written one place an edge asked.
enum class QymEdgeFault : uint32_t {
    Clear = 1,  ///< The kernel named no fault on this edge.
    Unsaid = 2,  ///< The kernel named the edge and gave no cause.
    NoStart = 3,  ///< No start of the blend was found on its faces.
    WalkStopped = 4,  ///< The blend was begun and stopped along it.
    Twisted = 5,  ///< The surface of its blend came out twisted.
    Corner = 6,  ///< The blends could not be joined at a vertex of it.
    Crossing = 7,  ///< Its blend crosses the blend of a neighbouring edge.
    FaceEaten = 8,  ///< Its blend met others across a face they ate whole and left no sound body.
    NotSound = 9,  ///< The body built is not a sound solid at a face of its blend.
    OverCeiling = 10,  ///< Its blend left a tolerance past the ceiling of its body.
};

/// `OffsetCause`: `BRepOffset_Error` as the bridge reads it.
enum class QymOffsetCause : uint32_t {
    Unsaid = 1,  ///< No cause told.
    BadNormals = 2,  ///< `BRepOffset_BadNormalsOnGeometry`.
    C0Geometry = 3,  ///< `BRepOffset_C0Geometry`.
    NotConnected = 4,  ///< `BRepOffset_NotConnectedShell`.
    CannotTrimEdges = 5,  ///< `BRepOffset_CannotTrimEdges`.
    CannotFuseVertices = 6,  ///< `BRepOffset_CannotFuseVertices`.
    CannotExtendEdge = 7,  ///< `BRepOffset_CannotExtentEdge`.
    MixedConnectivity = 8,  ///< `BRepOffset_MixedConnectivity`.
    DegeneratedFace = 9,  ///< `BRepOffset_DegeneratedFace`.
    NoOffsetFaces = 10,  ///< `BRepOffset_NoOffsetFaces`.
};

/// `ShellStage`.
enum class QymShellStage : uint32_t {
    Offset = 1,  ///< The faces could not be offset into a wall.
    Opening = 2,  ///< A face to open could not be cut through the wall.
    Wall = 3,  ///< The wall could not be cut out of the body, or it hollowed nothing.
    Halves = 4,  ///< The two halves of a centred wall did not join.
};

/// `PushStage`.
enum class QymPushStage : uint32_t {
    Tool = 1,  ///< The tool that moves the face could not be made.
    Offset = 2,  ///< The offset of a curved face did not close into a body.
    Result = 3,  ///< The body came back empty.
};

/// `HelixStage`.
enum class QymHelixStage : uint32_t {
    Profile = 1,  ///< The profile did not stay a loop at the start of the helix.
    Rail = 2,  ///< A rail could not be built.
    Face = 3,  ///< Two neighbouring rails did not span a face.
    Cap = 4,  ///< An end cap did not close.
    Sew = 5,  ///< The faces did not sew into a shell.
    Pipe = 6,  ///< The profile could not be run along the helix.
};

/// `PathFault`.
enum class QymPathFault : uint32_t {
    NotJoined = 1,  ///< The curves do not join end to end into one wire.
    NoStartDirection = 2,  ///< The first piece is of zero length.
    TooShort = 3,  ///< Too short to lay out as a path.
};

/// `RecogniseStage`.
enum class QymRecogniseStage : uint32_t {
    Regions = 1,  ///< The mesh did not split into surfaces.
    Faces = 2,  ///< No face could be built on the loops found.
    Sew = 3,  ///< The faces did not sew into a body.
};

/// Whether the booleans of one call divide their work between the threads of the pool (`SetRunParallel`); the pool
/// itself is sized by `qym_process_init` and follows the budget of a call holding it whole (`qym_pool_fit`).
enum class QymParallel : uint32_t {
    OneThread = 1,  ///< On the calling thread only.
    Pool = 2,  ///< On the threads of the pool.
};

/// What a `QymLabel` is.
enum class QymLabelKind : uint32_t {
    Positional = 1,  ///< A number in the order of a walk of the result, meaningful inside its own body only.
    Role = 2,  ///< A face made by the operation, told by its role in the recipe; the naming turns it into a name.
    Named = 3,  ///< A name of the document: a `NameId`.
};

/// `FaceRole`, with the numbers of the port's `FaceRole::code`, the code a name's hash is made of: a role crosses the
/// bridge as that code, and the Rust side reads it by that function.
enum class QymFaceRole : uint32_t {
    CapStart = 1,  ///< The cap at the start of a profile operation.
    CapEnd = 2,  ///< The cap at its end.
    Wall = 3,  ///< A side of a prism.
    Revolved = 4,  ///< A surface of revolution.
    Swept = 5,  ///< A swept surface.
    Lofted = 6,  ///< A lofted surface.
    Side = 7,  ///< The side surface of a primitive.
    Hole = 8,  ///< The wall of a hole.
    HoleTool = 9,  ///< Another face of the drill.
    Blend = 10,  ///< The surface of a fillet or chamfer.
    Corner = 11,  ///< The patch closing a corner where blends meet.
    ShellWall = 12,  ///< The inner wall of a shell.
    ThreadGroove = 13,  ///< A face of a thread groove or auger flight.
    ThreadRelief = 14,  ///< A face of a run-out relief or lead-in.
    DraftSide = 15,  ///< The side face a draft makes.
    Seam = 16,  ///< A face born where two parts meet (named by the Rust side only).
    Patch = 17,  ///< The one face of a patch.
    CutSection = 18,  ///< The section a split leaves.
    Thickened = 19,  ///< The offset side of a thickened face.
    ThickenWall = 20,  ///< A wall of a thickening.
    Instance = 21,  ///< The image of a face in a copy.
    Placed = 22,  ///< A face named by where it lies (named by the Rust side only).
};

/// What the `index`, `piece` and `name` of a role label are taken from.
enum class QymLabelSource : uint32_t {
    Recipe = 1,  ///< `index` and `piece` are places the recipe of the operation defines; `name` is not read.
    /// `index` is the place of a positional edge in its wire (outer loop first, then the holes in order, each in
    /// running order) and `piece` the place of the region; `name` is not read.
    WirePlace = 2,
    /// `name` holds the name of the face or edge the face is made after; `index` and `piece` as the recipe defines.
    Name = 3,
};

/// `Closure` of a spline record.
enum class QymClosure : uint32_t {
    Open = 1,  ///< The spline was made open.
    Closed = 2,  ///< The spline was made closed.
};

/// `UpToWay`.
enum class QymUpToWay : uint32_t {
    Toward = 1,  ///< Toward the target.
    Forward = 2,  ///< Along the normal of the plane.
    Backward = 3,  ///< Against it.
};

/// `Crossing`.
enum class QymCrossing : uint32_t {
    First = 1,  ///< Where the tool first meets the face.
    Last = 2,  ///< Where it leaves the face for the last time.
};

/// `Way`.
enum class QymWay : uint32_t {
    Forward = 1,  ///< Along the normal of the plane.
    Backward = 2,  ///< Against it.
    BothWays = 3,  ///< Half each way.
};

/// `LoftWalls`.
enum class QymLoftWalls : uint32_t {
    Smooth = 1,  ///< A smooth surface through the sections.
    Ruled = 2,  ///< Straight strips between neighbouring sections.
};

/// What a loft makes. The boolean of a solid with its source is a separate call.
enum class QymLoftResult : uint32_t {
    Solid = 1,  ///< A solid, its ends capped.
    Surface = 2,  ///< An open sheet.
};

/// `Joining`.
enum class QymJoining : uint32_t {
    Add = 1,  ///< United.
    Cut = 2,  ///< Taken out.
    Intersect = 3,  ///< The common part kept.
};

/// `PatternJoins`.
enum class QymPatternJoins : uint32_t {
    United = 1,  ///< The source and its copies united.
    Apart = 2,  ///< The copies alone, side by side.
};

/// `MirrorKeeps`.
enum class QymMirrorKeeps : uint32_t {
    Image = 1,  ///< The image alone.
    Both = 2,  ///< The image united with the body it reflects.
};

/// `TrianglesHeld`: what a tessellation, or a copy, does with the triangles a shape holds already.
enum class QymTrianglesHeld : uint32_t {
    Dropped = 1,  ///< Let go; a tessellation lays them anew at the step asked.
    Carried = 2,  ///< Kept; by a tessellation where they were laid for a body of this size.
};

/// `ImageNames`: how the faces of a mirror image are labelled.
enum class QymImageNames : uint32_t {
    Source = 1,  ///< The labels of the faces it reflects, as they are.
    Instance = 2,  ///< `QymFaceRole::Instance` labels after the names of the faces it reflects.
};

/// `ShellSide`.
enum class QymShellSide : uint32_t {
    Inward = 1,  ///< Taken out of the body.
    Outward = 2,  ///< Added outside.
    Centred = 3,  ///< Half on each side.
};

/// `Continuity`.
enum class QymContinuity : uint32_t {
    Tangent = 1,  ///< Tangent to the face beside each boundary edge.
    Position = 2,  ///< Touching the boundary only.
};

/// `Hand`.
enum class QymHand : uint32_t {
    Right = 1,  ///< Right-handed.
    Left = 2,  ///< Left-handed.
};

/// `HelixKind`.
enum class QymHelixKind : uint32_t {
    Groove = 1,  ///< Subtracted: a thread groove.
    Rib = 2,  ///< United: an auger flight.
};

/// The surfaces of a drill, written into the `piece` of a `QymFaceRole::HoleTool` label.
enum class QymDrillSurface : uint32_t {
    PointCone = 1,  ///< The cone at the bottom of a blind hole.
    RecessWall = 2,  ///< The wall of a counterbore.
    RecessFloor = 3,  ///< The floor of a counterbore.
    SinkCone = 4,  ///< The cone of a countersink.
};

/// The faces at the ends of a helix, written into the `index` of a `QymFaceRole::ThreadRelief` label.
enum class QymReliefKind : uint32_t {
    Ring = 1,  ///< The ring of a relief groove at a blind end.
    LeadIn = 2,  ///< The lead-in cone at an open end.
    Turned = 3,  ///< The diameter the rest of a fit was turned down to (a hole bored up to).
};

/// The end of a helix, written into the `piece` of a `QymFaceRole::ThreadRelief` label.
enum class QymHelixEnd : uint32_t {
    Start = 1,  ///< The end at the start of the run.
    End = 2,  ///< The end at its end.
};

/// Whether an optional field holds a value.
enum class QymHas : uint32_t {
    Absent = 1,  ///< It holds none; the value field is not read.
    Present = 2,  ///< It holds one.
};

/// `EdgeShape` of an edge row.
enum class QymCurveShape : uint32_t {
    Circular = 1,  ///< A circle or an arc of one: the circle fields are read.
    Other = 2,  ///< Any other curve.
    Straight = 3,  ///< A line: laid through its two ends alone.
};

/// `Junction`.
enum class QymJunction : uint32_t {
    Sharp = 1,  ///< The normals of the two faces differ by more than 1.5 deg; which way it goes is not told.
    Smooth = 2,  ///< They agree within 1.5 deg along the edge.
    Seam = 3,  ///< One face lies on both sides: the seam of a closed surface.
    Convex = 4,  ///< Sharp, and going into either face goes into the body beside the other: a blend takes material off.
    Concave = 5,  ///< Sharp, and going into either face goes out of the body beside the other: a blend lays it on.
};

/// Where an edge with one face on both of its sides lies on that face.
enum class QymOnFace : uint32_t {
    SeamAlongU = 1,  ///< The seam where the surface closes along U.
    SeamAlongV = 2,  ///< The seam where the surface closes along V.
    Inside = 3,  ///< An edge inside the face.
};

/// `Side` of a piece of a split face against the face beside it.
enum class QymSide : uint32_t {
    Front = 1,  ///< The side the normal of the face beside points to.
    Back = 2,  ///< The other side.
    On = 3,  ///< Neither can be told.
};

/// What a shape is, by its sub-shapes.
enum class QymBodyKind : uint32_t {
    Solid = 1,  ///< It holds at least one solid.
    Sheet = 2,  ///< It holds faces and no solid.
    Empty = 3,  ///< It holds no face.
};

/// How exactly a volume is integrated.
enum class QymPrecision : uint32_t {
    Exact = 1,  ///< The exact volume, remembered on the shape once counted.
    Rough = 2,  ///< The volume to about one per cent, remembered on the shape once counted.
};

/// `Validity`.
enum class QymValidity : uint32_t {
    Sound = 1,  ///< A sound shape.
    Broken = 2,  ///< A broken one.
};

/// How the box of a shape is measured.
enum class QymBoxMethod : uint32_t {
    Loose = 1,  ///< The loose box of the geometry (`BRepBndLib::Add`).
    Exact = 2,  ///< The exact box of the geometry (`BRepBndLib::AddOptimal`), remembered on the shape.
    Poles = 3,  ///< The box of the poles of every curve and surface.
    NewFaces = 4,  ///< The exact box of the faces the operation that made the shape made or trimmed.
};

/// Whether a shape holds a mark of what was learnt of it.
enum class QymMark : uint32_t {
    Known = 1,  ///< The mark is held.
    Unknown = 2,  ///< Nothing is held: it is learnt again when asked.
};

/// Whether a box holds anything.
enum class QymBoxState : uint32_t {
    Empty = 1,  ///< No point: `min` and `max` are not read.
    Spanned = 2,  ///< The box spanned by `min` and `max`.
};

/// `SurfaceKind`.
enum class QymSurfaceKind : uint32_t {
    Plane = 1,  ///< A plane.
    Cylinder = 2,  ///< A cylinder.
    Cone = 3,  ///< A cone.
    Sphere = 4,  ///< A sphere.
    Torus = 5,  ///< A torus.
    Free = 6,  ///< Any other surface.
};

/// Whether a face is round about an axis.
enum class QymRoundness : uint32_t {
    Round = 1,  ///< Round: the axis is read.
    NotRound = 2,  ///< A plane or a free surface.
};

/// Whether a volume could be measured.
enum class QymMeasure : uint32_t {
    Measured = 1,  ///< Measured: the volume is read.
    Unmeasured = 2,  ///< The kernel could not measure it.
};

/// Which elements of a shape a list of names is looked up among.
enum class QymElement : uint32_t {
    Face = 1,  ///< Faces.
    Edge = 2,  ///< Edges.
};

/// The record a `QymRows` holds, checked with its size before the rows are read.
enum class QymRowKind : uint32_t {
    Byte = 1,  ///< `u8`: the bytes of a blob or a file.
    Point = 2,  ///< `QymPoint3`.
    Label = 3,  ///< `QymLabel`.
    Name = 4,  ///< `QymName`.
    Solid = 5,  ///< `QymSolidRow`.
    Face = 6,  ///< `QymFaceRow`.
    PieceSide = 7,  ///< `QymPieceSideRow`.
    FaceTried = 8,  ///< `QymFaceTriedRow`.
    Curvature = 9,  ///< `QymCurvatureRow`.
    LegFace = 10,  ///< `QymLegRow`.
    Ribbon = 11,  ///< `QymRibbonRow`.
    Place = 12,  ///< `uint32_t`: a place in a list of the request.
};

/// `ExactFormat`.
enum class QymFormat : uint32_t {
    Step = 1,  ///< ISO 10303-21.
    Iges = 2,  ///< IGES 5.3.
};

/// `LengthUnit`.
enum class QymLengthUnit : uint32_t {
    Millimetre = 1,  ///< Millimetres.
    Inch = 2,  ///< Inches.
};

/// `Facing`.
enum class QymFacing : uint32_t {
    Out = 1,  ///< The surface's own normal points out of the body.
    In = 2,  ///< It points in.
};

/// `Way`: which way a loop runs an edge.
enum class QymRunWay : uint32_t {
    Along = 1,  ///< The way the edge's points run.
    Against = 2,  ///< Against it.
};

/// `Hold`.
enum class QymHold : uint32_t {
    Loose = 1,  ///< Within four tolerances.
    Close = 2,  ///< Within one.
};

/// `FaceBuild`: what building one face of a recognition came to.
enum class QymFaceBuilt : uint32_t {
    Built = 1,  ///< The face was built.
    Failed = 2,  ///< No face was built.
};
