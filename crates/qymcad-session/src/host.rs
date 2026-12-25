//! The host of one open document: everything that belongs to it and to nothing else.
//!
//! The history, the derived data and the scheduler that keeps it following the head, the document's kernel session
//! behind its lock, the trials of its tools, its file state and autosave clock, the active context, the selection and
//! the view. A New, an Open or a template replaces the whole host at once, so nothing of the previous document - a
//! memo, a shape in the kernel, a selection, a context, a pending trial, a step - can reach the next one. Reported
//! behaviour: after New the previous document's faces, shapes, rebuild flags and parameters stayed in the window while
//! the ids of the new document started again from one.
//!
//! A document opened with the cache of its bundle starts from the derived data the cache holds and the shapes it
//! saved, each loaded into the kernel only when something wants it: nothing is rebuilt when the cache covers every
//! node. A change of the program's mesh density opens a kernel session of the new density, and the next rebuild
//! builds every body into it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use qymcad_doc::{ConnectorAnchor, DocKey, DocRev, DocState, GestureId, History, Id, MateKind, SketchRec, StepId};
use qymcad_jobs::JobId;
use qymcad_kernel_port::{BodyBlobs, DiagnosticSink, GeomQuality, KernelFactory, KernelSettings};
use qymcad_ops::ContextPath;
use qymcad_rebuild::{BodyKey, Derived, FreedomMemo, InterferenceMemo, KernelHost, Rebuilder};
use qymcad_select::Selection;
use qymcad_settings::{AutosaveEvery, MeshDensity};
use qymcad_threads::ThreadBudget;
use qymcad_view::{View, ViewState};

use crate::autosave::{Autosaver, Dirty};
use crate::drawings::DrawingsSeat;
use crate::export::ExportAsk;
use crate::import::PendingLanding;
use crate::kinds::KindsSeat;
use crate::pieces::FilePieces;
use crate::probe::{Stamp, TrialDesk};

/// The revision last written, loaded or created: the document is dirty exactly when its head is another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavedMark {
    /// The key of that revision; `None` for work no file holds (an autosave taken back).
    key: Option<DocKey>,
}

impl SavedMark {
    /// The mark of the revision of `key`.
    #[must_use]
    pub fn of(key: DocKey) -> SavedMark {
        SavedMark { key: Some(key) }
    }

    /// The mark of work no file holds: dirty until it is saved.
    #[must_use]
    pub fn never() -> SavedMark {
        SavedMark { key: None }
    }

    /// The key of the revision marked.
    #[must_use]
    pub fn key(self) -> Option<DocKey> {
        self.key
    }

    /// Whether a head of `head` is the revision marked.
    #[must_use]
    pub fn dirty_for(self, head: DocKey) -> Dirty {
        if self.key == Some(head) { Dirty::Clean } else { Dirty::Changed }
    }
}

/// The file state of the open document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocFile {
    /// The file the document is saved to; `None` for a document never saved.
    pub path: Option<PathBuf>,
    /// The revision last written, loaded or created.
    pub saved: SavedMark,
    /// The folder the last export of this document went to.
    pub export_folder: Option<PathBuf>,
    /// The build that wrote the file last, as its stamp says: the file opened, or this program once it saved it;
    /// `None` for a document never written. The properties of the document show it, as released.
    pub saved_by: Option<qymcad_doc::Producer>,
}

