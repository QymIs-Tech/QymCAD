//! Every refusal the kernel can give, typed, with the operation it was given for. The one job owned here is "say why
//! the kernel did not build": a reason carries numbers and names, never text, and [`qymcad_phrase::Said`] (in
//! `said.rs`) gives each reason a catalogue key and a tone with an exhaustive match. What the kernel itself said (the
//! message of an exception, the step inside an algorithm) is developer detail for [`crate::DiagnosticSink`], never a
//! part of a reason.
//!
//! Reasons that a typed request cannot reach are absent on purpose: a plane without a normal, a loft whose sections
//! and placements differ in count, a face copy with fewer names than faces, a null body. The types of the ask records
//! make those requests impossible.

mod said;

use qymcad_math::{Angle, Length};

use crate::{NameId, OpKind, PieceCount, SolidIndex, Volume};

/// A refusal of the kernel: what it was doing and why it did not.
#[derive(Clone, Debug, PartialEq)]
pub struct KernelRefusal {
    /// The operation.
    pub op: OpKind,
    /// Why.
    pub reason: RefusalReason,
}

/// A held body an operation reads, as a refusal names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InputBody {
    /// The body the operation works on.
    Source,
    /// The tool of a boolean or a trim.
    Tool,
    /// The sheet that replaces faces.
    Surface,
    /// A sheet to stitch.
    Sheet,
    /// The body a plate joins.
    Join,
    /// The body whose edges a sweep runs along.
    PathBody,
    /// A body a question asks about.
    Asked,
}

/// A size of an operation, as a refusal names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SizeName {
    /// A radius of a fillet or a primitive.
    Radius,
    /// A leg of a chamfer.
    Leg,
    /// A distance (a push, an offset, a prism span).
    Distance,
    /// A thickness of a shell or a plate.
    Thickness,
    /// The lead of a helix.
    Lead,
    /// A length along an axis.
    Length,
    /// The radius of the surface a helix is swept on.
    SurfaceRadius,
    /// A depth.
    Depth,
    /// A diameter.
    Diameter,
    /// A height.
    Height,
    /// An angle.
    Angle,
    /// A count of starts.
    Starts,
    /// The chord of a rounding: its width across its edge.
    Chord,
}

/// What an operation needs named and was given none of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Named {
    /// Edges to blend.
    Edges,
    /// Faces to open, tilt, push, remove, copy or offset.
    Faces,
    /// Edges of a sweep path.
    PathEdges,
    /// Edges bounding a patch.
    BoundaryEdges,
    /// Sites of holes.
    Sites,
    /// Sheets to stitch.
    Sheets,
    /// Placements of a pattern beyond the first.
    Copies,
}

/// How much of a blend the kernel could not build.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EdgeScope {
    /// Every edge of the body.
    EveryEdge,
    /// The edges asked.
    TheseEdges,
}

/// WHERE A ROUNDING THE KERNEL DID NOT BUILD STOPPED, as the kernel tells it after the attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlendStage {
    /// The kernel said no more than that it did not build it.
    Unsaid,
    /// No start of the rounding was found on its faces: the size is past what they hold.
    NoStart,
    /// The rounding was begun and stopped along its edge.
    WalkStopped,
    /// The surface of the rounding came out twisted.
    Twisted,
    /// The roundings could not be joined at a vertex where they meet.
    Corner,
    /// It was built, and the body is not a sound solid.
    NotSound,
    /// The roundings of neighbouring edges were built and cross one another.
    Crossing,
    /// The roundings met across a face they ate whole and left no sound body.
    FaceEaten,
    /// It was built sound and left a tolerance past the ceiling the body it was made of is held to.
    OverCeiling,
}

/// ONE EDGE OF A BLEND THE KERNEL DID NOT BUILD, as the kernel named it, and where its blend stopped
/// ([`BlendStage::Unsaid`] for an edge named with no cause).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BlendEdgeFault {
    /// The edge.
    pub edge: NameId,
    /// Where its blend stopped.
    pub why: BlendStage,
}

