//! THE SESSION: the one owner of the open document and the doors that change it.
//!
//! [`Session::run`] is the edit door: the request's own check, its write and the settle inside one
//! [`History::run`], so one run is one named undo step, or a refusal and no change. After a step the journal gets the
//! step's name, a change of topology revalidates the selection and the active context in the same run (what was
//! dropped is said as a warning), and the rebuild follows the new head. Undo, redo, gestures and the sketch scope move
//! the history the same way. Navigation, selection and the view never touch the history: they are not steps and never
//! make the document dirty.
//!
//! The session survives documents; its host ([`crate::host`]) does not: New, Open and a template replace it whole.

use std::collections::BTreeMap;
use std::num::NonZeroU16;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use qymcad_diag::{JournalEvent, OperationName};
use qymcad_doc::{
    AnyId, AutoName, Committed, ComponentKind, ComponentRec, DocState, Document, Grounding, HeldFrame, History, Id,
    IdAlloc, ItemRef, Name, NameKind, OpName, Producer, Refusal, SketchEntered, SketchRec, UndoCap, Visibility,
};
use qymcad_home::{Folder, Home, RunId};
use qymcad_jobs::{JobId, JobRunner, RunMode};
use qymcad_kernel_port::{DiagnosticSink, KernelFactory};
use qymcad_math::Placement;
use qymcad_notice::{FaultCache, FaultRow, Notice, NoticeBoard, Source, faults};
use qymcad_ops::{
    Applied, ApplyCtx, AssemblyOp, ContextPath, DocOp, DragHold, FrameCtx, NewComponent, NothingDerived, OpEffect,
    OpRequest, Operation, OpsSettle, SketchOp, SolveOf, after_frames, run,
};
use qymcad_phrase::{Arg, MessageKey, Phrase, Tone, key};
use qymcad_rebuild::{AskAnswer, BodyAsk, Derived, FrameOf, StopOutcome};
use qymcad_select::{NoRows, Picked, RowOrder, SelectionChange, SelectionOp};
use qymcad_settings::GeneralSettings;
use qymcad_threads::ThreadBudget;
use qymcad_view::{CameraChange, KeepReason, View};

use crate::autosave::RunsSeen;
use crate::clip::Clip;
use crate::facts::Facts;
use crate::files::{Dialog, Pending};
use crate::host::{DocFile, DocHost, Frames, GestureOf, HostEnv, Made, OpenGesture, SavedMark};
use crate::journal::JournalSink;
use crate::output::JobOut;
use crate::probe::{Asking, Probe, Stamp, TrialDesk};
use crate::{ContextChange, GestureStep, NavRefused, Navigated, OpOutcome, SketchScopeChange};

mod context;

/// What the session starts with: the program's run, home, settings, kernel factory, thread budget, where jobs run,
/// the view a document opens with, the journal, the kernel's diagnostics sink and the build stamp files carry.
pub struct SessionStart {
    /// This run of the program: names its autosave folder. The program hands the run its lifecycle started
    /// ([`qymcad_diag::Started::run`]), the one its journal is named after.
    pub run: RunId,
    /// The program's folders.
    pub home: Home,
    /// The general settings: the undo cap and the autosave period are read from them.
    pub general: GeneralSettings,
    /// The kernel factory of the program: one session per document.
    pub kernels: Arc<dyn KernelFactory>,
    /// The program's one thread budget.
    pub threads: ThreadBudget,
    /// Where jobs run: on the budget's workers in the window, in place in a headless check.
    pub mode: RunMode,
    /// The view a document opens with.
    pub view: View,
    /// Where the breadcrumbs of the run go.
    pub journal: Box<dyn JournalSink>,
    /// Where the kernel's developer detail goes.
    pub diagnostics: DiagnosticSink,
    /// The build every written file is stamped with.
    pub producer: Producer,
    /// Now: the clock the autosave and the trials' pause start from.
    pub now: Instant,
    /// Which other runs are still alive: an autosave of a live run is that run's work, never offered back. The
    /// program hands the journals of its home ([`qymcad_diag::RunJournals::of`]).
    pub runs: Arc<dyn RunsSeen>,
}