/// The gesture open on the history, with what its request is and what its last update made.
#[derive(Clone, Debug)]
pub(crate) struct OpenGesture {
    pub(crate) id: GestureId,
    /// The kind of change of its request: a topology change revalidates the selection when it finishes.
    pub(crate) effect: qymcad_ops::OpEffect,
    pub(crate) made: Vec<qymcad_doc::AnyId>,
    /// Whose gesture it is.
    pub(crate) of: GestureOf,
    /// Which revision its frames apply its request to.
    pub(crate) frames: Frames,
    /// What a drag of sketch points holds from frame to frame, once its first frame that follows the frame before
    /// ran ([`qymcad_ops::DragHold`]).
    pub(crate) hold: Option<qymcad_ops::DragHold>,
    /// The turn or the scale held and not written, while what it takes goes by itself.
    pub(crate) transformed: Option<Transformed>,
    /// What a trim led along a trail holds from frame to frame, once its first frame cut ([`qymcad_ops::TrimHold`]).
    pub(crate) trimmed: Option<qymcad_ops::TrimHold>,
    /// What shows each frame: the assembly solved in the frame, or a run of the rebuild ([`qymcad_ops::SolveOf`]).
    pub(crate) solve: qymcad_ops::SolveOf,
    /// The derived data when it began: the facts a tool reads while its frames are solved in the frame.
    pub(crate) began: Arc<Derived>,
    /// Whether the rows of the document are read again for its frames ([`qymcad_ops::RowsDuring`]).
    pub(crate) rows: qymcad_ops::RowsDuring,
}

/// A turn or a scale of curves held by its gesture: drawn as it would land, written once when the gesture is let go.
#[derive(Clone, Debug)]
pub(crate) struct Transformed {
    /// The request of the last frame.
    pub(crate) request: qymcad_ops::OpRequest,
    /// What it carries and where.
    pub(crate) carried: qymcad_ops::CarriedSketch,
}

/// Which revision the frames of a gesture apply its request to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Frames {
    /// The revision the gesture began on.
    FromStart,
    /// The revision of the frame before, written by the hold of the gesture ([`qymcad_doc::History::gesture_hold`]):
    /// the finish makes what the frames left provisional final.
    Following,
}

/// Whose gesture is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GestureOf {
    /// A tool's: a drag, a value tried while typed. Anything else that moves the history finishes it as a step.
    Tool,
    /// The preview of a file waiting for its answer: anything else that moves the history drops it, and the file
    /// keeps waiting, so a landing never becomes a step the person did not answer.
    Landing,
}

/// The ids of the jobs started for this host, so a landing of a job of a host already replaced is dropped.
#[derive(Clone, Debug, Default)]
pub(crate) struct HostJobs {
    /// Rebuilds, each with the revision shown when it started: the revision it derives.
    pub(crate) rebuilds: BTreeMap<JobId, DocRev>,
    /// Saves of this document (not templates), each with the file it writes: a Save asked while a Save As runs goes to
    /// that file, as the released program took the path at once.
    pub(crate) saves: BTreeMap<JobId, PathBuf>,
    /// Templates written from it.
    pub(crate) templates: BTreeSet<JobId>,
    /// Autosaves.
    pub(crate) autosaves: BTreeSet<JobId>,
    /// Files read for an import.
    pub(crate) imports: BTreeSet<JobId>,
    /// Exports of bodies and sketches.
    pub(crate) exports: BTreeSet<JobId>,
    /// Parts saved into the library and parts read from it.
    pub(crate) library: BTreeSet<JobId>,
}

impl HostJobs {
    /// Forgets the job `id` among the saves, the templates, the autosaves, the imports, the exports and the jobs of the
    /// library, in that order; whether one of them held it.
    pub(crate) fn forget(&mut self, id: JobId) -> bool {
        self.saves.remove(&id).is_some()
            || self.templates.remove(&id)
            || self.autosaves.remove(&id)
            || self.imports.remove(&id)
            || self.exports.remove(&id)
            || self.library.remove(&id)
    }
}

/// What the cache section of an opened bundle gave: the derived data of the document and the shapes of its bodies.
pub(crate) struct OpenedCache {
    /// The derived data, of no revision until the scheduler follows the first head.
    pub(crate) derived: Derived,
    /// The shapes the bundle saved.
    pub(crate) blobs: BodyBlobs,
    /// Whether the derived data stands for the document, or only shows it until the rebuild lands.
    pub(crate) stands: CacheStands,
}

/// What the derived data a document opened with stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CacheStands {
    /// The whole derivation of the document: the cache of this build.
    Whole,
    /// The bodies a file of an earlier schema kept, shown until the first rebuild lands: the document is not derived.
    UntilRebuilt,
}

