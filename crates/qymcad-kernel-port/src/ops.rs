//! The one build request of the port: [`BodyOperation`], its [`Work`] (every operation the kernel performs, each
//! with a named ask record), the kind each work is told under ([`OpKind`]) and how a tool meets its source body
//! ([`Combine`]). The one job owned here is "say what to build"; how it is built is the implementation's.
//!
//! There is one variant per job and no superseded family: an extrusion of one region and of many, a hole and many
//! holes, a mirror about a base plane and about any plane are each one variant. Codes that were bare integers (the
//! boolean `0/1/2`, the axis `0/1`, the chamfer mode, the helix mode) are enums with named variants, so a swapped
//! code does not compile.

mod blend;
mod copies;
mod faces;
mod profile;
mod solids;

pub use blend::{
    BlendOverflow, ChainReach, ChamferAsk, ChamferCorner, ChamferSize, EdgeChamfer, EdgeChoice, EdgeRadius, EdgeSpan,
    FilletAsk, FilletCorner, FilletPartial, FilletRadius, FilletSection, RadiusAlong, RadiusAt, RadiusTransition,
    ReferenceFace,
};
pub use copies::{
    BooleanAsk, FeatureCopy, FeaturePatternAsk, ImportAsk, MeshAsk, MirrorAsk, MirrorKeeps, MirrorOf, MoveAsk,
    MovedNames, PatternAsk, PatternJoins, PiecesTaken, RecogniseAsk, SplitAsk, TakeSolidAsk,
};
pub use faces::{
    Continuity, DraftAsk, FaceSet, OffsetAsk, PatchAsk, PlateJoin, PushAsk, ReplaceAsk, ShellAsk, ShellSide,
    SplitFacesAsk, StitchAsk, ThickenAsk, TrimAsk,
};
pub use profile::{
    Crossing, FaceOn, FacesOn, LayerWalls, LoftAsk, LoftResult, LoftWalls, PlacedWire, PrismAsk, PrismReach, Profiles,
    RevolveAsk, RevolveTurn, SweepAsk, SweepPath, ToolEnds, ToolSpan, UpToWay, Way,
};
pub use solids::{
    BlockSize, Hand, HelicalAsk, HelixKind, HelixPitch, HelixRun, HoleAsk, HoleDepth, HoleSite, HoleTool, PrimitiveAsk,
    PrimitiveShape, Recess, SiteName,
};

use qymcad_phrase::{Phrase, key};

use crate::{BodyKey, Intent, RefusalReason, RoleRecipe};

/// How a boolean meets the body it works on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Joining {
    /// United with it.
    Add,
    /// Taken out of it.
    Cut,
    /// What the two have in common is kept.
    Intersect,
}

/// How the tool of a profile operation or a primitive meets the source body.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Combine {
    /// The tool is the body; there is no source.
    NewBody,
    /// United with the source.
    Add,
    /// Taken out of the source.
    Cut,
    /// What the tool and the source have in common is kept.
    Intersect,
}

impl Combine {
    /// The boolean with the source, or `None` for a new body.
    #[must_use]
    pub const fn joining(self) -> Option<Joining> {
        match self {
            Combine::NewBody => None,
            Combine::Add => Some(Joining::Add),
            Combine::Cut => Some(Joining::Cut),
            Combine::Intersect => Some(Joining::Intersect),
        }
    }

    /// Whether the operation reads a source body.
    #[must_use]
    pub const fn source(self) -> SourceUse {
        match self {
            Combine::NewBody => SourceUse::None,
            Combine::Add | Combine::Cut | Combine::Intersect => SourceUse::Reads,
        }
    }
}

/// Whether a work reads a source body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceUse {
    /// It reads [`BodyOperation::source`]; none given is refused.
    Reads,
    /// It makes a body from nothing; a source given is refused, never ignored.
    None,
}

