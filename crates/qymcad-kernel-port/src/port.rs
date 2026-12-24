//! The doors of the kernel: the factory that opens a session per document, the session with its one method per job,
//! the settings it is opened with, the stop it listens to, the parcels it splits into for parallel waves, and the sink
//! its developer detail goes to. The one job owned here is "the shape of the port"; nothing in it builds.
//!
//! A session owns its shapes. There is no process-wide gate and no global thread count: the session is the lock (the
//! rebuild holds it behind a mutex per document), the one thread budget comes in [`KernelSettings`] once, and parallel
//! work moves shapes into [`Parcel`]s the session splits off and takes back, so two threads never touch one shape.

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use qymcad_math::{Angle, Length};
use qymcad_mesh::Built;
use qymcad_threads::ThreadBudget;
use serde::{Deserialize, Serialize};

use crate::{
    Answer, BodyBlobs, BodyKey, BodyOperation, Drawn, ExactFormat, ExactTree, ExchangeError, ExchangeSource,
    ExportTree, KernelRefusal, Landed, LengthUnit, NameId, OpKind, Question, RecogniseAsk, RecognisedKinds, ShapeBytes,
    TrialOutcome,
};

/// Opens kernel sessions. The one implementation has no public constructor of its session but this.
pub trait KernelFactory: Send + Sync {
    /// A new session, holding no bodies, working by `settings`.
    fn session(&self, settings: KernelSettings) -> Box<dyn KernelSession>;
}

/// The kernel as one document sees it: the bodies it holds and one door per job.
pub trait KernelSession: Send {
    /// How fine the display meshes this session lays are: the quality it was opened with.
    fn quality(&self) -> GeomQuality;

    /// THE build door: the work at its size; on a refusal of a sized work, the exact limiting construction, then the
    /// step back; the result cleaned and checked; the intent judged by [`crate::judge_intent`]; tessellated; named;
    /// landed as `op.body`. Nothing lands on a refusal.
    ///
    /// # Errors
    ///
    /// The refusal of the work, of the cleaning, or of the intent; [`crate::RefusalReason::Stopped`] when `stop` is
    /// asked on the way.
    fn apply(&mut self, op: &BodyOperation, stop: &dyn Stop) -> Result<Landed, KernelRefusal>;

    /// The same work, steps back, cleaning and intent check, on copies, and nothing landed: what a tool's preview and
    /// a field's check ask, so their answer is the one the node will get.
    ///
    /// # Errors
    ///
    /// The refusal [`KernelSession::apply`] would give.
    fn trial(&self, op: &BodyOperation, stop: &dyn Stop) -> Result<TrialOutcome, KernelRefusal>;

    /// THE question door, always on copies: asking moves nothing.
    ///
    /// # Errors
    ///
    /// [`crate::RefusalReason::BodyNotHeld`] for a body the session does not hold; the kernel's refusal otherwise.
    fn ask(&self, question: &Question) -> Result<Answer, KernelRefusal>;

    /// THE COUNT OF A RECOGNITION AS THE KERNEL BUILDS IT, with nothing landed: the mesh of `ask` recognised in the
    /// rounds that ask the kernel what each face came to, as [`crate::Work::Recognise`] builds it, and the faces of
    /// each kind counted; asked of a session holding no body, so a count of seconds holds no lock of a document.
    ///
    /// # Errors
    ///
    /// [`crate::RefusalReason::Stopped`] when `stop` is asked on the way; the refusal of the recognition otherwise.
    fn recognised_kinds(&self, ask: &RecogniseAsk, stop: &dyn Stop) -> Result<RecognisedKinds, KernelRefusal>;

    /// THE display mesh door: a held body tessellated by [`GeomQuality::deflection`] of the session's quality.
    ///
    /// # Errors
    ///
    /// [`crate::RefusalReason::BodyNotHeld`] or [`crate::RefusalReason::NotTessellated`].
    fn mesh(&self, body: BodyKey) -> Result<Built<NameId>, KernelRefusal>;