/// What one edge of a fillet does accept: the largest radius its planar faces hold, measured before any build, or
/// where they are not measured the largest it takes alone, found by halving the radius asked to under 1 % of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EdgeTakes {
    /// It takes this radius.
    UpTo {
        /// The largest radius it takes: the most its faces hold, or the largest found by halving that it takes.
        radius: Length,
    },
    /// It takes none of the radii tried, down to the halvings of the one asked.
    Nothing {
        /// What the edge has that is known to stop it.
        why: TakesNothing,
    },
}

/// What is known of an edge that takes no radius.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TakesNothing {
    /// An end of it stands where a smooth junction of an earlier blend ends: the rounding cannot end there, a limit of
    /// the kernel.
    EndsAtSmoothJunction,
    /// Nothing of its faces or its ends says why: the kernel builds no rounding of it alone.
    Unsaid,
}

/// One edge a fillet refused at its radius, with what it does take.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilletEdgeIssue {
    /// The edge.
    pub edge: NameId,
    /// What it takes.
    pub takes: EdgeTakes,
    /// The face beside it too narrow for the radius, where the faces were measured: the one the window lights at the
    /// refusal, as a pro-CAD shows the face a rounding does not fit.
    pub narrow: Option<NameId>,
}

/// The step of a shell that did not come out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShellStage {
    /// The faces could not be offset into a wall.
    Offset,
    /// A face to open could not be cut through the wall.
    Opening,
    /// The wall could not be cut out of the body, or the result hollowed nothing.
    Wall,
    /// The two halves of a centred wall did not join.
    Halves,
}

/// WHY THE KERNEL COULD NOT OFFSET THE FACES OF A SHELL, as it told it: the person reads what the body has that the
/// offset does not take.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OffsetCause {
    /// The kernel told no cause.
    Unsaid,
    /// A face has no normal somewhere: a point where its surface folds or pinches.
    BadNormals,
    /// A face is not smooth across itself (a surface with a crease inside).
    C0Geometry,
    /// What is left of the faces after the openings does not hang together.
    NotConnected,
    /// The edges of the offset faces could not be cut where they meet.
    CannotTrimEdges,
    /// The corners of the offset faces could not be brought together.
    CannotFuseVertices,
    /// An edge of an offset face could not be extended to meet its neighbour.
    CannotExtendEdge,
    /// Along one edge two faces meet partly smoothly and partly at an angle.
    MixedConnectivity,
    /// The offset of a face passes the centre of its curvature: the face would fold over itself.
    DegeneratedFace,
    /// No face of the wall came out of the offset.
    NoOffsetFaces,
}

/// The step of a push of a face that did not come out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PushStage {
    /// The tool that moves the face could not be made from it.
    Tool,
    /// The offset of a curved face did not close into a body.
    Offset,
    /// The body came back empty after the face moved.
    Result,
}

/// The step of a helix that did not come out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HelixStage {
    /// The profile did not stay a loop at the start of the helix.
    Profile,
    /// A rail of the helical surface could not be built.
    Rail,
    /// Two neighbouring rails did not span a face.
    Face,
    /// An end cap did not close.
    Cap,
    /// The faces did not sew into a shell.
    Sew,
    /// The profile could not be run along the helix.
    Pipe,
}

/// What is wrong with the path of a sweep.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PathFault {
    /// Its curves do not join end to end into one wire.
    NotJoined,
    /// It has no direction at its start: the first piece is of zero length.
    NoStartDirection,
    /// It is too short to lay out as a path.
    TooShort,
}

/// The step of a mesh recognition that did not come out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RecogniseStage {
    /// The mesh did not split into surfaces.
    Regions,
    /// No face could be built on the loops found.
    Faces,
    /// The faces did not sew into a body.
    Sew,
}