/// Every operation the kernel performs.
#[derive(Clone, Debug, PartialEq)]
pub enum Work {
    /// Regions pushed along the normal of their plane.
    Prism(PrismAsk),
    /// Regions turned about an axis.
    Revolve(RevolveAsk),
    /// Regions carried along a path.
    Sweep(SweepAsk),
    /// A surface or solid through sections.
    Loft(LoftAsk),
    /// A block, cylinder, sphere, cone or torus.
    Primitive(PrimitiveAsk),
    /// Edges rounded.
    Fillet(FilletAsk),
    /// Edges bevelled.
    Chamfer(ChamferAsk),
    /// Holes drilled at sites.
    Hole(HoleAsk),
    /// A helical groove or rib.
    Helical(HelicalAsk),
    /// The body hollowed.
    Shell(ShellAsk),
    /// A face made a plate.
    Thicken(ThickenAsk),
    /// Faces tilted.
    Draft(DraftAsk),
    /// A face pushed along its normal.
    PushFace(PushAsk),
    /// Faces removed and the neighbours extended to close the body.
    RemoveFaces(FaceSet),
    /// Faces split by a plane, the body staying one.
    SplitFaces(SplitFacesAsk),
    /// The body split by a plane into ordered solids.
    SplitBody(SplitAsk),
    /// Copies of the body united.
    Pattern(PatternAsk),
    /// What features did to a body repeated at other places on it.
    FeaturePattern(FeaturePatternAsk),
    /// The body mirrored.
    Mirror(MirrorAsk),
    /// The body moved.
    Move(MoveAsk),
    /// The body trimmed by a tool, one side kept.
    Trim(TrimAsk),
    /// Faces copied into a sheet.
    CopyFaces(FaceSet),
    /// Faces offset into a sheet.
    OffsetFaces(OffsetAsk),
    /// A surface spanned over edges.
    Patch(PatchAsk),
    /// Faces replaced by a sheet.
    ReplaceFaces(ReplaceAsk),
    /// Sheets stitched into one.
    Stitch(StitchAsk),
    /// A boolean of two held bodies.
    Boolean(BooleanAsk),
    /// One solid of several taken as a body.
    TakeSolid(TakeSolidAsk),
    /// A mesh made a body of flat faces.
    FromMesh(MeshAsk),
    /// A mesh recognised into exact surfaces.
    Recognise(RecogniseAsk),
    /// An imported solid landed.
    LandImport(ImportAsk),
}

impl Work {
    /// The kind this work is told under: in a refusal, in a diagnostic, in the name of a step.
    #[must_use]
    pub fn kind(&self) -> OpKind {
        match self {
            Work::Prism(_) => OpKind::Prism,
            Work::Revolve(_) => OpKind::Revolve,
            Work::Sweep(_) => OpKind::Sweep,
            Work::Loft(_) => OpKind::Loft,
            Work::Primitive(_) => OpKind::Primitive,
            Work::Fillet(_) => OpKind::Fillet,
            Work::Chamfer(_) => OpKind::Chamfer,
            Work::Hole(_) => OpKind::Hole,
            Work::Helical(_) => OpKind::Helical,
            Work::Shell(_) => OpKind::Shell,
            Work::Thicken(_) => OpKind::Thicken,
            Work::Draft(_) => OpKind::Draft,
            Work::PushFace(_) => OpKind::PushFace,
            Work::RemoveFaces(_) => OpKind::RemoveFaces,
            Work::SplitFaces(_) => OpKind::SplitFaces,
            Work::SplitBody(_) => OpKind::SplitBody,
            Work::Pattern(_) => OpKind::Pattern,
            Work::FeaturePattern(_) => OpKind::FeaturePattern,
            Work::Mirror(_) => OpKind::Mirror,
            Work::Move(_) => OpKind::Move,
            Work::Trim(_) => OpKind::Trim,
            Work::CopyFaces(_) => OpKind::CopyFaces,
            Work::OffsetFaces(_) => OpKind::OffsetFaces,
            Work::Patch(_) => OpKind::Patch,
            Work::ReplaceFaces(_) => OpKind::ReplaceFaces,
            Work::Stitch(_) => OpKind::Stitch,
            Work::Boolean(_) => OpKind::Boolean,
            Work::TakeSolid(_) => OpKind::TakeSolid,
            Work::FromMesh(_) => OpKind::FromMesh,
            Work::Recognise(_) => OpKind::Recognise,
            Work::LandImport(_) => OpKind::LandImport,
        }
    }