/// What kind of new document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NewKind {
    /// The root assembly with one part, entered.
    Part,
    /// The root assembly alone.
    Assembly,
    /// A copy of a template's document, with no file of its own.
    FromTemplate(std::path::PathBuf),
    /// The sample a first start opens with: a part holding a sketch of a square and its extrusion, a cube of 20 mm,
    /// the root assembly worked in, so the part is seen and stepping into it shows how it is made.
    Sample {
        /// The name of the part in the person's words: the window says it, the session holds no words.
        part_name: String,
    },
}

/// What entering or leaving the sketch scope did.
#[derive(Clone, Debug, PartialEq)]
pub enum SketchScoped {
    /// The scope of the sketch is open.
    Entered,
    /// The scope of another sketch is open; it has to be left first.
    AlreadyIn {
        /// The sketch whose scope is open.
        sketch: Id<SketchRec>,
    },
    /// The sketch's steps were folded into this one step.
    Folded {
        /// The step's name.
        name: OpName,
    },
    /// The scope was left; the sketch changed nothing, so no step was made.
    LeftUnchanged,
    /// The sketch was made, entered and left untouched: it is gone with the step that made it, as no sketch was asked
    /// for.
    Withdrawn,
}

/// THE SESSION. See the module documentation.
pub struct Session {
    pub(crate) run: RunId,
    pub(crate) home: Home,
    pub(crate) general: GeneralSettings,
    pub(crate) kernels: Arc<dyn KernelFactory>,
    pub(crate) threads: ThreadBudget,
    pub(crate) settle: OpsSettle,
    pub(crate) start_view: View,
    pub(crate) producer: Producer,
    pub(crate) diagnostics: DiagnosticSink,
    pub(crate) host: DocHost,
    pub(crate) board: NoticeBoard,
    pub(crate) faults: Mutex<FaultCache>,
    pub(crate) jobs: JobRunner<JobOut>,
    pub(crate) journal: Box<dyn JournalSink>,
    /// The time of the last tick.
    pub(crate) clock: Instant,
    /// The questions waiting for the person: unsaved work, an autosave to take back, sketches a step left without their
    /// support.
    pub(crate) dialogs: Vec<Dialog>,
    /// The sketches that stood without support before the last step, until its rebuild lands ([`crate::seats`]).
    pub(crate) seat_watch: Option<crate::seats::SeatWatch>,
    /// A change of document waiting for the person's answer, or for the save the answer asked.
    pub(crate) pending: Option<Pending>,
    /// The loads in flight: while one runs, nothing changes the document about to be replaced.
    pub(crate) loads: BTreeMap<JobId, crate::files::Choice>,
    /// What the last copy or cut took: it survives documents.
    pub(crate) clipboard: Option<Clip>,
    /// Which other runs are still alive.
    pub(crate) runs: Arc<dyn RunsSeen>,
    /// The unit last chosen for each format whose files name none: it survives documents.
    pub(crate) import_units: crate::import::ImportUnits,
    /// How many times the document was replaced by another, opened or made new: what a reader of the session tells a
    /// document from the one before by.
    pub(crate) replaced: u64,
}

/// The undo cap of the settings: at least one step, at most the largest the history counts.
pub(crate) fn undo_cap(general: &GeneralSettings) -> UndoCap {
    let steps = u16::try_from(general.undo_cap.0).unwrap_or(u16::MAX);
    NonZeroU16::new(steps).map_or(UndoCap::FACTORY, |steps| UndoCap { steps })
}

/// Which things dropped from the selection are said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Saying {
    /// Every one.
    Every,
    /// Every one but what is gone from the document.
    ButGone,
}

/// The name of a step as the journal keeps it: its catalogue key.
fn operation_name(name: &OpName) -> OperationName {
    match &name.phrase.key {
        MessageKey::Builtin(key) => OperationName(key.as_str().to_owned()),
        MessageKey::Plugin(plugin) => OperationName(format!("{}:{}", plugin.plugin.0, plugin.key)),
    }
}

/// The notice of a step made.
fn done_notice(name: &OpName) -> Notice {
    Notice {
        tone: Tone::Done,
        phrase: Phrase::new(key!("session-op-done")).with("what", Arg::Phrase(Box::new(name.phrase.clone()))),
    }
}

