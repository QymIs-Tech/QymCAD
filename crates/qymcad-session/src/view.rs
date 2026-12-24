//! What the window, the tools and the harness read of the session: the document shown and its derived data, the
//! context, the selection, the view, the board, the running jobs, the names of the Edit menu, the file state, the
//! dialogs waiting, a landing waiting for its answer and the clipboard. A read never changes anything.
//!
//! What a tool reads besides the document comes from here too: the facts of the derived data ([`SessionView::facts`]),
//! the trials its checks read ([`SessionView::trials`]) and the clipboard, as the operations' [`ClipDoor`].

use std::path::PathBuf;
use std::sync::Arc;

use qymcad_doc::{ComponentRec, DocState, DocView, HistoryNames, Id, Scope, SketchRec, StepId};
use qymcad_home::RunId;
use qymcad_jobs::RunningView;
use qymcad_math::Point2;
use qymcad_notice::NoticeBoard;
use qymcad_ops::{ClipDoor, ContextPath, GeomClip, OpRequest};
use qymcad_rebuild::Derived;
use qymcad_select::Selection;
use qymcad_view::ViewState;

use crate::autosave::{Dirty, autosave_file};
use crate::clip::Clip;
use crate::facts::{Facts, Seat};
use crate::files::{Dialog, Unwritten};
use crate::host::DocFile;
use crate::import::{ImportUnits, PendingLanding};
use crate::probe::{Asking, Probe, Trials};
use crate::session::Session;

/// What the rows of the document are read for ([`SessionView::rows_key`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowsKey {
    /// The key of the revision.
    pub doc: qymcad_doc::DocKey,
    /// The revision of its derived data.
    pub derived: qymcad_rebuild::DerivedRev,
}

/// A read of the session.
#[derive(Clone, Copy)]
pub struct SessionView<'s> {
    session: &'s Session,
}

