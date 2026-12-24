//! The port to the B-rep kernel: traits and typed records only, no kernel and no FFI. Every crate that builds, asks
//! about, tessellates, saves or exchanges an exact body does it through this port; the one implementation is written
//! against it, and nothing above sees it.
//!
//! - [`KernelFactory`] opens a [`KernelSession`] per document with [`KernelSettings`] ([`GeomQuality`],
//!   [`qymcad_threads::ThreadBudget`], [`DiagnosticSink`]). The session owns its shapes; parallel waves move them into
//!   [`Parcel`]s.
//! - [`KernelSession::apply`] is THE build door: a [`BodyOperation`] (target [`BodyKey`], source, [`Work`] with a
//!   named ask record, [`RoleRecipe`], [`Intent`]) lands as [`Landed`] (`body`, `built`, `names`, `notes`, `lines`,
//!   `vertices`: the kernel's own list of [`BodyVertex`]) or is refused with a [`KernelRefusal`] (`op`: [`OpKind`],
//!   `reason`: [`RefusalReason`]). [`KernelSession::trial`] runs the same door and lands nothing.
//! - [`judge_intent`] is the one rule that compares a result with its intent; the implementation calls it.
//! - [`KernelSession::ask`] answers every [`Question`] on copies with the [`Answer`] named after it.
//! - [`NamedAfter`] carries the naming facts as values; the kernel reads names through [`NameLookup`] and never
//!   writes the document's table.
//! - [`KernelSession::read`] and [`KernelSession::write`] exchange exact files as an [`ExactTree`] and an
//!   [`ExportTree`]; they fail with an [`ExchangeError`].
//!
//! Every refusal, note and exchange error implements [`qymcad_phrase::Said`] with an exhaustive match: the port
//! produces catalogue keys and typed arguments, never text.

mod amounts;
mod files;
mod keys;
mod land;
mod naming;
mod ops;
mod port;
mod questions;
mod refused;
mod roles;
mod verdict;

pub use amounts::{PieceCount, SolidIndex, StationCount, Volume};
pub use files::{
    BodyBlob, BodyBlobs, ExactFormat, ExactTree, ExchangeError, ExchangeSource, ExportNode, ExportTree, FaceIndex,
    ImportNode, LengthUnit, NodeIndex, ReadFaceColour, ReadFaceName, ReadSolid, ShapeBytes, SolidOfFile,
    WriteFaceColour,
};
pub use keys::{BodyKey, EntityKey, NodeKey, PartKey};
pub use land::{BodyVertex, Drawn, EdgeEnds, EdgeLine, Landed, LandingNote, MeetingEdge, TrialOutcome, chords_inside};
pub use naming::{
    Absorbed, CutOff, EdgeName, EndFaces, FaceName, FacePair, FaceRole, NameBook, NameId, NameLookup, NameSource,
    NamedAfter, NewName, NoNames, Side, VertexEnd, VertexName,
};
pub use ops::{
    BlendOverflow, BlockSize, BodyOperation, BooleanAsk, ChainReach, ChamferAsk, ChamferCorner, ChamferSize, Combine,
    Continuity, Crossing, DraftAsk, EdgeChamfer, EdgeChoice, EdgeRadius, EdgeSpan, FaceOn, FaceSet, FacesOn,
    FeatureCopy, FeaturePatternAsk, FilletAsk, FilletCorner, FilletPartial, FilletRadius, FilletSection, Hand,
    HelicalAsk, HelixKind, HelixPitch, HelixRun, HoleAsk, HoleDepth, HoleSite, HoleTool, ImportAsk, Joining,
    LayerWalls, LoftAsk, LoftResult, LoftWalls, MeshAsk, MirrorAsk, MirrorKeeps, MirrorOf, MoveAsk, MovedNames,
    OffsetAsk, OpKind, PatchAsk, PatternAsk, PatternJoins, PiecesTaken, PlacedWire, PlateJoin, PrimitiveAsk,
    PrimitiveShape, PrismAsk, PrismReach, Profiles, PushAsk, RadiusAlong, RadiusAt, RadiusTransition, Recess,
    RecogniseAsk, ReferenceFace, ReplaceAsk, RevolveAsk, RevolveTurn, ShellAsk, ShellSide, SiteName, SourceUse,
    SplitAsk, SplitFacesAsk, StitchAsk, SweepAsk, SweepPath, TakeSolidAsk, ThickenAsk, ToolEnds, ToolSpan, TrimAsk,
    UpToWay, Way, Work,
};
pub use port::{
    Diagnostic, DiagnosticSink, Diagnostics, Fineness, GeomQuality, HeldAgain, KernelFactory, KernelSession,
    KernelSettings, MeshStep, NeverStop, Parcel, ParcelAsk, ParcelPlan, Stop,
};
pub use questions::{
    Answer, BodyKind, BodyMarks, BoxReading, Clash, CurvatureStation, EdgeInfo, FaceAxis, FaceCurvature, FaceInfo,
    FaceKinds, FirstLeg, Junction, KindCounts, KindsKept, Lean, MadeFaces, Overlap, PlacedBody, Question,
    RecognisedKinds, RibbonSection, SolidInfo, SurfaceKind, TopologyCount, Validity,
};
pub use refused::{
    BlendEdgeFault, BlendStage, EdgeScope, EdgeTakes, FilletEdgeIssue, HelixStage, InputBody, KernelRefusal, Named,
    OffsetCause, PathFault, PushStage, RecogniseStage, RefusalReason, ShellStage, SizeName, TakesNothing,
};
pub use roles::{ImageNames, PickedBy, PickedEdge, ProfileFrom, RoleRecipe, RoleSources, SideSource};
pub use verdict::{Intent, ToolVolume, VolumeChange, VolumeReading, judge_intent, met_to_a_percent};
