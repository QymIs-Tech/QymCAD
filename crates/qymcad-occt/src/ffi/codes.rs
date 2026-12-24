//! The codes of the bridge: every enum a record carries across the C ABI, each with its numbers fixed here and in
//! `cpp/ffi_codes.hpp`. A code crosses as a `u32` inside [`super::Code`], never as a Rust enum read from memory the
//! C++ side wrote, so an unknown number decodes to `None` instead of being undefined behaviour.
//!
//! Every code starts at 1: a zeroed field is no value of any code, and a record the C++ side forgot to fill decodes
//! to `None` rather than to its first variant. The two layouts owned by `qymcad-curve2` (`EdgeRole`, `WireTurn`) keep
//! their own numbers and are not listed here; the code of a status, `QymReason`, has its own module.

use qymcad_kernel_port::FaceRole;

mod reason;

pub(crate) use reason::QymReason;

codes! {
    /// [`qymcad_kernel_port::InputBody`]: which shape of a request was not there.
    QymInput {
        /// The body the operation works on.
        Source = 1,
        /// The tool of a boolean or a trim.
        Tool = 2,
        /// The sheet that replaces faces.
        Surface = 3,
        /// A sheet to stitch.
        Sheet = 4,
        /// The body a plate joins.
        Join = 5,
        /// The body whose edges a sweep runs along.
        PathBody = 6,
        /// A body a question asks about.
        Asked = 7,
    }
}

codes! {
    /// [`qymcad_kernel_port::SizeName`].
    QymSizeName {
        /// A radius of a fillet or a primitive.
        Radius = 1,
        /// A leg of a chamfer.
        Leg = 2,
        /// A distance.
        Distance = 3,
        /// A thickness.
        Thickness = 4,
        /// The lead of a helix.
        Lead = 5,
        /// A length along an axis.
        Length = 6,
        /// The radius of the surface a helix is swept on.
        SurfaceRadius = 7,
        /// A depth.
        Depth = 8,
        /// A diameter.
        Diameter = 9,
        /// A height.
        Height = 10,
        /// An angle.
        Angle = 11,
        /// A count of starts.
        Starts = 12,
        /// The chord of a rounding.
        Chord = 13,
    }
}

codes! {
    /// [`qymcad_kernel_port::Named`]: what a request named none of.
    QymNamed {
        /// Edges to blend.
        Edges = 1,
        /// Faces to act on.
        Faces = 2,
        /// Edges of a sweep path.
        PathEdges = 3,
        /// Edges bounding a patch.
        BoundaryEdges = 4,
        /// Sites of holes.
        Sites = 5,
        /// Sheets to stitch.
        Sheets = 6,
        /// Placements of a pattern beyond the first.
        Copies = 7,
    }
}

codes! {
    /// [`qymcad_kernel_port::EdgeScope`].
    QymEdgeScope {
        /// Every edge of the body.
        EveryEdge = 1,
        /// The edges asked.
        TheseEdges = 2,
    }
}

codes! {
    /// What the faces beside an edge hold of a rounding, measured before any build (`qym_blend_room`).
    QymRoomTag {
        /// Not measured: the kernel tells.
        Unbounded = 0,
        /// Up to the largest the record gives.
        Holds = 1,
    }
}

codes! {
    /// How a variable radius goes between two radii given along an edge:
    /// [`qymcad_kernel_port::RadiusTransition`].
    QymRadiusTransition {
        /// Smoothly, flat at every radius given.
        Smooth = 1,
        /// In proportion to the length.
        Straight = 2,
    }
}

codes! {
    /// How the bevels of the exact construction meet where edges asked share a vertex.
    QymBlendCorners {
        /// No two edges asked share a vertex.
        Apart = 1,
        /// The bevels meet along mitre lines.
        Mitred = 2,
    }
}

codes! {
    /// How much of each edge a fillet rounds ([`qymcad_kernel_port::FilletPartial`]).
    QymPartial {
        /// The whole edge.
        Whole = 1,
        /// A span of it.
        Span = 2,
    }
}

codes! {
    /// What a blend does where its contact runs off its face ([`qymcad_kernel_port::BlendOverflow`]).
    QymOverflow {
        /// Rolls along the edge.
        KeepEdge = 1,
        /// Keeps to the surface of its face and is cut by the face it runs into.
        KeepSurface = 2,
        /// The whole blend rolled along its edges if that builds, else kept to the surface.
        Auto = 3,
    }
}