    /// Whether this work reads a source body.
    #[must_use]
    pub fn source(&self) -> SourceUse {
        match self {
            Work::Prism(PrismAsk { combine, .. })
            | Work::Revolve(RevolveAsk { combine, .. })
            | Work::Sweep(SweepAsk { combine, .. })
            | Work::Primitive(PrimitiveAsk { combine, .. })
            | Work::Loft(LoftAsk { result: LoftResult::Solid { combine }, .. }) => combine.source(),
            Work::Loft(LoftAsk { result: LoftResult::Surface, .. })
            | Work::Stitch(_)
            | Work::FromMesh(_)
            | Work::Recognise(_)
            | Work::LandImport(_) => SourceUse::None,
            Work::Fillet(_)
            | Work::Chamfer(_)
            | Work::Hole(_)
            | Work::Helical(_)
            | Work::Shell(_)
            | Work::Thicken(_)
            | Work::Draft(_)
            | Work::PushFace(_)
            | Work::RemoveFaces(_)
            | Work::SplitFaces(_)
            | Work::SplitBody(_)
            | Work::Pattern(_)
            | Work::FeaturePattern(_)
            | Work::Mirror(_)
            | Work::Move(_)
            | Work::Trim(_)
            | Work::CopyFaces(_)
            | Work::OffsetFaces(_)
            | Work::Patch(_)
            | Work::ReplaceFaces(_)
            | Work::Boolean(_)
            | Work::TakeSolid(_) => SourceUse::Reads,
        }
    }
}

/// What the kernel was doing when it refused: one kind per [`Work`] variant, and the kinds of the other doors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum OpKind {
    /// [`Work::Prism`].
    Prism,
    /// [`Work::Revolve`].
    Revolve,
    /// [`Work::Sweep`].
    Sweep,
    /// [`Work::Loft`].
    Loft,
    /// [`Work::Primitive`].
    Primitive,
    /// [`Work::Fillet`].
    Fillet,
    /// [`Work::Chamfer`].
    Chamfer,
    /// [`Work::Hole`].
    Hole,
    /// [`Work::Helical`].
    Helical,
    /// [`Work::Shell`].
    Shell,
    /// [`Work::Thicken`].
    Thicken,
    /// [`Work::Draft`].
    Draft,
    /// [`Work::PushFace`].
    PushFace,
    /// [`Work::RemoveFaces`].
    RemoveFaces,
    /// [`Work::SplitFaces`].
    SplitFaces,
    /// [`Work::SplitBody`].
    SplitBody,
    /// [`Work::Pattern`].
    Pattern,
    /// [`Work::FeaturePattern`].
    FeaturePattern,
    /// [`Work::Mirror`].
    Mirror,
    /// [`Work::Move`].
    Move,
    /// [`Work::Trim`].
    Trim,
    /// [`Work::CopyFaces`].
    CopyFaces,
    /// [`Work::OffsetFaces`].
    OffsetFaces,
    /// [`Work::Patch`].
    Patch,
    /// [`Work::ReplaceFaces`].
    ReplaceFaces,
    /// [`Work::Stitch`].
    Stitch,
    /// [`Work::Boolean`].
    Boolean,
    /// [`Work::TakeSolid`].
    TakeSolid,
    /// [`Work::FromMesh`].
    FromMesh,
    /// [`Work::Recognise`].
    Recognise,
    /// [`Work::LandImport`].
    LandImport,
    /// A question ([`crate::KernelSession::ask`]).
    Ask,
    /// A display mesh ([`crate::KernelSession::mesh`]).
    Tessellate,
    /// Bodies saved into blobs ([`crate::KernelSession::save_bodies`]).
    SaveBodies,
    /// Bodies loaded from blobs ([`crate::KernelSession::load_bodies`]).
    LoadBodies,
    /// The process set up and the build of the kernel checked, before any session is opened.
    ProcessStart,
    /// An exact file read ([`crate::KernelSession::read`]).
    ExchangeRead,
    /// An exact file written ([`crate::KernelSession::write`]).
    ExchangeWrite,
}