/// The longest valid start of `path` in the document: each component in it, standing in the one before (the first in
/// the root).
pub(crate) fn context_kept(view: qymcad_doc::DocView<'_>, path: &ContextPath) -> ContextPath {
    let mut kept = Vec::new();
    let mut above = view.root();
    for component in path.components() {
        if view.component(*component).is_none_or(|c| c.parent != Some(above)) {
            break;
        }
        kept.push(*component);
        above = *component;
    }
    ContextPath::through(kept)
}

/// A new document of `kind` (a part, an assembly or the sample; a template is read by a job), made through the edit
/// door and started again as a history of its own, so it has no undo step and is clean; dated by the moment it is made
/// ([`born_now`]), as the released program dated a document once.
///
/// # Errors
///
/// The refusal of the root or of an operation that makes the document, which a sound build never meets.
pub(crate) fn new_document(
    kind: &NewKind,
    cap: UndoCap,
    settle: &OpsSettle,
    threads: &ThreadBudget,
) -> Result<Made, Refusal> {
    let root = IdAlloc::past(1, None).fresh::<ComponentRec>();
    let record = ComponentRec {
        id: root,
        name: Name::Auto(AutoName { kind: NameKind::Assembly, ordinal: 1 }),
        kind: ComponentKind::Assembly,
        parent: None,
        order: 0,
        placement: Placement::IDENTITY,
        visibility: Visibility::Shown,
        grounding: Grounding::Grounded,
        context_hidden: qymcad_doc::HiddenInContext::default(),
    };
    let mut history = History::new(Document::new(record)?, cap, settle);
    let context = match kind {
        NewKind::Assembly | NewKind::FromTemplate(_) => ContextPath::root(),
        NewKind::Sample { part_name } => {
            crate::sample::lay_sample(&mut history, root, part_name, settle, threads)?;
            restart(&mut history, cap, settle);
            ContextPath::root()
        }
        NewKind::Part => {
            let request =
                OpRequest::Assembly(AssemblyOp::NewPart(NewComponent { parent: root, placement: Placement::IDENTITY }));
            let applied = start_with(&mut history, &request, cap, settle, threads)?;
            let part = applied
                .made
                .iter()
                .find_map(|id| if let AnyId::Component(component) = id { Some(*component) } else { None });
            ContextPath::through(part.into_iter().collect())
        }
    };
    let _dated = start_with(&mut history, &OpRequest::Doc(DocOp::Born(born_now())), cap, settle, threads)?;
    let saved = SavedMark::of(history.head().key);
    Ok(Made { history, context, file: DocFile { path: None, saved, export_folder: None, saved_by: None }, cache: None })
}

/// The date of birth of a document started now, by the system clock.
pub(crate) fn born_now() -> qymcad_doc::CreatedAt {
    let qymcad_home::UnixSecs(seconds) = qymcad_home::UnixSecs::now();
    qymcad_doc::CreatedAt { unix_seconds: i64::try_from(seconds).unwrap_or(i64::MAX) }
}

/// Runs `request` through the edit door on a document that is being started, then starts `history` again from the
/// result, so the new document holds the change but has no undo step and opens clean: the one way a new part gets its
/// first part and a document started from a template loses the template's date.
///
/// # Errors
///
/// The refusal of the request; `history` is then as it was.
pub(crate) fn start_with(
    history: &mut History,
    request: &OpRequest,
    cap: UndoCap,
    settle: &OpsSettle,
    threads: &ThreadBudget,
) -> Result<Applied, Refusal> {
    let applied = step_at_start(history, request, settle, threads)?;
    restart(history, cap, settle);
    Ok(applied)
}

/// Runs `request` through the edit door on a document being started, with the edit door's own probe
/// ([`Asking::Only`]) on `threads`: its sketch solves run as any edit's, and its trials read a desk that has tried
/// nothing, as nothing of a document being started is built yet. It runs at the root, with nothing derived.
///
/// # Errors
///
/// The refusal of the request; `history` is then as it was.
pub(crate) fn step_at_start(
    history: &mut History,
    request: &OpRequest,
    settle: &OpsSettle,
    threads: &ThreadBudget,
) -> Result<Applied, Refusal> {
    let at_root = ContextPath::root();
    let desk = TrialDesk::default();
    let at = Stamp { doc: history.head().rev, derived: Derived::empty().rev() };
    let probe = Probe { desk: &desk, at, now: Instant::now(), asking: Asking::Only, threads, settle };
    let ctx = ApplyCtx { context: &at_root, facts: &NothingDerived, probe: &probe };
    let name = request.name(&history.head().view());
    Ok(history.run(name, settle, &mut |edit| run(request, edit, &ctx))?.applied)
}