codes! {
    /// How far along tangent edges a blend reaches ([`qymcad_kernel_port::ChainReach`]).
    QymChainReach {
        /// Every edge tangent to an edge asked.
        Tangent = 1,
        /// The edges asked only.
        Asked = 2,
    }
}

codes! {
    /// The curve across a fillet ([`qymcad_kernel_port::FilletSection`]).
    QymFilletSection {
        /// The arc of the radius.
        Circular = 1,
        /// A conic of the shoulder the request carries.
        Conic = 2,
        /// A curve continuous in curvature with its faces.
        CurvatureContinuous = 3,
    }
}

codes! {
    /// How far a blend refused came ([`crate::bridge::BlendCame`]).
    QymBlendCame {
        /// The kernel did not build it, and said no more.
        NotBuilt = 1,
        /// Built, and not a sound solid.
        NotSound = 2,
        /// No start of the rounding was found on the faces: the size is past what they hold.
        NoStart = 3,
        /// The rounding was begun and stopped along its edge.
        WalkStopped = 4,
        /// The surface of the rounding came out twisted.
        Twisted = 5,
        /// The roundings could not be joined at a vertex where they meet.
        Corner = 6,
        /// Nothing was handed to the kernel: a run-out with no end to run out at, or no other law.
        Unasked = 7,
        /// The roundings of neighbouring edges were built and cross one another.
        Crossing = 8,
        /// The roundings met across a face they ate whole and left no sound body.
        FaceEaten = 9,
        /// Built sound, and it left a tolerance past the ceiling of its body.
        OverCeiling = 10,
    }
}

codes! {
    /// What the kernel told of one edge asked of a blend it did not build ([`qymcad_kernel_port::BlendEdgeFault`]).
    QymEdgeFault {
        /// The kernel named no fault on this edge.
        Clear = 1,
        /// The kernel named the edge and gave no cause.
        Unsaid = 2,
        /// No start of the blend was found on its faces.
        NoStart = 3,
        /// The blend was begun and stopped along it.
        WalkStopped = 4,
        /// The surface of its blend came out twisted.
        Twisted = 5,
        /// The blends could not be joined at a vertex of it.
        Corner = 6,
        /// Its blend crosses the blend of a neighbouring edge.
        Crossing = 7,
        /// Its blend met others across a face they ate whole and left no sound body.
        FaceEaten = 8,
        /// The body built is not a sound solid at a face of its blend.
        NotSound = 9,
        /// Its blend left a tolerance past the ceiling of its body.
        OverCeiling = 10,
    }
}

codes! {
    /// [`qymcad_kernel_port::ShellStage`].
    QymShellStage {
        /// The faces could not be offset into a wall.
        Offset = 1,
        /// A face to open could not be cut through the wall.
        Opening = 2,
        /// The wall could not be cut out of the body, or it hollowed nothing.
        Wall = 3,
        /// The two halves of a centred wall did not join.
        Halves = 4,
    }
}

codes! {
    /// [`qymcad_kernel_port::OffsetCause`]: `BRepOffset_Error` as the bridge reads it.
    QymOffsetCause {
        /// No cause told.
        Unsaid = 1,
        /// `BRepOffset_BadNormalsOnGeometry`.
        BadNormals = 2,
        /// `BRepOffset_C0Geometry`.
        C0Geometry = 3,
        /// `BRepOffset_NotConnectedShell`.
        NotConnected = 4,
        /// `BRepOffset_CannotTrimEdges`.
        CannotTrimEdges = 5,
        /// `BRepOffset_CannotFuseVertices`.
        CannotFuseVertices = 6,
        /// `BRepOffset_CannotExtentEdge`.
        CannotExtendEdge = 7,
        /// `BRepOffset_MixedConnectivity`.
        MixedConnectivity = 8,
        /// `BRepOffset_DegeneratedFace`.
        DegeneratedFace = 9,
        /// `BRepOffset_NoOffsetFaces`.
        NoOffsetFaces = 10,
    }
}

codes! {
    /// [`qymcad_kernel_port::PushStage`].
    QymPushStage {
        /// The tool that moves the face could not be made.
        Tool = 1,
        /// The offset of a curved face did not close into a body.
        Offset = 2,
        /// The body came back empty.
        Result = 3,
    }
}