/// What a new host is made of.
pub(crate) struct Made {
    /// The history of the document.
    pub(crate) history: History,
    /// The context it opens in.
    pub(crate) context: ContextPath,
    /// Its file state.
    pub(crate) file: DocFile,
    /// The cache it was opened with, if any.
    pub(crate) cache: Option<OpenedCache>,
}

/// What every host is made with.
pub(crate) struct HostEnv<'a> {
    /// The kernel factory of the program.
    pub(crate) kernels: &'a dyn KernelFactory,
    /// The program's thread budget.
    pub(crate) threads: &'a ThreadBudget,
    /// The view a document opens with.
    pub(crate) view: View,
    /// Where the kernel's developer detail goes.
    pub(crate) diagnostics: DiagnosticSink,
    /// The program's cache folder, for the kernel's one-call files.
    pub(crate) scratch: PathBuf,
    /// How often the autosave is written.
    pub(crate) autosave: AutosaveEvery,
    /// How finely bodies are drawn.
    pub(crate) density: MeshDensity,
    /// Now.
    pub(crate) now: Instant,
    /// The sketches the session's settle leaves standing solved, read by the rebuild's copies.
    pub(crate) marks: qymcad_ops::SolvedMarks,
}

impl HostEnv<'_> {
    /// A kernel session at the program's mesh density for one document.
    pub(crate) fn kernel(&self) -> KernelHost {
        KernelHost::new(self.kernels.session(self.kernel_settings()))
    }

    /// What every kernel session of the program is opened with: the quality of the mesh density, the threads, where
    /// the kernel's developer detail goes, the cache folder.
    pub(crate) fn kernel_settings(&self) -> KernelSettings {
        KernelSettings {
            quality: kernel_quality(self.density),
            threads: self.threads.clone(),
            diagnostics: self.diagnostics.clone(),
            scratch: self.scratch.clone(),
        }
    }
}

/// The host of one open document.
pub(crate) struct DocHost {
    pub(crate) history: History,
    pub(crate) derived: Arc<Derived>,
    pub(crate) rebuilder: Rebuilder,
    pub(crate) kernel: KernelHost,
    /// The clashes of the assemblies measured by the kernel, each for the revision it was measured at.
    pub(crate) clashes: Arc<Mutex<InterferenceMemo>>,
    /// The freedoms of the components counted over the stack of joints, for the revision they were counted at.
    pub(crate) freedoms: Arc<Mutex<FreedomMemo>>,
    /// The counts of surfaces of mesh bodies asked by the tools, started by the tick.
    pub(crate) kinds: Arc<Mutex<KindsSeat>>,
    /// The drawings of the copies the add-ons keep, asked by the view and started by the tick.
    pub(crate) drawings: Arc<Mutex<DrawingsSeat>>,
    /// The values the add-ons derive, asked by the view and started by the tick.
    pub(crate) add_on_values: Arc<Mutex<crate::derived::DerivedSeat>>,
    /// The shapes the bundle saved, kept to be written again into the next save for bodies not loaded since.
    pub(crate) blobs: Arc<BodyBlobs>,
    pub(crate) file: DocFile,
    pub(crate) autosave: Autosaver,
    pub(crate) context: ContextPath,
    /// The context each step of the document stood in ([`crate::stood`]).
    pub(crate) stood: BTreeMap<StepId, crate::stood::Stood>,
    pub(crate) selection: Selection,
    /// The items the person showed or hid by their ticks in the tree (a sketch): view state of this document, not
    /// saved, gone with the document when another one opens.
    pub(crate) hand: Vec<qymcad_scene::HandShown>,
    pub(crate) view: ViewState,
    pub(crate) trials: TrialDesk,
    pub(crate) jobs: HostJobs,
    pub(crate) gesture: Option<OpenGesture>,
    /// Autosave folders of other runs this document was taken back from: removed when it is saved or discarded.
    pub(crate) recovered_from: Vec<PathBuf>,
    /// A save asked while another save of this document runs: started when that one lands, so two writes of one file
    /// never run at once.
    pub(crate) queued: Option<QueuedSave>,
    /// A file read and waiting for the person's answer before it lands.
    pub(crate) pending: Option<PendingLanding>,
    /// An export waiting for the derived data of the head, or for shapes to come into the session.
    pub(crate) waiting_export: Option<ExportAsk>,
    /// The revision of the head whose rebuild may lay the projections of its sketches ([`crate::lay`]): a head an
    /// edit, a gesture or the fold of a sketch made, one undo or redo brought back, or the head the document opened
    /// with. The lay clears it, so it never runs for its own write; a gesture dropped by undo moves no step and leaves
    /// it.
    pub(crate) lay_for: Option<DocRev>,
    /// The sketch opened whose sheet waits for its plane: a sketch just made is opened before the rebuild has placed
    /// it, and the view goes flat when the rebuild lands with the plane.
    pub(crate) sheet_wanted: Option<Id<SketchRec>>,
    /// The frame the add-on worked in seats its view in ([`crate::SectionView::Seated`]); `None` for the frame of the
    /// component worked in.
    pub(crate) section_seat: Option<qymcad_math::Placement>,
    /// The key of the last revision a rebuild derived to its end: an edit on top of it whose rebuild is stopped by the
    /// person, or unwinds, is taken back ([`crate::rollback`]).
    pub(crate) computed: Option<DocKey>,
    /// The key derived to its end before `computed`: what a lay written into the step on top goes back to, where the
    /// step was made on it.
    pub(crate) computed_before: Option<DocKey>,
    /// What opening the file said it left out: listed among the faults while this document is open.
    pub(crate) opened: Vec<qymcad_notice::Notice>,
}