    /// THE DRAWING OF A SHAPE NO DOCUMENT HOLDS: `shape` (bytes [`KernelSession::save_bodies`] wrote) read and
    /// tessellated as finely as `fineness` asks, nothing held; asked of a session holding no body, so the drawing of a
    /// copy holds no lock of a document. The same bytes at the same length asked give the same mesh, whatever the
    /// quality of the session. A shape that takes more steps than the kernel tries comes back with how far it strays
    /// ([`Drawn::strays`]), past the length asked.
    ///
    /// # Errors
    ///
    /// [`crate::RefusalReason::ShapeBytesUnreadable`] for bytes of another version or damaged ones;
    /// [`crate::RefusalReason::NotTessellated`] for a shape the kernel could not mesh, and, asked within a length, for
    /// one with a face left without triangles: a cutter let down on it would go through the hole;
    /// [`crate::RefusalReason::NotAboveZero`] for a length that is not above zero; [`crate::RefusalReason::Stopped`]
    /// when `stop` is asked on the way.
    fn drawn(&self, shape: &ShapeBytes, fineness: Fineness, stop: &dyn Stop) -> Result<Drawn, KernelRefusal>;

    /// A HELD BODY HELD UNDER A SECOND KEY as the very same shape: its faces, names and triangles shared, nothing
    /// copied, checked or tessellated. For a node whose body IS another's - an instance of a part, a copy of a pattern
    /// of components, a node that passes its source through: a thousand instances copied, checked and meshed anew took
    /// as long as the parts they repeat. A body standing elsewhere, or named apart, is a [`crate::Work::Move`].
    ///
    /// # Errors
    ///
    /// [`crate::RefusalReason::BodyNotHeld`] for a body the session does not hold.
    fn hold_again(&mut self, again: HeldAgain) -> Result<(), KernelRefusal>;

    /// Forget a body: its node was deleted or rebuilt under another key. Forgetting a body not held changes nothing.
    fn drop_body(&mut self, body: BodyKey);

    /// Split the held bodies into parcels for a parallel wave: the bodies of each group of `plan` move into a session
    /// of its own. Groups whose bodies share a sub-shape are merged into one parcel, so two threads never touch one
    /// shape; the parcels returned may therefore be fewer than the groups asked.
    fn split(&mut self, plan: &ParcelPlan) -> Vec<Parcel>;

    /// Take parcels back: the bodies they were given and every body they built land in this session again.
    fn join(&mut self, done: Vec<Parcel>);

    /// The held bodies as blobs of the one blob version (exact shape and names, no triangulation), for the bundle.
    ///
    /// # Errors
    ///
    /// [`crate::RefusalReason::BodyNotHeld`] for a body not held.
    fn save_bodies(&self, bodies: &[BodyKey]) -> Result<BodyBlobs, KernelRefusal>;

    /// Bodies from blobs, each held under the key it was saved with.
    ///
    /// # Errors
    ///
    /// [`crate::RefusalReason::ShapeBytesUnreadable`] for a blob of another version or a damaged one; nothing is
    /// loaded then.
    fn load_bodies(&mut self, blobs: &BodyBlobs) -> Result<(), KernelRefusal>;

    /// THE import door: an exact file read into its tree, each solid as shape bytes and a display mesh. Nothing is
    /// landed: a solid becomes a body only by [`crate::Work::LandImport`] in a node. `stop` is heard inside the reading
    /// of a STEP file - its text, its records, its solids; of an IGES file between the reading and its solids.
    ///
    /// # Errors
    ///
    /// [`ExchangeError`] when the file is missing, unreadable or empty; [`ExchangeError::Stopped`] when `stop` was
    /// asked.
    fn read(&self, file: &ExchangeSource, format: ExactFormat, stop: &dyn Stop) -> Result<ExactTree, ExchangeError>;

    /// THE exact export door: held bodies in a tree written as the bytes of a file.
    ///
    /// # Errors
    ///
    /// [`ExchangeError`] when the tree is empty, names a body not held, or the writer fails.
    fn write(&self, tree: &ExportTree, format: ExactFormat, unit: LengthUnit) -> Result<Vec<u8>, ExchangeError>;
}

/// A body to hold a second time ([`KernelSession::hold_again`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeldAgain {
    /// The key it is held under besides its own.
    pub body: BodyKey,
    /// The body held.
    pub of: BodyKey,
}