impl OpKind {
    /// The kinds of every [`Work`] variant, in the order of the enum.
    pub const BUILDS: &'static [OpKind] = &[
        OpKind::Prism,
        OpKind::Revolve,
        OpKind::Sweep,
        OpKind::Loft,
        OpKind::Primitive,
        OpKind::Fillet,
        OpKind::Chamfer,
        OpKind::Hole,
        OpKind::Helical,
        OpKind::Shell,
        OpKind::Thicken,
        OpKind::Draft,
        OpKind::PushFace,
        OpKind::RemoveFaces,
        OpKind::SplitFaces,
        OpKind::SplitBody,
        OpKind::Pattern,
        OpKind::FeaturePattern,
        OpKind::Mirror,
        OpKind::Move,
        OpKind::Trim,
        OpKind::CopyFaces,
        OpKind::OffsetFaces,
        OpKind::Patch,
        OpKind::ReplaceFaces,
        OpKind::Stitch,
        OpKind::Boolean,
        OpKind::TakeSolid,
        OpKind::FromMesh,
        OpKind::Recognise,
        OpKind::LandImport,
    ];

    /// The name of the operation for the person, nested into the phrase of a refusal.
    #[must_use]
    pub fn name(self) -> Phrase {
        Phrase::new(match self {
            OpKind::Prism => key!("kernel-op-prism"),
            OpKind::Revolve => key!("kernel-op-revolve"),
            OpKind::Sweep => key!("kernel-op-sweep"),
            OpKind::Loft => key!("kernel-op-loft"),
            OpKind::Primitive => key!("kernel-op-primitive"),
            OpKind::Fillet => key!("kernel-op-fillet"),
            OpKind::Chamfer => key!("kernel-op-chamfer"),
            OpKind::Hole => key!("kernel-op-hole"),
            OpKind::Helical => key!("kernel-op-helical"),
            OpKind::Shell => key!("kernel-op-shell"),
            OpKind::Thicken => key!("kernel-op-thicken"),
            OpKind::Draft => key!("kernel-op-draft"),
            OpKind::PushFace => key!("kernel-op-push-face"),
            OpKind::RemoveFaces => key!("kernel-op-remove-faces"),
            OpKind::SplitFaces => key!("kernel-op-split-faces"),
            OpKind::SplitBody => key!("kernel-op-split-body"),
            OpKind::Pattern => key!("kernel-op-pattern"),
            OpKind::FeaturePattern => key!("kernel-op-feature-pattern"),
            OpKind::Mirror => key!("kernel-op-mirror"),
            OpKind::Move => key!("kernel-op-move"),
            OpKind::Trim => key!("kernel-op-trim"),
            OpKind::CopyFaces => key!("kernel-op-copy-faces"),
            OpKind::OffsetFaces => key!("kernel-op-offset-faces"),
            OpKind::Patch => key!("kernel-op-patch"),
            OpKind::ReplaceFaces => key!("kernel-op-replace-faces"),
            OpKind::Stitch => key!("kernel-op-stitch"),
            OpKind::Boolean => key!("kernel-op-boolean"),
            OpKind::TakeSolid => key!("kernel-op-take-solid"),
            OpKind::FromMesh => key!("kernel-op-from-mesh"),
            OpKind::Recognise => key!("kernel-op-recognise"),
            OpKind::LandImport => key!("kernel-op-land-import"),
            OpKind::Ask => key!("kernel-op-ask"),
            OpKind::Tessellate => key!("kernel-op-tessellate"),
            OpKind::SaveBodies => key!("kernel-op-save-bodies"),
            OpKind::LoadBodies => key!("kernel-op-load-bodies"),
            OpKind::ProcessStart => key!("kernel-op-process-start"),
            OpKind::ExchangeRead => key!("kernel-op-exchange-read"),
            OpKind::ExchangeWrite => key!("kernel-op-exchange-write"),
        })
    }
}

/// THE build request: which body the result becomes, which held body it reads, the work, what the faces it makes are
/// named after, and what it is meant to do to the volume. The door compares the landed result with `intent` by one
/// rule ([`crate::judge_intent`]), so "a cut that removed nothing" is a refusal for every operation alike.
///
/// Two operations are equal when they ask the same work of the same bodies under the same names: what a trial is kept
/// by. There is no hash, as the work holds lengths and angles as `f64`.
#[derive(Clone, Debug, PartialEq)]
pub struct BodyOperation {
    /// The body the result lands as.
    pub body: BodyKey,
    /// The held body the work reads, when it reads one.
    pub source: Option<BodyKey>,
    /// The work.
    pub work: Work,
    /// What the faces it makes are named after.
    pub roles: RoleRecipe,
    /// What it is meant to do.
    pub intent: Intent,
}

impl BodyOperation {
    /// Whether the source agrees with the work: a work that reads a body has one, a work that makes a body from
    /// nothing has none. The implementation asks this first, before any work.
    ///
    /// # Errors
    ///
    /// [`RefusalReason::NeedsSourceBody`] when the work reads a body and none is given; [`RefusalReason::SourceUnused`]
    /// when the work makes a body from nothing and a source is given.
    pub fn source_check(&self) -> Result<(), RefusalReason> {
        match (self.work.source(), self.source) {
            (SourceUse::Reads, Some(_)) | (SourceUse::None, None) => Ok(()),
            (SourceUse::Reads, None) => Err(RefusalReason::NeedsSourceBody),
            (SourceUse::None, Some(_)) => Err(RefusalReason::SourceUnused),
        }
    }
}