/// Starts `history` again from its head: the steps of a document being started are not the person's to undo.
pub(crate) fn restart(history: &mut History, cap: UndoCap, settle: &OpsSettle) {
    let next = history.ids().stored_next();
    *history = History::from_loaded(history.head().doc.as_ref().clone(), next, cap, settle);
}

/// A gesture open whose frames change nothing the rows of the document or its faults read, and where it began.
pub(crate) struct KeptGesture<'s> {
    /// The revision it began on.
    pub(crate) before: &'s DocState,
    /// The derived data when it began.
    pub(crate) began: &'s Arc<Derived>,
}

impl Session {
    /// A session holding a new part document.
    ///
    /// # Errors
    ///
    /// The refusal of the new document, which a sound build never meets.
    pub fn new(start: SessionStart) -> Result<Session, Refusal> {
        let SessionStart {
            run,
            home,
            general,
            kernels,
            threads,
            mode,
            view,
            journal,
            diagnostics,
            producer,
            now,
            runs,
        } = start;
        let settle = OpsSettle::new(threads.clone());
        let made = new_document(&NewKind::Part, undo_cap(&general), &settle, &threads)?;
        let env = HostEnv {
            kernels: kernels.as_ref(),
            threads: &threads,
            view,
            diagnostics: diagnostics.clone(),
            scratch: home.folder(Folder::Cache),
            autosave: general.autosave,
            density: general.mesh_density,
            now,
            marks: settle.solved_marks(),
        };
        let host = DocHost::new(made, &env);
        Ok(Session {
            run,
            home,
            general,
            kernels,
            threads,
            settle,
            start_view: view,
            producer,
            diagnostics,
            host,
            board: NoticeBoard::new(),
            faults: Mutex::new(FaultCache::default()),
            jobs: JobRunner::new(mode),
            journal,
            clock: now,
            dialogs: Vec::new(),
            seat_watch: None,
            pending: None,
            loads: BTreeMap::new(),
            clipboard: None,
            runs,
            import_units: crate::import::ImportUnits::default(),
            replaced: 0,
        })
    }