/// Why the kernel did not build, answer or tessellate.
#[derive(Clone, Debug, PartialEq)]
pub enum RefusalReason {
    /// The work reads a body and none was given (a cut with no body to cut).
    NeedsSourceBody,
    /// The work makes a body from nothing and a source was given; the request is malformed.
    SourceUnused,
    /// A body the operation reads is not held by the session (its node did not build).
    BodyNotHeld {
        /// Which input.
        input: InputBody,
    },
    /// The work needs a solid and the body is a sheet.
    NeedsSolid,
    /// A size is zero or below.
    NotAboveZero {
        /// Which size.
        size: SizeName,
    },
    /// Nothing was named for the work to act on.
    NothingNamed {
        /// What.
        what: Named,
    },
    /// None of the edges named is on the body: the names were made by a node above that was edited.
    EdgesNotFound {
        /// The edges named that are not on the body.
        lost: Vec<NameId>,
        /// How many named edges the body has of its own, to tell a stale name from a body with no names.
        held: u32,
    },
    /// None of the faces named is on the body.
    FacesNotFound {
        /// The faces named that are not on the body.
        lost: Vec<NameId>,
        /// How many named faces the body has of its own.
        held: u32,
    },
    /// Edges named as a sweep path are not on the body.
    PathEdgesLost {
        /// The edges lost.
        lost: Vec<NameId>,
    },
    /// The edges of a sweep path branch or stand apart: they do not join into one chain.
    PathEdgesApart,
    /// Every edge named is a smooth junction of an earlier blend: there is nothing to round.
    AllEdgesSmooth,
    /// The body has no edges at all.
    BodyHasNoEdges,
    /// A fillet did not take on some edges at its radius; what each does take is told.
    FilletRadiusTooBig {
        /// The radius asked.
        radius: Length,
        /// The edges that refused it.
        issues: Vec<FilletEdgeIssue>,
        /// How many smooth junctions were passed over.
        smooth_skipped: u32,
    },
    /// Each edge takes the radius alone and not together: neighbouring fillets cross.
    FilletEdgesOneByOne {
        /// The radius asked.
        radius: Length,
    },
    /// A chamfer leg is larger than a face beside the edge holds.
    ChamferTooBig {
        /// The leg asked.
        leg: Length,
        /// The edges the kernel named, each with where its bevel stopped; empty where it named none.
        faults: Vec<BlendEdgeFault>,
        /// The largest leg the chamfer of these edges builds at, found by halving the leg asked; `None` where none
        /// of it builds, or it was not looked for.
        largest: Option<Length>,
    },
    /// The kernel could not blend at this size.
    BlendNotBuilt {
        /// How much of it.
        scope: EdgeScope,
        /// Where the kernel stopped, as it tells it.
        stage: BlendStage,
        /// The edges the kernel named, each with where its blend stopped; empty where it named none.
        faults: Vec<BlendEdgeFault>,
        /// The largest share of the size asked the blend of these edges builds at, found by halving the size; `None`
        /// where none of it builds, or it was not looked for.
        builds_at: Option<qymcad_math::Relative>,
    },
    /// An edge lies along the seam of a round face and the seam could not be moved off it.
    BlendSeamStuck,
    /// The kernel gave a blended body standing past the body it blends.
    BlendPastBody {
        /// How far past.
        beyond: Length,
    },
    /// The kernel gave a blended body of an impossible volume.
    BlendVolumeWrong {
        /// The volume before.
        before: Volume,
        /// The volume given.
        after: Volume,
    },
    /// A shell wall at least as thick as the smallest rounding of the body eats the rounding whole.
    ShellThicknessOverRound {
        /// The thickness asked.
        thickness: Length,
        /// The smallest rounding radius of the body.
        round: Length,
    },
    /// A body of several shells is not shelled whole.
    ShellOfMultiShellBody {
        /// How many shells.
        shells: u32,
    },
    /// A shell did not come out here.
    ShellNotBuilt {
        /// The step.
        stage: ShellStage,
        /// Why the kernel could not offset the faces, as it told it.
        cause: OffsetCause,
    },
    /// The face could not be made a plate of this thickness.
    ThickenNotBuilt,
    /// The plate did not join the body.
    PlateNotJoined,
    /// The faces could not be tilted at this angle.
    DraftFailed {
        /// The angle asked.
        angle: Angle,
    },
    /// One of the faces cannot be tilted at this angle from this neutral plane.
    DraftFaceCannotTilt {
        /// The angle asked.
        angle: Angle,
    },
    /// A curved face moves only between flat neighbours.
    PushCurvedFace,
    /// A push did not come out.
    PushNotBuilt {
        /// The step.
        stage: PushStage,
    },
    /// The body could not be closed after removing the faces.
    RemoveFacesNotClosed,
    /// The body came back with as many faces as before: nothing was removed.
    RemovedNoFace,
    /// The plane does not cross a face of the body.
    PlaneCrossesNoFace,
    /// The body fell into another number of pieces than asked.
    SplitPieceCount {
        /// The pieces asked.
        asked: PieceCount,
        /// The pieces it fell into.
        got: PieceCount,
    },
    /// The body has no solid at that place.
    SolidMissing {
        /// The place asked.
        solid: SolidIndex,
        /// How many solids it has.
        solids: PieceCount,
    },
    /// The tool does not divide the body: there is nothing to trim away.
    TrimDividesNothing,
    /// No piece lies on the side asked to be kept.
    TrimKeepsNothing,
    /// A hollow body mirrored about one of its own faces and kept with its image leaves extra shells no repair
    /// resolves.
    MirrorOfHollowBody,
    /// A round face moved to or past its axis.
    OffsetPastRadius {
        /// The radius of the face.
        radius: Length,
    },
    /// The sheet does not close the opening it replaces.
    SurfaceDoesNotClose {
        /// The edges it leaves free.
        free: u32,
    },
    /// The sheets do not touch: no edge was joined.
    StitchNothingJoined,
    /// Too few of the boundary edges are on the body, and one open edge does not bound a patch.
    PatchBoundaryOpen {
        /// The edges found on the body.
        found: u32,
        /// The edges named.
        asked: u32,
    },
    /// No face could be spanned across these edges.
    PatchNotBuilt,
    /// The helical profile reaches past the axis: it is deeper than the radius it is cut into.
    HelixProfilePastAxis,
    /// The helix is shorter than one span to build.
    HelixTooShort,
    /// A helix did not come out.
    HelixNotBuilt {
        /// The step.
        stage: HelixStage,
    },
    /// More starts than the helix builder takes.
    TooManyStarts {
        /// The starts asked.
        starts: u32,
        /// The most it takes.
        limit: u32,
    },
    /// A counterbore or countersink not wider than its hole has no step to cut.
    RecessNotWider {
        /// The recess diameter.
        recess: Length,
        /// The hole diameter.
        hole: Length,
    },
    /// The tube of a torus is not thinner than its ring: it passes through itself.
    TorusThroughItself,
    /// There is no profile to sweep.
    NoProfile,
    /// The profile does not close into a face.
    ProfileNotClosed,
    /// The profile wire is of another record layout than the kernel reads.
    WireVersion {
        /// The version received.
        got: u32,
    },
    /// The profile crosses the axis it is turned about.
    ProfileCrossesAxis,
    /// The axis of a revolve does not lie in the plane of its profile.
    AxisAcrossProfilePlane,
    /// A loft needs two sections or more.
    LoftNeedsTwoSections {
        /// The sections given.
        given: u32,
    },
    /// A section of a loft does not join into a closed loop.
    SectionNotClosed {
        /// Which section, from 1.
        section: u32,
        /// Of how many.
        of: u32,
    },
    /// No surface could be run through these sections.
    LoftNotBuilt,
    /// The sections of a solid loft hold different counts of holes: a hole of one section has no hole of the next to
    /// run to.
    LoftHolesUnmatched,
    /// The path of a sweep is not a path.
    PathBroken {
        /// What is wrong.
        fault: PathFault,
    },
    /// The profile could not be run along the path.
    SweepNotBuilt,
    /// The profile stopped being a face when carried to the start of the path.
    SweepProfileLost,
    /// The face a prism reaches up to does not lie ahead of its start.
    FaceNotAhead,
    /// The operation was to remove material and removed none (a cut beside the body, a hole off its face).
    NothingRemoved {
        /// The volume before.
        before: Volume,
        /// The volume after.
        after: Volume,
    },
    /// The operation was to add material and added none (a plate grown into the body, a rib that did not unite).
    NothingAdded {
        /// The volume before.
        before: Volume,
        /// The volume after.
        after: Volume,
    },
    /// The bodies share no volume: they are apart or only touch.
    NothingInCommon,
    /// The operation produced nothing.
    EmptyResult,
    /// The result is not a sound solid and could not be repaired.
    BrokenSolid,
    /// The corners of a rounding or of a bevel cannot stand back so far from their vertices: no farther than its
    /// roundings or bevels reach across there, or past an edge beside a corner; met there, or flat, they build.
    CornerSetbackNotBuilt {
        /// The setback asked.
        setback: Length,
    },
    /// The bevels of a chamfer asked mitred at a corner were not built there: a mitre is laid where the edges meeting
    /// at the corner are straight lines between flat faces meeting outward.
    ChamferMitreNotBuilt,
    /// The faces of an edge rounded by a chord meet smoothly somewhere along it: no rounding touches them a chord
    /// apart there.
    ChordFacesTangent,
    /// Two radii of a fillet asked on one chain of tangent edges: the kernel rounds such a chain by the order its edges
    /// are added in, not by the radii.
    FilletRadiiAlongOneChain,
    /// Two sizes of a chamfer asked on one chain of tangent edges: the kernel bevels such a chain at the size of the
    /// edge added first, whatever the sizes asked (measured: a chain of a line, an arc and a line, legs 1 and 2,
    /// 33.67 mm^3 one way and 133.61 the other).
    ChamferSizesAlongOneChain,
    /// The face named as the reference of a bevel borders none of the edges it bevels.
    ChamferReferenceApart {
        /// The face named.
        face: NameId,
    },
    /// The angle of a bevel from its reference face runs it past the other face of an edge: the faces of that edge
    /// stand `most` apart, and the angle must stay under it.
    ChamferAngleOpen {
        /// The angle asked.
        angle: Angle,
        /// The angle between the faces of the edge.
        most: Angle,
    },
    /// A blend of the edges picked only stops inside their tangent chain, and the angle between the faces of the chain
    /// runs from `least` to `most` along it: the end of a blend is cut square only where that angle stays one.
    BlendStopAngleVaries {
        /// The least angle between the faces along the chain.
        least: Angle,
        /// The most.
        most: Angle,
    },
    /// A full round found no face between two sides to replace: the faces asked share no flat face whose two flat
    /// neighbours run the same way along it, as the faces of a rib do.
    FullRoundNotFound,
    /// The result was made sound only by a repair that left its elements further apart than a result may hold them.
    ToleranceOverCeiling {
        /// The largest tolerance the repair left.
        tolerance: Length,
        /// The most a result may hold.
        ceiling: Length,
    },
    /// The body worked on holds its elements further apart than a result may, and the work is built on its copy held
    /// to that ceiling: the looseness of the body, not the work, is what refuses it.
    BodyTooLoose {
        /// The largest tolerance of the body.
        tolerance: Length,
        /// The most a result may hold.
        ceiling: Length,
    },
    /// The mesh could not be sewn into a body.
    MeshNotSewn,
    /// The mesh could not be recognised into exact surfaces.
    MeshNotRecognised {
        /// The step.
        stage: RecogniseStage,
    },
    /// Saved shape bytes are not a shape of the one blob version.
    ShapeBytesUnreadable,
    /// The body could not be tessellated.
    NotTessellated,
    /// The work was stopped on the way.
    Stopped,
    /// The kernel failed inside (an exception, a success with nothing returned); its own words went to the
    /// diagnostics.
    KernelFault,
    /// A hole is wider than the face it is drilled into is across: it would cut the face away instead of boring into
    /// it. Told before the kernel is asked, from the face as it was last built.
    HoleWiderThanFace {
        /// The diameter of the hole.
        diameter: Length,
        /// How wide the face is across, its narrower side.
        face: Length,
    },
    /// The outer diameter of an auger is not above the diameter of the shaft it is welded on: the flight has no
    /// height. Told before the kernel is asked, from the rim of the shaft.
    AugerOuterNotAboveShaft {
        /// The outer diameter asked.
        outer: Length,
        /// The diameter of the shaft, from its rim.
        shaft: Length,
    },
    /// A thread is not of the size of the face it is cut on: the shaft or the hole is outside the minor and major
    /// diameters of the thread, so the groove either cuts nothing or is buried under the surface. Told before the
    /// kernel is asked, from the rim of the face.
    ThreadNotOfFace {
        /// The nominal diameter of the thread.
        nominal: Length,
        /// The diameter of the face, from its rim.
        face: Length,
    },
    /// An external thread's groove reaches at or past [`qymcad_curve2::thread::DEEPEST_OF_RADIUS`] of the shaft's
    /// radius: the shaft would be cut nearly through. Told before the kernel is asked.
    ThreadTooDeep {
        /// The radial depth of the groove.
        depth: Length,
        /// The radius of the shaft, from its rim.
        radius: Length,
        /// The nominal diameter of the thread.
        nominal: Length,
        /// The pitch that sets the depth.
        pitch: Length,
    },
    /// A thread runs past the end of the cylinder it is cut on. Told before the kernel is asked, from the face the rim
    /// bounds.
    ThreadLongerThanFace {
        /// The length of the thread.
        length: Length,
        /// The length of the cylinder along its axis.
        face: Length,
    },
    /// What a feature changed of its body could not be found to repeat it: the kernel saw the body before the feature
    /// and the body after it as apart, the material the feature added standing inside the body it was added to.
    FeatureChangeNotFound,
}