codes! {
    /// [`qymcad_kernel_port::HelixStage`].
    QymHelixStage {
        /// The profile did not stay a loop at the start of the helix.
        Profile = 1,
        /// A rail could not be built.
        Rail = 2,
        /// Two neighbouring rails did not span a face.
        Face = 3,
        /// An end cap did not close.
        Cap = 4,
        /// The faces did not sew into a shell.
        Sew = 5,
        /// The profile could not be run along the helix.
        Pipe = 6,
    }
}

codes! {
    /// [`qymcad_kernel_port::PathFault`].
    QymPathFault {
        /// The curves do not join end to end into one wire.
        NotJoined = 1,
        /// The first piece is of zero length.
        NoStartDirection = 2,
        /// Too short to lay out as a path.
        TooShort = 3,
    }
}

codes! {
    /// [`qymcad_kernel_port::RecogniseStage`].
    QymRecogniseStage {
        /// The mesh did not split into surfaces.
        Regions = 1,
        /// No face could be built on the loops found.
        Faces = 2,
        /// The faces did not sew into a body.
        Sew = 3,
    }
}

codes! {
    /// Whether the booleans of one call divide their work between the threads of the pool
    /// (`SetRunParallel`); the pool itself is sized by `qym_process_init` and
    /// follows the budget of a call holding it whole (`qym_pool_fit`).
    QymParallel {
        /// On the calling thread only.
        OneThread = 1,
        /// On the threads of the pool.
        Pool = 2,
    }
}

codes! {
    /// What a [`super::QymLabel`] is.
    QymLabelKind {
        /// A number in the order of a walk of the result, meaningful inside its own body only.
        Positional = 1,
        /// A face made by the operation, told by its role in the recipe; the naming turns it into a name.
        Role = 2,
        /// A name of the document: a [`qymcad_kernel_port::NameId`].
        Named = 3,
    }
}

/// A role crosses the bridge by the port's own code of it ([`FaceRole::code`]), the number its name's hash is made of;
/// `cpp/ffi_codes.hpp` `QymFaceRole` holds the same numbers.
impl super::CodeOf for FaceRole {
    fn code(self) -> u32 {
        u32::from(FaceRole::code(self))
    }

    fn from_code(raw: u32) -> Option<FaceRole> {
        u8::try_from(raw).ok().and_then(FaceRole::of_code)
    }
}

codes! {
    /// What the `index`, `piece` and `name` of a role label are taken from.
    QymLabelSource {
        /// `index` and `piece` are places the recipe of the operation defines; `name` is not read.
        Recipe = 1,
        /// `index` is the place of a positional edge in its wire (outer loop first, then the holes in order, each in
        /// running order) and `piece` the place of the region; `name` is not read.
        WirePlace = 2,
        /// `name` holds the name of the face or edge the face is made after; `index` and `piece` as the recipe
        /// defines.
        Name = 3,
    }
}

codes! {
    /// [`qymcad_curve2::Closure`] of a spline record.
    QymClosure {
        /// The spline was made open.
        Open = 1,
        /// The spline was made closed.
        Closed = 2,
    }
}

codes! {
    /// [`qymcad_kernel_port::UpToWay`].
    QymUpToWay {
        /// Toward the target.
        Toward = 1,
        /// Along the normal of the plane.
        Forward = 2,
        /// Against it.
        Backward = 3,
    }
}

codes! {
    /// [`qymcad_kernel_port::Crossing`].
    QymCrossing {
        /// Where the tool first meets the face.
        First = 1,
        /// Where it leaves the face for the last time.
        Last = 2,
    }
}

codes! {
    /// [`qymcad_kernel_port::Way`].
    QymWay {
        /// Along the normal of the plane.
        Forward = 1,
        /// Against it.
        Backward = 2,
        /// Half each way.
        BothWays = 3,
    }
}

codes! {
    /// [`qymcad_kernel_port::LoftWalls`].
    QymLoftWalls {
        /// A smooth surface through the sections.
        Smooth = 1,
        /// Straight strips between neighbouring sections.
        Ruled = 2,
    }
}

codes! {
    /// What a loft makes. The boolean of a solid with its source is a separate call.
    QymLoftResult {
        /// A solid, its ends capped.
        Solid = 1,
        /// An open sheet.
        Surface = 2,
    }
}

codes! {
    /// [`qymcad_kernel_port::Joining`].
    QymJoining {
        /// United.
        Add = 1,
        /// Taken out.
        Cut = 2,
        /// The common part kept.
        Intersect = 3,
    }
}