/// What a session is opened with.
#[derive(Clone, Debug)]
pub struct KernelSettings {
    /// How fine the display meshes are.
    pub quality: GeomQuality,
    /// THE thread budget of the program. The kernel sizes its own pool once to [`ThreadBudget::occt_share`] and turns
    /// its parallel algorithms on only under [`ThreadBudget::try_whole`]; parallel waves map their parcels through
    /// [`ThreadBudget::map`]. A budget of one thread keeps every algorithm on the calling thread.
    pub threads: ThreadBudget,
    /// Where developer detail goes.
    pub diagnostics: DiagnosticSink,
    /// A folder of the program's own the kernel may write a file into for the length of one call, for a file OCCT
    /// reads only from a path (IGES): the cache folder of the program's home, set by the application, never the
    /// system's temporary folder. A file written there is deleted on every way out of the call.
    pub scratch: PathBuf,
}

/// How fine display meshes are: the drawing setting of the program a kernel session is opened with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum GeomQuality {
    /// Fast and coarse: rough estimates, heavy assemblies.
    Draft,
    /// The ordinary quality.
    #[default]
    Normal,
    /// Small parts, printing, export to a customer.
    Fine,
}

/// The finest deflection: a tiny part does not become millions of triangles.
const DEFLECTION_MIN: Length = Length::mm(0.002);
/// The coarsest deflection up to a 10 m diagonal: the holes of a large frame stay round.
const DEFLECTION_MAX: Length = Length::mm(1.0);
/// Past a 10 m diagonal the ceiling grows as this share of it: under a fixed 1 mm a ball of r = 100 m came out
/// 1006106 triangles against 1982 for r = 10 mm, a window past 2 GB and over a minute to tessellate.
const DEFLECTION_GROWTH: f64 = 1e-4;
/// The deflection of a body whose box could not be measured.
const DEFLECTION_UNMEASURED: Length = Length::mm(0.5);

impl GeomQuality {
    /// The share of a body's box diagonal its display mesh may stray from the faces. `Normal` is 0.15 per cent, about
    /// 30 segments round a circle spanning the box.
    #[must_use]
    pub const fn share(self) -> f64 {
        match self {
            GeomQuality::Draft => 0.006,
            GeomQuality::Normal => 0.0015,
            GeomQuality::Fine => 0.0004,
        }
    }

    /// THE tessellation rule: the deflection of a body of box diagonal `diagonal`, a share of its size so the
    /// triangle count of a body is about the same at any scale, clamped from below by 0.002 mm and from above by
    /// 1 mm or 1e-4 of the diagonal, whichever is larger. A diagonal that is not a positive number gives 0.5 mm.
    #[must_use]
    pub fn deflection(self, diagonal: Length) -> Length {
        if !diagonal.mm.is_finite() || diagonal.mm <= 0.0 {
            return DEFLECTION_UNMEASURED;
        }
        let ceiling = DEFLECTION_MAX.mm.max(diagonal.mm * DEFLECTION_GROWTH);
        Length::mm((diagonal.mm * self.share()).clamp(DEFLECTION_MIN.mm, ceiling))
    }

    /// The largest turn between the normals of two neighbouring triangles of a face: `Draft` 0.5 rad, `Normal` 0.3,
    /// `Fine` 0.15. It decides a small radius, where the deflection never fires; the kernel lays a round at about half
    /// of it between two nodes - measured on a rod of radius 2 and length 1000: 26, 42 and 84 segments a full turn. A
    /// face the kernel leaves without triangles at 0.15 is tried once more at 0.3: the rounded boss of the frame sample
    /// was left a hole at 0.15.
    #[must_use]
    pub const fn angle(self) -> Angle {
        match self {
            GeomQuality::Draft => Angle::radians(0.5),
            GeomQuality::Normal => Angle::radians(0.3),
            GeomQuality::Fine => Angle::radians(0.15),
        }
    }

    /// THE STEP a body of box diagonal `diagonal` is meshed at: its deflection and the angle of this quality.
    #[must_use]
    pub fn step(self, diagonal: Length) -> MeshStep {
        MeshStep { deflection: self.deflection(diagonal), angle: self.angle() }
    }
}