    /// What a host of this session is made with.
    pub(crate) fn env(&self) -> HostEnv<'_> {
        HostEnv {
            kernels: self.kernels.as_ref(),
            threads: &self.threads,
            view: self.start_view,
            diagnostics: self.diagnostics.clone(),
            scratch: self.home.folder(Folder::Cache),
            autosave: self.general.autosave,
            density: self.general.mesh_density,
            now: self.clock,
            marks: self.settle.solved_marks(),
        }
    }

    /// Replaces the host with one for `made`: the previous document's rebuild and trials are asked to stop and their
    /// landings will be dropped, and nothing of it is kept.
    pub(crate) fn replace(&mut self, made: Made) {
        let _stopped = self.host.rebuilder.stop(&mut self.jobs);
        self.clipboard = match self.clipboard.take().map(Clip::left_behind).transpose() {
            Ok(kept) => kept,
            Err(gone) => {
                self.board.say(Notice::of(&gone), Source::Document);
                None
            }
        };
        let host = DocHost::new(made, &self.env());
        self.host = host;
        // the question about sketches without support was about the document gone
        self.seat_watch = None;
        self.seats_answered();
        self.replaced = self.replaced.wrapping_add(1);
        self.faults = Mutex::new(FaultCache::default());
        self.journal.note(&JournalEvent::Document { path: self.host.file.path.clone(), autosave: None });
    }

    /// Whether a document is being opened.
    pub(crate) fn opening(&self) -> bool {
        !self.loads.is_empty()
    }

    /// THE EDIT DOOR: runs `request` as one undo step. See the module documentation.
    pub fn run(&mut self, request: &OpRequest) -> OpOutcome {
        if self.opening() {
            return OpOutcome::Busy;
        }
        self.drop_landing_preview();
        self.finish_following();
        let host = &mut self.host;
        let name = request.name(&host.history.head().view());
        self.journal.note(&JournalEvent::Operation { name: operation_name(&name) });
        let at = host.stamp();
        let facts = Facts::new(Arc::clone(&host.derived), host.history.head().clone());
        let probe = Probe {
            desk: &host.trials,
            at,
            now: self.clock,
            asking: Asking::Only,
            threads: &self.threads,
            settle: &self.settle,
        };
        let ctx = ApplyCtx { context: &host.context, facts: &facts, probe: &probe };
        let settle = self.settle.reading(&facts);
        // the request asked as its preview asked it, before the history moves: its trial running is let finish
        let applied = crate::probe::TrialAsk::of_request(host.history.head().view(), request);
        let ran = host.history.run(name, &settle, &mut |edit| run(request, edit, &ctx));
        host.gesture = None;
        match ran {
            Ok(done) => match done.committed {
                Committed::Step { name, state: _ } => {
                    let before = self.host.history.last_step().map(|step| step.before.clone());
                    if let Some(before) = before {
                        self.watch_seats(before.view(), self.host.history.head().rev);
                    }
                    self.host.trials.applying(&applied);
                    self.changed(request.effect());
                    self.board.say(done_notice(&name), Source::Document);
                    OpOutcome::Done { name, made: done.applied.made }
                }
                Committed::Unchanged => OpOutcome::Unchanged,
            },
            Err(refusal) => {
                self.board.say(Notice::of(&refusal), Source::Document);
                OpOutcome::Refused(refusal)
            }
        }
    }

    /// After the history moved: the rebuild follows what is shown; a change of topology revalidates.
    fn changed(&mut self, effect: OpEffect) {
        self.stood_laid();
        match effect {
            OpEffect::Topology => {
                let was = self.host.history.last_step().map(|step| step.before.clone());
                self.revalidate_saying(Saying::ButGone, was.as_ref());
            }
            OpEffect::Values | OpEffect::Structure => {}
        }
        self.host.lay_for = Some(self.host.history.head().rev);
        self.host.rebuilder.follow(self.host.history.shown());
    }

    /// Drops from the selection and the active context what the document shown no longer holds, and says each; `was` is
    /// the revision shown before the move, where a component no longer worked in is still found to be named.
    pub(crate) fn revalidate(&mut self, was: &DocState) {
        self.revalidate_saying(Saying::Every, Some(was));
    }

    /// The same, saying what `saying` names: after a step the person made, what the step took out of the document
    /// leaves the selection unsaid - the released program said what the step did ("Deleted"), never that the things it
    /// deleted left the selection.
    fn revalidate_saying(&mut self, saying: Saying, was: Option<&DocState>) {
        let host = &mut self.host;
        let state = host.history.shown().clone();
        let view = state.view();
        let dropped = host.selection.revalidate(&view, host.derived.names());
        for gone in &dropped {
            if saying == Saying::ButGone && gone.why == qymcad_select::DropReason::Gone {
                continue;
            }
            self.board.say(Notice::of(gone), Source::Document);
        }
        let kept = context_kept(view, &host.context);
        if kept != host.context {
            // the component worked in is named by its kind in the revision it stood in: gone, it is in no other
            let gone = host.context.components().get(kept.components().len()).copied();
            let kind = gone.and_then(|gone| was.and_then(|was| was.view().component(gone).map(|c| c.kind)));
            let words = match kind {
                Some(ComponentKind::Part) => key!("session-context-left-part"),
                Some(ComponentKind::Assembly) | None => key!("session-context-left"),
            };
            crate::levels::levels_moved(&mut host.view, &crate::levels::LevelMove { from: &host.context, to: &kept });
            host.context = kept;
            self.board.say(Notice { tone: Tone::Warning, phrase: Phrase::new(words) }, Source::Document);
        }
    }

    /// A step of a gesture: the one door of drags, values tried while typed and joints being edited.
    pub fn gesture(&mut self, step: GestureStep) -> OpOutcome {
        match step {
            GestureStep::Begin(request) => {
                if self.opening() {
                    return OpOutcome::Busy;
                }
                self.drop_landing_preview();
                self.finish_following();
                let name = request.name(&self.host.history.head().view());
                self.journal.note(&JournalEvent::Operation { name: operation_name(&name) });
                let id = self.host.history.gesture_begin(name);
                let frames = if request.follows_last_frame(self.host.history.head().view()) {
                    Frames::Following
                } else {
                    Frames::FromStart
                };
                self.host.gesture = Some(OpenGesture {
                    id,
                    effect: request.effect(),
                    made: Vec::new(),
                    of: GestureOf::Tool,
                    frames,
                    hold: None,
                    solve: request.solve_of(),
                    began: Arc::clone(&self.host.derived),
                    rows: request.rows_during(),
                });
                self.gesture_update(&request)
            }
            GestureStep::Update(request) => self.gesture_update(&request),
            GestureStep::Finish => {
                let Some(open) = self.host.gesture.take() else { return OpOutcome::Unchanged };
                match self.finished(&open) {
                    Committed::Step { name, state: _ } => {
                        self.changed(open.effect);
                        self.solved_in_frame(open.solve, FrameOf::Finished);
                        self.board.say(done_notice(&name), Source::Document);
                        OpOutcome::Done { name, made: open.made }
                    }
                    Committed::Unchanged => {
                        self.host.rebuilder.follow(self.host.history.shown());
                        OpOutcome::Unchanged
                    }
                }
            }
            GestureStep::Cancel => {
                if let Some(open) = self.host.gesture.take() {
                    self.host.history.gesture_cancel(open.id);
                    self.host.rebuilder.follow(self.host.history.shown());
                }
                OpOutcome::Unchanged
            }
        }
    }

    /// Commits the gesture `open` as one step: one whose frames followed one another is first made final
    /// ([`qymcad_ops::after_frames`]).
    fn finished(&mut self, open: &OpenGesture) -> Committed {
        let host = &mut self.host;
        match open.frames {
            Frames::FromStart => host.history.gesture_finish(open.id),
            Frames::Following => {
                if let Some(hold) = &open.hold
                    && let Err(refusal) = host.history.gesture_hold(open.id, &mut |edit| hold.landed(edit))
                {
                    self.board.say(Notice::of(&refusal), Source::Document);
                }
                let Some(began) = host.history.gesture().map(|g| g.before.clone()) else {
                    return host.history.gesture_finish(open.id);
                };
                let facts = Facts::new(Arc::clone(&host.derived), host.history.head().clone());
                let settle = self.settle.reading(&facts);
                host.history.gesture_finish_after(open.id, &settle, &mut |edit| {
                    after_frames(edit, &began, &facts, open.hold.as_ref())
                })
            }
        }
    }

    /// Finishes a gesture whose frames followed one another before anything else moves the history: the history
    /// would commit its last frame as it stands.
    fn finish_following(&mut self) {
        if self.host.gesture.as_ref().is_some_and(|g| g.frames == Frames::Following)
            && let Some(open) = self.host.gesture.take()
            && let Committed::Step { name, state: _ } = self.finished(&open)
        {
            self.changed(open.effect);
            self.board.say(done_notice(&name), Source::Document);
        }
    }

    /// The whole request of the open gesture applied again to where the gesture began.
    fn gesture_update(&mut self, request: &OpRequest) -> OpOutcome {
        let host = &mut self.host;
        let Some(open) = host.gesture.as_ref() else {
            return OpOutcome::Refused(Refusal::gone_whole());
        };
        let id = open.id;
        let at = host.stamp();
        let facts = Facts::new(Arc::clone(&host.derived), host.history.head().clone());
        let probe = Probe {
            desk: &host.trials,
            at,
            now: self.clock,
            asking: Asking::Only,
            threads: &self.threads,
            settle: &self.settle,
        };
        let ctx = ApplyCtx { context: &host.context, facts: &facts, probe: &probe };
        let follows = open.frames == Frames::Following
            && host.history.gesture().is_some_and(|g| request.follows_last_frame(g.pending.view()));
        let updated = if follows
            && let OpRequest::Sketch(SketchOp::DragPoints(drag)) = request
            && let Some(open) = host.gesture.as_mut()
        {
            // A DRAG OF SKETCH POINTS IS HELD BY ITS GESTURE, its frames following the frame before: its
            // frames keep the split of their solves and their values, and no frame is settled whole or keyed
            // (`qymcad_ops::DragHold`); they write what the request run on the frame before and settled whole wrote
            // (`tests/doors/held.rs`), but for a first point that lags behind the pointer (`qymcad_ops::DragHold`).
            // Reported behaviour: a frame of a drag of a sketch of 95 curves took 0.6 ms.
            let hold = open.hold.get_or_insert_with(|| DragHold::begin(drag));
            let frame = FrameCtx { apply: &ctx, settle: &self.settle };
            host.history.gesture_hold(id, &mut |edit| hold.frame(edit, drag, frame))
        } else if follows
            && let OpRequest::Assembly(AssemblyOp::Place(_)) = request
            && let Some(last) = host.history.gesture()
        {
            // A PLACEMENT DRAGGED IS HELD AS WELL: it writes where one component stands and no value, so its frame
            // keeps the values of the frame before, and is not settled whole, keyed over every component or worked
            // out again; the finish keys what the frames left, once (`Frames::Following`: a placement writes nothing
            // a settle lays), and the solve of the assembly in this frame moves the parts it carries.
            let values = Arc::clone(&last.pending.evaluation);
            host.history.gesture_hold(id, &mut |edit| {
                run(request, edit, &ctx).map(|applied| HeldFrame { applied, values: Arc::clone(&values) })
            })
        } else {
            let settle = self.settle.reading(&facts);
            host.history.gesture_update(id, &settle, &mut |edit| run(request, edit, &ctx))
        };
        match updated {
            Ok(updated) => {
                let solve = host.gesture.as_ref().map_or(SolveOf::Run, |open| open.solve);
                if let Some(open) = host.gesture.as_mut() {
                    open.made = updated.applied.made;
                }
                host.rebuilder.follow(host.history.shown());
                self.solved_in_frame(solve, FrameOf::Going);
                OpOutcome::Pending
            }
            Err(refusal) => OpOutcome::Refused(refusal),
        }
    }

    /// The assembly of the revision shown solved in this frame and shown at once, for a gesture that changes only what
    /// the solve reads ([`SolveOf::Frame`]): a run of the rebuild per frame lands after the next frame has laid a newer
    /// revision, so a dragged mechanism stood still until the button was let go
    /// (`qymcad_rebuild::Rebuilder::moved`).
    fn solved_in_frame(&mut self, solve: SolveOf, frame: FrameOf) {
        if solve == SolveOf::Frame {
            let shown = self.host.history.shown().clone();
            self.host.derived = self.host.rebuilder.moved(&shown, qymcad_rebuild::Moved::Solve(frame));
            crate::levels::seat_level(&mut self.host);
        }
    }

    /// Changes the selection: the one door, never a step. `order` is the order of the rows a range is cut from.
    pub fn select(&mut self, change: SelectionChange, order: &dyn RowOrder) {
        self.host.selection.apply(change, order);
    }

    /// Shows or hides an item by its tick in the tree: the one door, never a step, not saved; the tick of the same
    /// item before it is replaced.
    pub fn hand_show(&mut self, tick: qymcad_scene::HandShown) {
        self.host.hand.retain(|held| held.item != tick.item);
        self.host.hand.push(tick);
    }

    /// Changes the view of the document: never a step.
    pub fn view(&mut self, change: CameraChange) -> qymcad_view::Applied {
        self.host.view.apply(change)
    }

    /// Takes changed general settings: the undo cap and the autosave period follow at once; a new mesh density opens a
    /// kernel session of it and every body is built again into it.
    pub fn settings_changed(&mut self, general: GeneralSettings) {
        self.host.history.set_cap(undo_cap(&general));
        self.host.autosave.set_every(general.autosave, self.clock);
        let density_moved = general.mesh_density != self.general.mesh_density;
        self.general = general;
        if density_moved {
            let kernel = self.env().kernel();
            self.host.requality(kernel);
        }
    }

    /// ASKS THE RUNNING REBUILD TO STOP, once, and lets the window go on at once: the edit it was deriving is taken
    /// back now - when the revision under it was derived to its end; it goes to redo and the board says so - not when
    /// the run lands, as the run may be inside a step of the kernel heard only at its end. Every trial running is
    /// stopped too, the trial of the request just applied among them: the run waits on the lock of the kernel a trial
    /// holds. The run lands later as a run of a revision no longer shown. Reported behaviour: Cancel of a rebuild could
    /// be pressed again and again, and the window stood for minutes.
    pub fn stop_rebuild(&mut self) -> StopOutcome {
        let outcome = self.host.rebuilder.stop(&mut self.jobs);
        if let StopOutcome::Asked { ran_for } = outcome {
            let running = self.host.trials.every_running();
            self.stop_trials(running);
            if !self.take_back_unbuilt(ran_for, crate::rollback::Unbuilt::Stopped) {
                // nothing to take back: the run lands with what it derived, and the board says it is being let go
                let stopping = Notice { tone: Tone::Info, phrase: Phrase::new(key!("io-rebuild-cancelling")) };
                self.board.say(stopping, Source::Rebuild);
            }
        }
        outcome
    }

    /// THE TRIALS OF A TOOL PUT DOWN, OR OF A STEP LEFT BY AN UNDO, LET GO: the asks waiting and current leave the desk
    /// and every trial running is asked to stop, so the kernel it holds is free for the next tool's preview. Reported
    /// behaviour: a long rounding left with Esc kept trying and held the kernel; every preview after it, of any tool,
    /// found the kernel busy and stood "working out" until that rounding ended on its own.
    ///
    /// The counts of surfaces the tool asked go with them: a count left running takes the threads of the kernel from
    /// the rebuild that follows, and holds the lighter mesh it makes until it is made.
    pub fn let_trials_go(&mut self) {
        let mut running = self.host.trials.let_go();
        running.extend(self.host.kinds.lock().unwrap_or_else(std::sync::PoisonError::into_inner).let_go());
        self.stop_trials(running);
    }

    /// The trials and the counts `running` asked to stop: a job that ended meanwhile has nothing to stop, and the desk
    /// keeps or drops its landing as it would.
    pub(crate) fn stop_trials(&mut self, running: Vec<JobId>) {
        for id in running {
            let _not_running = self.jobs.stop(id);
        }
    }

    /// The next rebuild starts from nothing: every node is built again.
    pub fn rebuild_everything(&mut self) {
        self.host.rebuilder.everything();
    }

    /// Starts a new action of the person on the board: what the previous one said leaves the status line.
    pub fn new_event(&mut self) {
        self.board.new_event();
    }

    /// Tells the person something on behalf of a part of the program outside the document (a window, the program).
    pub fn say(&mut self, notice: Notice, source: Source) {
        self.board.say(notice, source);
    }

    /// Every fault of the document shown and of its rebuild, with its notice, and what opening its file left out (a
    /// formula reading a name no parameter holds among it); remembered while the document's content and the derived
    /// data are the same.
    pub fn faults(&self) -> Arc<Vec<FaultRow>> {
        // the memory is behind a lock so a read of the session reads it: a frame at rest takes the kept list
        let mut cache = self.faults.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let host = &self.host;
        // A PLACEMENT DRAGGED (`RowsDuring::Kept`) changes nothing of the document a fault reads: its faults are read
        // of the document it began on, whose check is remembered - read of every frame, the check of the document
        // walked the bytes of the file an import embeds, a quarter of a frame of a drag of the sample frame. The
        // derived data stay those of the frame: a joint that stops holding is said at once. So of points of a sketch
        // dragged (`RowsDuring::FaultsKept`): the check of an imported drawing took 7 ms of every frame of its drag.
        let kept = host.gesture.as_ref().filter(|open| open.rows != qymcad_ops::RowsDuring::ReadAgain);
        let state = kept.and(host.history.gesture()).map_or(host.history.shown(), |gesture| &gesture.before);
        faults(state, &host.derived, &host.opened, &mut cache)
    }

    /// The gesture open whose frames change nothing the rows of the document or its faults read
    /// ([`qymcad_ops::RowsDuring::Kept`]: a placement dragged), with the revision and the derived data it began on.
    pub(crate) fn kept_gesture(&self) -> Option<KeptGesture<'_>> {
        let open = self.host.gesture.as_ref().filter(|open| open.rows == qymcad_ops::RowsDuring::Kept)?;
        let gesture = self.host.history.gesture()?;
        Some(KeptGesture { before: &gesture.before, began: &open.began })
    }

    /// A question about bodies, asked without waiting: a body only in the bundle the document was opened from is
    /// loaded into the session by the next rebuild first, and meanwhile the answer is
    /// [`qymcad_rebuild::AskAnswer::NotReady`]; a rebuild holding the kernel answers
    /// [`qymcad_rebuild::AskAnswer::Busy`].
    pub fn ask_kernel(&mut self, ask: &BodyAsk) -> AskAnswer {
        self.host.rebuilder.ask(&self.host.kernel, ask)
    }
}