codes! {
    /// [`qymcad_kernel_port::PatternJoins`].
    QymPatternJoins {
        /// The source and its copies united.
        United = 1,
        /// The copies alone, side by side.
        Apart = 2,
    }
}

codes! {
    /// [`qymcad_kernel_port::MirrorKeeps`].
    QymMirrorKeeps {
        /// The image alone.
        Image = 1,
        /// The image united with the body it reflects.
        Both = 2,
    }
}

codes! {
    /// [`crate::bridge::TrianglesHeld`].
    QymTrianglesHeld {
        /// Let go; a tessellation lays them anew at the step asked.
        Dropped = 1,
        /// Kept; by a tessellation where they were laid for a body of this size.
        Carried = 2,
    }
}

codes! {
    /// [`qymcad_kernel_port::ImageNames`]: how the faces of a mirror image are labelled.
    QymImageNames {
        /// The labels of the faces it reflects, as they are.
        Source = 1,
        /// [`FaceRole::Instance`] labels after the names of the faces it reflects.
        Instance = 2,
    }
}

codes! {
    /// [`qymcad_kernel_port::ShellSide`].
    QymShellSide {
        /// Taken out of the body.
        Inward = 1,
        /// Added outside.
        Outward = 2,
        /// Half on each side.
        Centred = 3,
    }
}

codes! {
    /// [`qymcad_kernel_port::Continuity`].
    QymContinuity {
        /// Tangent to the face beside each boundary edge.
        Tangent = 1,
        /// Touching the boundary only.
        Position = 2,
    }
}

codes! {
    /// [`qymcad_kernel_port::Hand`].
    QymHand {
        /// Right-handed.
        Right = 1,
        /// Left-handed.
        Left = 2,
    }
}

codes! {
    /// [`qymcad_kernel_port::HelixKind`].
    QymHelixKind {
        /// Subtracted: a thread groove.
        Groove = 1,
        /// United: an auger flight.
        Rib = 2,
    }
}

codes! {
    /// The surfaces of a drill, written into the `piece` of a [`FaceRole::HoleTool`] label.
    #[expect(dead_code, reason = "written by C++ into the places of a role label; Rust reads them as numbers")]
    QymDrillSurface {
        /// The cone at the bottom of a blind hole.
        PointCone = 1,
        /// The wall of a counterbore.
        RecessWall = 2,
        /// The floor of a counterbore.
        RecessFloor = 3,
        /// The cone of a countersink.
        SinkCone = 4,
    }
}

codes! {
    /// The faces at the ends of a helix, written into the `index` of a [`FaceRole::ThreadRelief`] label.
    #[expect(dead_code, reason = "written by C++ into the places of a role label; Rust reads them as numbers")]
    QymReliefKind {
        /// The ring of a relief groove at a blind end.
        Ring = 1,
        /// The lead-in cone at an open end.
        LeadIn = 2,
        /// The diameter the rest of a fit was turned down to (a hole bored up to).
        Turned = 3,
    }
}

codes! {
    /// The end of a helix, written into the `piece` of a [`FaceRole::ThreadRelief`] label.
    #[expect(dead_code, reason = "written by C++ into the places of a role label; Rust reads them as numbers")]
    QymHelixEnd {
        /// The end at the start of the run.
        Start = 1,
        /// The end at its end.
        End = 2,
    }
}

codes! {
    /// Whether an optional field holds a value.
    QymHas {
        /// It holds none; the value field is not read.
        Absent = 1,
        /// It holds one.
        Present = 2,
    }
}

codes! {
    /// [`qymcad_mesh::EdgeShape`] of an edge row.
    QymCurveShape {
        /// A circle or an arc of one: the circle fields are read.
        Circular = 1,
        /// Any other curve.
        Other = 2,
        /// A line: laid through its two ends alone.
        Straight = 3,
    }
}

codes! {
    /// [`qymcad_kernel_port::Junction`].
    QymJunction {
        /// The normals of the two faces differ by more than 1.5 deg; which way it goes is not told.
        Sharp = 1,
        /// They agree within 1.5 deg along the edge.
        Smooth = 2,
        /// One face lies on both sides: the seam of a closed surface.
        Seam = 3,
        /// Sharp, and a blend of it takes material off.
        Convex = 4,
        /// Sharp, and a blend of it lays material on.
        Concave = 5,
    }
}