impl<'s> SessionView<'s> {
    /// The session read.
    pub(crate) fn session(self) -> &'s Session {
        self.session
    }

    /// The revision shown: the pending revision of an open gesture, else the head.
    #[must_use]
    pub fn state(&self) -> &'s DocState {
        self.session.host.history.shown()
    }

    /// HOW MANY TIMES THE DOCUMENT WAS REPLACED by another since the session started, opened or made new: a reader
    /// keeps it and tells by it that the document it worked in is gone.
    #[must_use]
    pub fn replaced(&self) -> u64 {
        self.session.replaced
    }

    /// THE KEY THE ROWS OF THE DOCUMENT ARE READ FOR (the tree, the cards of the properties): the revision shown and
    /// its derived data, or, while a gesture whose frames change nothing a row reads is open
    /// ([`qymcad_ops::RowsDuring::Kept`]), those it began on - a placement dragged in a large assembly read the rows
    /// of the card of its component again for every frame.
    #[must_use]
    pub fn rows_key(&self) -> RowsKey {
        if let Some(kept) = self.session.kept_gesture() {
            return RowsKey { doc: kept.before.key, derived: kept.began.rev() };
        }
        RowsKey { doc: self.state().key, derived: self.session.host.derived.rev() }
    }

    /// WHAT A DRAG, A TURN OR A SCALE CARRIES OF A SKETCH and where from where the document shown holds it
    /// ([`qymcad_ops::DragHold::carried`], [`qymcad_ops::CarriedSketch::transformed`]): what the view draws moved,
    /// none while no gesture carries anything.
    #[must_use]
    pub fn carried_sketch(&self) -> Option<qymcad_ops::CarriedSketch> {
        let open = self.session.host.gesture.as_ref()?;
        let dragged = open.hold.as_ref().and_then(qymcad_ops::DragHold::carried);
        dragged.or_else(|| open.transformed.as_ref().map(|held| held.carried.clone()))
    }

    /// The committed head: what a save writes and dirty is measured on.
    #[must_use]
    pub fn head(&self) -> &'s DocState {
        self.session.host.history.head()
    }

    /// The document shown.
    #[must_use]
    pub fn doc(&self) -> DocView<'s> {
        self.state().view()
    }

    /// The latest derived data installed: of the head, or of an older revision while the rebuild of the head runs.
    #[must_use]
    pub fn derived(&self) -> &'s Derived {
        &self.session.host.derived
    }

    /// The curves a drawing of `sketch` writes, of the head: the outline of each of its contours in turn
    /// (`crate::export::drawing_curves`); empty when an export of it has nothing to write.
    #[must_use]
    pub fn drawing_curves(&self, sketch: Id<SketchRec>) -> Vec<qymcad_curve2::Curve> {
        crate::export::drawing_curves(self.head().view(), self.derived(), sketch)
    }

    /// The active context.
    #[must_use]
    pub fn context(&self) -> &'s ContextPath {
        &self.session.host.context
    }

    /// The sketch whose scope is open, if any: undo walks its steps only, its sheet is the one worked on, and the tree,
    /// the path bar and the tools of the Sketch read it here instead of keeping a copy of their own.
    #[must_use]
    pub fn sketch_scope(&self) -> Option<Id<SketchRec>> {
        match self.session.host.history.scope() {
            Scope::Document => None,
            Scope::Sketch(open) => Some(open.sketch),
        }
    }

    /// WHETHER `sketch` STANDS AS IT WAS MADE: nothing drawn in it ([`SketchRec::drawn_nothing`]) and no step waiting
    /// to be redone, in it or in the document set aside while it is open - a step waiting is the person's, and a sketch
    /// made before it is no sketch opened by mistake. THE door for "the sketch leaving takes back".
    #[must_use]
    pub fn sketch_as_made(&self, sketch: Id<SketchRec>) -> bool {
        let history = &self.session.host.history;
        let outer_waits = match history.scope() {
            Scope::Document => false,
            Scope::Sketch(open) => !open.outer_redo.is_empty(),
        };
        !outer_waits
            && history.names().redo.is_empty()
            && history.head().doc.view().sketch(sketch).is_some_and(SketchRec::drawn_nothing)
    }

    /// The selection.
    #[must_use]
    pub fn selection(&self) -> &'s Selection {
        &self.session.host.selection
    }

    /// The items the person showed or hid by their ticks, the last tick of each.
    #[must_use]
    pub fn hand_shown(&self) -> &'s [qymcad_scene::HandShown] {
        &self.session.host.hand
    }

    /// The view of the document.
    #[must_use]
    pub fn view(&self) -> &'s ViewState {
        &self.session.host.view
    }

    /// Every fault of the document shown and of its rebuild, from the session's one memory of them
    /// ([`Session::faults`]).
    #[must_use]
    pub fn faults(&self) -> Arc<Vec<qymcad_notice::FaultRow>> {
        self.session.faults()
    }

    /// The board: the status line, the rebuild line, the history of notices.
    #[must_use]
    pub fn board(&self) -> &'s NoticeBoard {
        &self.session.board
    }

    /// WHETHER A VALUE AN ADD-ON ASKED DERIVED WAITS TO BE STARTED: asked by a frame after its tick, it starts at the
    /// next tick - the window asks for that frame, and a check at rest waits for it as for a job running.
    #[must_use]
    pub fn derived_waits(&self) -> bool {
        self.session.derived_waits()
    }

    /// WHETHER A TRIAL ASKED FOR A PREVIEW OR A CHECK WAITS TO BE STARTED at the next tick: the window asks for that
    /// frame, or the preview of a region clicked would wait for the pointer to move.
    #[must_use]
    pub fn trial_starts_next(&self) -> bool {
        self.session.trial_starts_next()
    }

    /// The jobs running that someone waits for: an import the person left is no longer one.
    #[must_use]
    pub fn running(&self) -> Vec<RunningView> {
        self.session.running_wanted()
    }

    /// EVERY JOB STILL RUNNING, one the person let go included: what the end of the program waits for.
    #[must_use]
    pub fn running_all(&self) -> Vec<RunningView> {
        self.session.jobs.running()
    }

    /// WHETHER A FILE ASKED FOR IS STILL TO BE WRITTEN: what the end of the program waits for to its end, the rest
    /// being given up.
    #[must_use]
    pub fn unwritten(&self) -> Unwritten {
        self.session.unwritten()
    }

    /// THE SAVE A LEAVING WAITS FOR: the person answered "Save" to leaving unsaved work (quit, a new document, another
    /// file), or left while a save ran, and the leaving goes on when this write lands; `None` while no leaving waits.
    /// What the window shows its card of saving for, as the released window did.
    #[must_use]
    pub fn save_waited_for(&self) -> Option<RunningView> {
        let waits = self.session.pending.as_ref().is_some_and(|p| p.stage == crate::files::Stage::SavingFirst);
        if !waits {
            return None;
        }
        self.session.running_wanted().into_iter().find(|job| job.kind == qymcad_jobs::JobKind::Save)
    }

    /// THE NEWEST STEP THE PERSON MADE and has not undone, in the document or in the sketch open; `None` with none kept.
    /// A step the session makes by itself - projections laid after a rebuild - is passed over, and so is a name the
    /// rebuild writes into the head, which makes no step: what a request that waits compares to tell whether the
    /// person changed the document meanwhile.
    #[must_use]
    pub fn newest_step(&self) -> Option<StepId> {
        let host = &self.session.host;
        host.history.steps_back().map(|step| step.id).find(|step| !host.own_steps.contains(step))
    }

    /// The names of the steps undo and redo reach.
    #[must_use]
    pub fn names(&self) -> HistoryNames {
        self.session.host.history.names()
    }

    /// Whether the committed head differs from the revision last written, loaded or created. Navigation, selection,
    /// the view and the rebuild never change it.
    #[must_use]
    pub fn dirty(&self) -> Dirty {
        self.session.host.dirty()
    }

    /// The file state.
    #[must_use]
    pub fn file(&self) -> &'s DocFile {
        &self.session.host.file
    }

    /// The questions waiting for the person, oldest first.
    #[must_use]
    pub fn dialogs(&self) -> &'s [Dialog] {
        &self.session.dialogs
    }

    /// A file read and waiting for the person's answer before it lands ([`Session::answer`]).
    #[must_use]
    pub fn pending(&self) -> Option<&'s PendingLanding> {
        self.session.host.pending.as_ref()
    }

    /// What the last copy or cut took, for a paste to put back.
    #[must_use]
    pub fn clipboard(&self) -> Option<&'s Clip> {
        self.session.clipboard.as_ref()
    }

    /// The facts of the latest derived data, read against the revision shown: what the checks of the operations read,
    /// handed to the read view of a tool so its hooks read the same.
    #[must_use]
    pub fn facts(&self) -> Facts {
        let host = &self.session.host;
        let seat = Seat {
            kernel: host.kernel.clone(),
            clashes: Arc::clone(&host.clashes),
            freedoms: Arc::clone(&host.freedoms),
            kinds: Arc::clone(&host.kinds),
            drawings: Arc::clone(&host.drawings),
            add_on_values: Arc::clone(&host.add_on_values),
            threads: self.session.threads.clone(),
            quality: crate::host::kernel_quality(self.session.general.mesh_density),
        };
        // A gesture solved in the frame lays each frame's request over the head it began on, so a tool reads the
        // facts of that head: read off the frame shown, which already stands a part where the frame before put it,
        // a pull or a step of the gizmo was added again on every frame. Reported behaviour: a free part pulled 80
        // points across the view flew 316 mm off.
        if let Some(open) = host.gesture.as_ref().filter(|open| open.solve == qymcad_ops::SolveOf::Frame) {
            return Facts::seated(Arc::clone(&open.began), host.history.head().clone(), seat);
        }
        Facts::seated(Arc::clone(&host.derived), self.state().clone(), seat)
    }

    /// The trials of the kernel and the solver a tool's hooks read (`ToolRead::probe`): the ones the check a tool asks
    /// reads at the revisions shown, so a tool says before Apply what that check and the run will find.
    #[must_use]
    pub fn trials(&self) -> Trials<'s> {
        let session = self.session;
        let host = &session.host;
        let probe = Probe {
            desk: &host.trials,
            at: host.stamp(),
            now: session.clock,
            asking: Asking::Remember,
            threads: &session.threads,
            settle: &session.settle,
        };
        Trials { probe }
    }

    /// How many sketch problems the trials of this document read anew, solved and diagnosed, the badges, the freedom
    /// and the checks of a sketch reading through them: what a drag held over a sketch costs past its own solves.
    #[must_use]
    pub fn sketch_readings_anew(&self) -> u64 {
        self.session.host.trials.readings_anew()
    }

    /// The unit last chosen for each format whose files name none, for the program to keep between runs.
    #[must_use]
    pub fn import_units(&self) -> &'s ImportUnits {
        &self.session.import_units
    }

    /// This run.
    #[must_use]
    pub fn run(&self) -> &'s RunId {
        &self.session.run
    }

    /// The general settings the session works by: its undo cap, its autosave period, when an import asks.
    #[must_use]
    pub fn general(&self) -> &'s qymcad_settings::GeneralSettings {
        &self.session.general
    }

    /// The home of the person's files.
    #[must_use]
    pub fn home(&self) -> &'s qymcad_home::Home {
        &self.session.home
    }

    /// Where the autosave of the open document is written: beside its file, or in this run's folder for a document
    /// never saved.
    #[must_use]
    pub fn autosave_file(&self) -> PathBuf {
        autosave_file(&self.session.home, &self.session.run, self.session.host.file.path.as_deref())
    }
}

impl Session {
    /// A read of the session.
    #[must_use]
    pub fn read(&self) -> SessionView<'_> {
        SessionView { session: self }
    }
}

/// The clipboard as a tool reads it: what it holds and the pastes its own doors build ([`Clip::paste_geometry`],
/// [`Clip::paste_components`]).
impl ClipDoor for SessionView<'_> {
    fn geometry(&self) -> Option<&GeomClip> {
        match self.clipboard()? {
            Clip::Geometry { clip, .. } => Some(clip),
            Clip::Components { .. } | Clip::Sketch { .. } | Clip::Feature { .. } => None,
        }
    }

    fn paste_geometry(&self, into: Id<SketchRec>, at: Point2) -> Option<OpRequest> {
        self.clipboard()?.paste_geometry(into, at)
    }

    fn paste_components(&self, into: Id<ComponentRec>) -> Option<OpRequest> {
        self.clipboard()?.paste_components(into)
    }
}