/// HOW FINE A MESH IS LAID: the largest distance between a face and its triangles and the largest turn between the
/// normals of two neighbouring triangles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeshStep {
    /// The largest distance between a face and its triangles.
    pub deflection: Length,
    /// The largest turn between the normals of neighbouring triangles.
    pub angle: Angle,
}

/// HOW FINELY A SHAPE NO DOCUMENT HOLDS IS DRAWN ([`KernelSession::drawn`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fineness {
    /// As the view draws a body of its size: [`GeomQuality::step`] of the session's quality.
    View,
    /// No point of a triangle farther from its face than this, measured on the triangles laid: what a cutter is let
    /// down on. The deflection the kernel is given is a wish - a ball of R20 asked at 0.02 mm strays 0.041.
    Within(Length),
}

/// A request to stop, shared with whoever started the work. The kernel asks it between the steps of the door and
/// within the long ones: at the steps of OCCT's own progress, and every thousand or so triangles of a mesh.
pub trait Stop: Sync {
    /// Whether a stop was asked.
    fn asked(&self) -> bool;
}

/// A stop that is never asked: for work nobody can cancel (a check, a save).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NeverStop;

impl Stop for NeverStop {
    fn asked(&self) -> bool {
        false
    }
}

/// Developer detail of one refusal: the operation, the step inside the kernel, and what the kernel said, untranslated.
/// It goes to the problem report and the journal, never to the person's window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// The operation.
    pub op: OpKind,
    /// The step inside the kernel, such as `fillet/build`.
    pub step: &'static str,
    /// What the kernel said.
    pub detail: String,
}

/// What receives diagnostics.
pub trait Diagnostics: Send + Sync {
    /// Take one diagnostic.
    fn note(&self, diagnostic: Diagnostic);
}

/// The sink the session writes developer detail into, in place of standard error and environment switches.
#[derive(Clone)]
pub struct DiagnosticSink {
    sink: Option<Arc<dyn Diagnostics>>,
}

impl DiagnosticSink {
    /// A sink writing into `sink`.
    #[must_use]
    pub fn new(sink: Arc<dyn Diagnostics>) -> DiagnosticSink {
        DiagnosticSink { sink: Some(sink) }
    }

    /// A sink that keeps nothing: for checks that read only the typed refusals.
    #[must_use]
    pub const fn silent() -> DiagnosticSink {
        DiagnosticSink { sink: None }
    }

    /// Hand one diagnostic to the sink.
    pub fn note(&self, diagnostic: Diagnostic) {
        if let Some(sink) = &self.sink {
            sink.note(diagnostic);
        }
    }
}

impl fmt::Debug for DiagnosticSink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DiagnosticSink").finish_non_exhaustive()
    }
}

/// The bodies one parcel of a wave needs: what its nodes read.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ParcelAsk {
    /// The bodies.
    pub bodies: Vec<BodyKey>,
}

/// How the rebuild wants the held bodies divided for one wave.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ParcelPlan {
    /// One group per parcel asked.
    pub parcels: Vec<ParcelAsk>,
}

/// A session of its own holding the bodies of one parcel and nothing else, for a thread of a wave. Its nodes run
/// [`KernelSession::apply`] on it; [`KernelSession::join`] takes it back.
pub struct Parcel {
    session: Box<dyn KernelSession>,
    bodies: Vec<BodyKey>,
}

impl Parcel {
    /// A parcel of `session`, holding `bodies`. Made by the implementation's [`KernelSession::split`].
    #[must_use]
    pub fn new(session: Box<dyn KernelSession>, bodies: Vec<BodyKey>) -> Parcel {
        Parcel { session, bodies }
    }

    /// The bodies it was given.
    #[must_use]
    pub fn bodies(&self) -> &[BodyKey] {
        &self.bodies
    }

    /// The session to run the parcel's nodes on.
    pub fn session(&mut self) -> &mut dyn KernelSession {
        self.session.as_mut()
    }

    /// The session, for the implementation's [`KernelSession::join`].
    #[must_use]
    pub fn into_session(self) -> Box<dyn KernelSession> {
        self.session
    }
}

impl fmt::Debug for Parcel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Parcel").field("bodies", &self.bodies).finish_non_exhaustive()
    }
}