/// A save waiting for the save before it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct QueuedSave {
    /// Where.
    pub(crate) path: PathBuf,
    /// A project or a template.
    pub(crate) kind: qymcad_io::BundleKind,
}

/// The kernel's quality of the program's mesh density.
pub(crate) fn kernel_quality(density: MeshDensity) -> GeomQuality {
    match density {
        MeshDensity::Draft => GeomQuality::Draft,
        MeshDensity::Normal => GeomQuality::Normal,
        MeshDensity::Fine => GeomQuality::Fine,
    }
}

impl DocHost {
    /// After the head was written into without a step ([`History::fill`]) from `was`: a file that held `was` holds the
    /// head, whose write a rebuild of that file makes again.
    pub(crate) fn saved_follows(&mut self, was: &DocState) {
        if self.file.saved.key() == Some(was.key) {
            self.file.saved = SavedMark::of(self.history.head().key);
        }
    }

    /// The head was derived to its end.
    pub(crate) fn derived_to_the_end(&mut self) {
        let head = self.history.head().key;
        if self.computed != Some(head) {
            self.computed_before = self.computed.replace(head);
        }
    }

    /// What the cache section of a save or an autosave of the head is written from.
    pub(crate) fn cache_work(&self) -> crate::filejobs::CacheWork {
        let derived = Arc::clone(&self.derived);
        crate::filejobs::CacheWork { derived, kernel: self.kernel.clone(), blobs: Arc::clone(&self.blobs) }
    }