impl RefusalReason {
    /// THE FACES A REFUSAL NAMES: the faces too narrow for the radius a fillet refused, where they were measured; none
    /// for any other refusal. What the view lights over the body a tool was refused on, as a pro-CAD shows the face a
    /// rounding does not fit.
    #[must_use]
    pub fn faces(&self) -> Vec<NameId> {
        if let RefusalReason::FilletRadiusTooBig { issues, .. } = self {
            let mut faces: Vec<NameId> = Vec::new();
            for face in issues.iter().filter_map(|i| i.narrow) {
                if !faces.contains(&face) {
                    faces.push(face);
                }
            }
            faces
        } else {
            Vec::new()
        }
    }

    /// THE EDGES A REFUSAL NAMES: the edges of a fillet that refused its radius, and the edges the kernel named of a
    /// blend it did not build; none for any other refusal. What the view lights over the body a tool was refused on.
    #[must_use]
    pub fn edges(&self) -> Vec<NameId> {
        match self {
            RefusalReason::FilletRadiusTooBig { issues, .. } => issues.iter().map(|i| i.edge).collect(),
            RefusalReason::BlendNotBuilt { faults, .. } | RefusalReason::ChamferTooBig { faults, .. } => {
                faults.iter().map(|f| f.edge).collect()
            }
            RefusalReason::NeedsSourceBody
            | RefusalReason::SourceUnused
            | RefusalReason::BodyNotHeld { .. }
            | RefusalReason::NeedsSolid
            | RefusalReason::NotAboveZero { .. }
            | RefusalReason::NothingNamed { .. }
            | RefusalReason::EdgesNotFound { .. }
            | RefusalReason::FacesNotFound { .. }
            | RefusalReason::PathEdgesLost { .. }
            | RefusalReason::PathEdgesApart
            | RefusalReason::AllEdgesSmooth
            | RefusalReason::BodyHasNoEdges
            | RefusalReason::FilletEdgesOneByOne { .. }
            | RefusalReason::BlendSeamStuck
            | RefusalReason::BlendPastBody { .. }
            | RefusalReason::BlendVolumeWrong { .. }
            | RefusalReason::ShellThicknessOverRound { .. }
            | RefusalReason::ShellOfMultiShellBody { .. }
            | RefusalReason::ShellNotBuilt { .. }
            | RefusalReason::ThickenNotBuilt
            | RefusalReason::PlateNotJoined
            | RefusalReason::DraftFailed { .. }
            | RefusalReason::DraftFaceCannotTilt { .. }
            | RefusalReason::PushCurvedFace
            | RefusalReason::PushNotBuilt { .. }
            | RefusalReason::RemoveFacesNotClosed
            | RefusalReason::RemovedNoFace
            | RefusalReason::PlaneCrossesNoFace
            | RefusalReason::SplitPieceCount { .. }
            | RefusalReason::SolidMissing { .. }
            | RefusalReason::TrimDividesNothing
            | RefusalReason::TrimKeepsNothing
            | RefusalReason::MirrorOfHollowBody
            | RefusalReason::OffsetPastRadius { .. }
            | RefusalReason::SurfaceDoesNotClose { .. }
            | RefusalReason::StitchNothingJoined
            | RefusalReason::PatchBoundaryOpen { .. }
            | RefusalReason::PatchNotBuilt
            | RefusalReason::HelixProfilePastAxis
            | RefusalReason::HelixTooShort
            | RefusalReason::HelixNotBuilt { .. }
            | RefusalReason::TooManyStarts { .. }
            | RefusalReason::RecessNotWider { .. }
            | RefusalReason::TorusThroughItself
            | RefusalReason::NoProfile
            | RefusalReason::ProfileNotClosed
            | RefusalReason::WireVersion { .. }
            | RefusalReason::ProfileCrossesAxis
            | RefusalReason::AxisAcrossProfilePlane
            | RefusalReason::LoftNeedsTwoSections { .. }
            | RefusalReason::SectionNotClosed { .. }
            | RefusalReason::LoftNotBuilt
            | RefusalReason::LoftHolesUnmatched
            | RefusalReason::PathBroken { .. }
            | RefusalReason::SweepNotBuilt
            | RefusalReason::SweepProfileLost
            | RefusalReason::FaceNotAhead
            | RefusalReason::NothingRemoved { .. }
            | RefusalReason::NothingAdded { .. }
            | RefusalReason::NothingInCommon
            | RefusalReason::EmptyResult
            | RefusalReason::BrokenSolid
            | RefusalReason::CornerSetbackNotBuilt { .. }
            | RefusalReason::ChamferMitreNotBuilt
            | RefusalReason::ChordFacesTangent
            | RefusalReason::FilletRadiiAlongOneChain
            | RefusalReason::ChamferSizesAlongOneChain
            | RefusalReason::ChamferReferenceApart { .. }
            | RefusalReason::ChamferAngleOpen { .. }
            | RefusalReason::BlendStopAngleVaries { .. }
            | RefusalReason::FullRoundNotFound
            | RefusalReason::ToleranceOverCeiling { .. }
            | RefusalReason::BodyTooLoose { .. }
            | RefusalReason::MeshNotSewn
            | RefusalReason::MeshNotRecognised { .. }
            | RefusalReason::ShapeBytesUnreadable
            | RefusalReason::NotTessellated
            | RefusalReason::Stopped
            | RefusalReason::KernelFault
            | RefusalReason::HoleWiderThanFace { .. }
            | RefusalReason::AugerOuterNotAboveShaft { .. }
            | RefusalReason::ThreadNotOfFace { .. }
            | RefusalReason::ThreadTooDeep { .. }
            | RefusalReason::ThreadLongerThanFace { .. }
            | RefusalReason::FeatureChangeNotFound => Vec::new(),
        }
    }
}