codes! {
    /// Where an edge with one face on both of its sides lies on that face.
    QymOnFace {
        /// The seam where the surface closes along U.
        SeamAlongU = 1,
        /// The seam where the surface closes along V.
        SeamAlongV = 2,
        /// An edge inside the face.
        Inside = 3,
    }
}

codes! {
    /// [`qymcad_kernel_port::Side`] of a piece of a split face against the face beside it.
    QymSide {
        /// The side the normal of the face beside points to.
        Front = 1,
        /// The other side.
        Back = 2,
        /// Neither can be told.
        On = 3,
    }
}

codes! {
    /// What a shape is, by its sub-shapes.
    QymBodyKind {
        /// It holds at least one solid.
        Solid = 1,
        /// It holds faces and no solid.
        Sheet = 2,
        /// It holds no face.
        Empty = 3,
    }
}

codes! {
    /// How exactly a volume is integrated.
    QymPrecision {
        /// The exact volume, remembered on the shape once counted.
        Exact = 1,
        /// The volume to about one per cent, remembered on the shape once counted.
        Rough = 2,
    }
}

codes! {
    /// [`qymcad_kernel_port::Validity`].
    QymValidity {
        /// A sound shape.
        Sound = 1,
        /// A broken one.
        Broken = 2,
    }
}

codes! {
    /// Whether a shape holds a mark of what was learnt of it.
    QymMark {
        /// The mark is held.
        Known = 1,
        /// Nothing is held: it is learnt again when asked.
        Unknown = 2,
    }
}

codes! {
    /// How the box of a shape is measured.
    QymBoxMethod {
        /// The loose box of the geometry (`BRepBndLib::Add`).
        Loose = 1,
        /// The exact box of the geometry (`BRepBndLib::AddOptimal`), remembered on the shape.
        Exact = 2,
        /// The box of the poles of every curve and surface.
        Poles = 3,
        /// The exact box of the faces the operation that made the shape made or trimmed.
        NewFaces = 4,
    }
}

codes! {
    /// Whether a box holds anything.
    QymBoxState {
        /// No point: `min` and `max` are not read.
        Empty = 1,
        /// The box spanned by `min` and `max`.
        Spanned = 2,
    }
}

codes! {
    /// [`qymcad_kernel_port::SurfaceKind`].
    QymSurfaceKind {
        /// A plane.
        Plane = 1,
        /// A cylinder.
        Cylinder = 2,
        /// A cone.
        Cone = 3,
        /// A sphere.
        Sphere = 4,
        /// A torus.
        Torus = 5,
        /// Any other surface.
        Free = 6,
    }
}

codes! {
    /// Whether a face is round about an axis.
    QymRoundness {
        /// Round: the axis is read.
        Round = 1,
        /// A plane or a free surface.
        NotRound = 2,
    }
}

codes! {
    /// Whether a volume could be measured.
    QymMeasure {
        /// Measured: the volume is read.
        Measured = 1,
        /// The kernel could not measure it.
        Unmeasured = 2,
    }
}

codes! {
    /// Which elements of a shape a list of names is looked up among.
    QymElement {
        /// Faces.
        Face = 1,
        /// Edges.
        Edge = 2,
    }
}

codes! {
    /// The record a [`super::QymRows`] holds, checked with its size before the rows are read.
    QymRowKind {
        /// `u8`: the bytes of a blob or a file.
        Byte = 1,
        /// [`super::QymPoint3`].
        Point = 2,
        /// [`super::QymLabel`].
        Label = 3,
        /// [`super::QymName`].
        Name = 4,
        /// [`super::QymSolidRow`].
        Solid = 5,
        /// [`super::QymFaceRow`].
        Face = 6,
        /// [`super::QymPieceSideRow`].
        PieceSide = 7,
        /// [`super::QymFaceTriedRow`].
        FaceTried = 8,
        /// [`super::QymCurvatureRow`].
        Curvature = 9,
        /// [`super::QymLegRow`].
        LegFace = 10,
        /// [`super::QymRibbonRow`].
        Ribbon = 11,
        /// `u32`: a place in a list of the request.
        Place = 12,
    }
}

codes! {
    /// [`qymcad_kernel_port::ExactFormat`].
    QymFormat {
        /// ISO 10303-21.
        Step = 1,
        /// IGES 5.3.
        Iges = 2,
    }
}

codes! {
    /// [`qymcad_kernel_port::LengthUnit`].
    QymLengthUnit {
        /// Millimetres.
        Millimetre = 1,
        /// Inches.
        Inch = 2,
    }
}