    /// A host for `made`: a kernel session of its own, an empty memo, nothing selected, the opening view; the
    /// scheduler follows the head at once.
    pub(crate) fn new(made: Made, env: &HostEnv<'_>) -> DocHost {
        let Made { history, context, file, cache } = made;
        let kernel = env.kernel();
        let OpenedCache { derived: memo, blobs, stands } = cache.unwrap_or_else(|| OpenedCache {
            derived: Derived::empty(),
            blobs: BodyBlobs { blobs: Vec::new() },
            stands: CacheStands::Whole,
        });
        // the bodies a file of an earlier schema kept are measured before the document is rebuilt on opening: a body
        // this build makes otherwise says so at its node
        let saved = (stands == CacheStands::UntilRebuilt).then(|| qymcad_rebuild::SavedBodies::of(&memo));
        let mut rebuilder = Rebuilder::new(env.threads.clone(), Arc::new(FilePieces::default()), memo);
        rebuilder.keep_blobs(blobs.clone());
        rebuilder.read_marks(env.marks.clone());
        // the bodies a file of an earlier schema kept are shown, never built on: its first run starts from nothing, as
        // a file opened with nothing to show did, so its faults are the faults of a rebuild from nothing (the private
        // sample of a propeller: 412 and 569 red where a rebuild leaves 409 and 569, 15.4 s where it takes 0.5 s)
        if stands == CacheStands::UntilRebuilt {
            rebuilder.everything();
        }
        if let Some(saved) = saved {
            rebuilder.compare_with(saved);
        }
        rebuilder.follow(history.head());
        want_tangent_bodies(&mut rebuilder, &history);
        let lay_for = Some(history.head().rev);
        // a cache whose meshes were laid at another density is not whole: its bodies are laid again at the program's
        let opened_whole = stands == CacheStands::Whole
            && rebuilder.derived().for_doc() == Some(history.head().rev)
            && rebuilder.derived().meshed_at() == kernel.quality();
        let computed = opened_whole.then_some(history.head().key);
        DocHost {
            lay_for,
            derived: rebuilder.derived(),
            history,
            rebuilder,
            kernel,
            clashes: Arc::new(Mutex::new(InterferenceMemo::new())),
            freedoms: Arc::new(Mutex::new(FreedomMemo::new())),
            kinds: Arc::new(Mutex::new(KindsSeat::default())),
            drawings: Arc::new(Mutex::new(DrawingsSeat::default())),
            add_on_values: Arc::new(Mutex::new(crate::derived::DerivedSeat::default())),
            blobs: Arc::new(blobs),
            file,
            autosave: Autosaver::new(env.autosave, env.now),
            context,
            stood: BTreeMap::new(),
            selection: Selection::default(),
            hand: Vec::new(),
            view: ViewState::new(env.view),
            trials: TrialDesk::default(),
            jobs: HostJobs::default(),
            gesture: None,
            recovered_from: Vec::new(),
            queued: None,
            pending: None,
            waiting_export: None,
            sheet_wanted: None,
            section_seat: None,
            computed,
            computed_before: None,
            opened: Vec::new(),
        }
    }

    /// Takes a kernel session of another mesh density in place of the one held: the shapes of the old session are of
    /// the old tessellation, so the next rebuild starts from nothing and builds every body into the new one.
    pub(crate) fn requality(&mut self, kernel: KernelHost) {
        self.kernel = kernel;
        self.rebuilder.everything();
    }

    /// The file a save of the document asked for is writing, or will write next once the running one lands: the file
    /// the document is given by a Save As before its write lands.
    pub(crate) fn saving_to(&self) -> Option<PathBuf> {
        let queued = self.queued.as_ref().filter(|q| q.kind == qymcad_io::BundleKind::Project).map(|q| q.path.clone());
        queued.or_else(|| self.jobs.saves.values().next_back().cloned())
    }

    /// Whether the committed head differs from the revision last saved.
    pub(crate) fn dirty(&self) -> Dirty {
        self.file.saved.dirty_for(self.history.head().key)
    }

    /// The revisions a check reads now: the shown document's and the derived data's.
    pub(crate) fn stamp(&self) -> Stamp {
        Stamp { doc: self.history.shown().rev, derived: self.derived.rev() }
    }
}

/// Wants into the session the bodies the tangent mates of the head read: the axis of a round face is a question to the
/// kernel, and a body only in a blob (a document opened from its bundle) answers none until its shape is loaded.
fn want_tangent_bodies(rebuilder: &mut Rebuilder, history: &History) {
    let view = history.head().view();
    for mate in view.mates().iter() {
        let MateKind::Tangent(tangent) = &mate.kind else { continue };
        for surface in [&tangent.first.surface, &tangent.second.surface] {
            if let ConnectorAnchor::FaceCentre { body, .. } = surface {
                let _wanted = rebuilder.want(BodyKey::from(*body));
            }
        }
    }
}
