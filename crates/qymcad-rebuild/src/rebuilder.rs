//! THE SCHEDULER of the rebuild. The one job owned here is "keep the derived data following the head revision": there
//! is no door to ask for a rebuild. The session tells the scheduler the head after every commit, undo, redo and load
//! ([`Rebuilder::follow`]); once per frame [`Rebuilder::tick`] starts a run as a job when the derived data is not of
//! the head and no run is going, and asks a run for an older revision to stop; [`Rebuilder::land`] takes the result.
//!
//! A result is installed only for the revision it was derived for; the result of a run for an older revision is kept
//! as the memo of the next run (every node whose recipe still matches is reused) and never shown. "Rebuild
//! everything" is the next run with an empty memo ([`Rebuilder::everything`]), through the same door, stopping a run
//! that started from the memo first.
//!
//! A document opened from its bundle is not rebuilt: its derived data comes as it was saved, every exact shape only in
//! a blob ([`Derived::as_opened`], [`Rebuilder::keep_blobs`]). A shape is loaded into the session when something
//! wants it ([`Rebuilder::want`], [`Rebuilder::ask`] answering [`AskAnswer::NotReady`] meanwhile): the next run loads
//! the blob first and, when it does not load, builds the body's node again. A body wanted and still not held after
//! the run of a revision is not asked for again at that revision, so a shape that cannot be had does not start a run
//! every frame.
//!
//! A sketch on a face of another component is placed by the placements of the previous solve; when the solve of a run
//! moves one of its components, the revision is run once more from that result, so the sketch stands on the face where
//! the solve put it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use qymcad_doc::{DocRev, DocState, Id};
use qymcad_jobs::{JobEnd, JobId, JobKind, JobRunner, JobSpec, JobWatch, Presence, StopRefused, Stoppable, Unfinished};
use qymcad_kernel_port::{BodyBlob, BodyBlobs, BodyKey as KernelKey, KernelSession, Question};
use qymcad_phrase::{Phrase, key};
use qymcad_threads::ThreadBudget;

use crate::derive::{Given, derive_from};
use crate::derived::{Settle, ShapesNow};
use crate::{
    AskAnswer, BodyKey, Derived, EmbeddedFiles, FrameOf, ImportReads, KernelHost, RebuildEnd, RebuildReport,
    RebuildWatch, SavedBodies, ShapeHeld, Sheetness,
};

/// A run holds the kernel session: what the session's pool cannot move under.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunHolds;

/// What a rebuild job gives back: the derived data of the revision it ran for. The session's job output wraps it
/// (`From<Rebuilt>`) and hands it back to [`Rebuilder::land`].
#[derive(Clone, Debug)]
pub struct Rebuilt {
    /// The derived data.
    pub derived: Derived,
}

/// How a rebuild job landed, as the session hands it back from the job runner.
#[derive(Clone, Debug)]
pub enum RebuildLanding {
    /// It finished (or was stopped part way, its derived data saying so).
    Finished(Box<Rebuilt>),
    /// It did not finish: it unwound, or never ran.
    Unfinished(Unfinished),
}

/// What asking the running rebuild to stop did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopOutcome {
    /// The run was asked to stop; it lands with what it derived so far.
    Asked {
        /// The revision the run derives.
        ran_for: DocRev,
    },
    /// The run was asked to stop before: nothing more is asked of it.
    AskedBefore,
    /// No run is going.
    NothingRunning,
    /// The runner refused.
    Refused(StopRefused),
}

/// What the next run starts from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Start {
    /// The memo: only what changed is built.
    Memo,
    /// Nothing but the table of names: everything is built.
    Scratch,
}

/// Whether the session's shapes are known to match the memo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KernelState {
    /// They match.
    Known,
    /// A job unwound holding the session; the next run starts from nothing.
    Unknown,
}

/// Whether the running job was asked to stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    No,
    Yes,
}

/// The run going on.
#[derive(Clone, Copy, Debug)]
struct Running {
    id: JobId,
    rev: DocRev,
    from: Start,
    asked: Asked,
}

/// What wanting the exact shape of a body found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    /// The session holds it: a question about it is answered.
    Held,
    /// The next run loads it from its blob, or builds its node again; ask again once that run lands.
    Coming,
    /// There is none to have: no such body, a body of a mesh, or a body whose blob did not load and whose node could
    /// not build it again at this revision.
    NoShape,
}

/// A question about bodies, with the bodies it reads: what [`Rebuilder::ask`] wants before the kernel is asked.
#[derive(Clone, Debug, PartialEq)]
pub struct BodyAsk {
    /// The bodies the question reads.
    pub reads: Vec<BodyKey>,
    /// The question.
    pub question: Question,
}

/// A body to load from its blob before a run.
#[derive(Clone, Debug)]
struct Load {
    body: BodyKey,
    blob: BodyBlob,
}

/// What a run does with the bodies wanted before it derives.
#[derive(Clone, Debug, Default)]
struct Loads {
    /// The blobs to load.
    blobs: Vec<Load>,
    /// The bodies with no blob to load: their nodes are built again.
    lost: Vec<BodyKey>,
}

impl Loads {
    fn is_empty(&self) -> bool {
        self.blobs.is_empty() && self.lost.is_empty()
    }
}

/// The bodies already wanted by a run of one revision.
#[derive(Clone, Debug, Default)]
struct Tried {
    rev: Option<DocRev>,
    bodies: BTreeSet<BodyKey>,
}

/// The scheduler of one document's rebuild.
pub struct Rebuilder {
    head: Option<DocState>,
    memo: Arc<Derived>,
    running: Option<Running>,
    next: Start,
    kernel: KernelState,
    threads: ThreadBudget,
    files: Arc<dyn EmbeddedFiles + Send>,
    imports: Arc<ImportReads>,
    blobs: Arc<BTreeMap<KernelKey, BodyBlob>>,
    wanted: BTreeSet<BodyKey>,
    tried: Tried,
    settled_for: Option<DocRev>,
    /// The sketch open for editing: a run builds only the nodes it stands on ([`crate::Settle`] `Held`).
    hold: Option<Id<qymcad_doc::SketchRec>>,
    /// The volumes of the bodies a file of an earlier schema kept: the next run that lands compares the bodies it
    /// makes with them ([`Rebuilder::compare_with`]).
    saved: Arc<SavedBodies>,
    /// The sketches the settles of the session left standing solved ([`qymcad_ops::SolvedMarks`]).
    marks: qymcad_ops::SolvedMarks,
}

impl core::fmt::Debug for Rebuilder {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Rebuilder").field("head", &self.head).field("running", &self.running).finish_non_exhaustive()
    }
}

/// What moved in the head since the derived data, which part of the derived data reads it ([`Rebuilder::moved`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moved {
    /// Only what no node reads, after the rebuild of the revision `from`.
    Unread {
        /// The revision the derived data was built for.
        from: DocRev,
    },
    /// Only what the assembly's solve reads, in a frame of a gesture ([`qymcad_ops::SolveOf::Frame`]).
    Solve(FrameOf),
}

impl Rebuilder {
    /// A scheduler running its passes on `threads`, reading the embedded files through `files`, starting from `memo`
    /// (the derived data a document was opened with, or [`Derived::empty`]).
    #[must_use]
    pub fn new(threads: ThreadBudget, files: Arc<dyn EmbeddedFiles + Send>, memo: Derived) -> Rebuilder {
        Rebuilder {
            head: None,
            memo: Arc::new(memo),
            running: None,
            next: Start::Memo,
            kernel: KernelState::Known,
            threads,
            files,
            imports: Arc::new(ImportReads::default()),
            blobs: Arc::new(BTreeMap::new()),
            wanted: BTreeSet::new(),
            tried: Tried::default(),
            settled_for: None,
            hold: None,
            saved: Arc::new(SavedBodies::default()),
            marks: qymcad_ops::SolvedMarks::default(),
        }
    }

    /// The sketches the settles of the session leave standing solved, read by the copies of the passes from now on:
    /// the session's settle hands them in, and again when it is made anew.
    pub fn read_marks(&mut self, marks: qymcad_ops::SolvedMarks) {
        self.marks = marks;
    }

    /// THE SKETCH OPEN FOR EDITING, said once a frame: while one is, a run builds only the nodes it stands on and
    /// holds the rest at their memo, the assembly not solved again; closed, the revision is built whole. A change in
    /// a sketch then costs the sketch alone, as the released program rebuilt on leaving it (`rebuild_after_sketch`:
    /// a filter sketch opened and closed untouched rebuilt cuts and a 36-edge fillet for 5.7 s).
    pub fn hold(&mut self, sketch: Option<Id<qymcad_doc::SketchRec>>) {
        self.hold = sketch;
    }

    /// THE BODIES A FILE OF AN EARLIER SCHEMA KEPT, each compared with what the first run that builds its node makes
    /// of it: a body whose volume stands off, a body gone and a body added are said at their node
    /// ([`crate::NodeNote::RebuiltOtherwise`]). The document is rebuilt on opening; what the file kept is shown until
    /// the run lands and measured against it.
    pub fn compare_with(&mut self, saved: SavedBodies) {
        self.saved = Arc::new(saved);
    }

    /// THE KERNEL MOVED TO ANOTHER POOL: the program's pool was started again with another size, and the document's
    /// kernel session is a new one on `threads`, holding no shape. Every shape the old session held is in `saved` and
    /// is loaded into the new one when something wants it, as a document opened from its bundle loads its shapes: the
    /// meshes, names and states stay, nothing is built again. Refused while a run holds the old session.
    ///
    /// # Errors
    ///
    /// [`RunHolds`] while a run goes on; nothing changed.
    pub fn kernel_moved(&mut self, threads: ThreadBudget, saved: BodyBlobs) -> Result<(), RunHolds> {
        if self.running.is_some() {
            return Err(RunHolds);
        }
        self.threads = threads;
        self.memo = Arc::new(self.memo.as_opened());
        self.keep_blobs(saved);
        Ok(())
    }

    /// The bodies whose exact shapes the kernel session holds now.
    #[must_use]
    pub fn held_in_kernel(&self) -> Vec<KernelKey> {
        let held = self.memo.bodies().iter().filter(|(_, body)| body.shape == ShapeHeld::InKernel);
        held.filter_map(|(key, _)| key.kernel().ok()).collect()
    }

    /// Keeps the shapes saved in the bundle beside the derived data the scheduler was made with: each is loaded into
    /// the session only when its body is wanted.
    pub fn keep_blobs(&mut self, blobs: BodyBlobs) {
        let kept = Arc::make_mut(&mut self.blobs);
        for blob in blobs.blobs {
            kept.insert(blob.body, blob);
        }
    }

    /// Wants the exact shape of `body` in the session: held, it is ready; only in a blob, or nowhere, the next tick
    /// starts a run that loads it or builds its node again.
    pub fn want(&mut self, body: BodyKey) -> Wanted {
        let Some(derived) = self.memo.body(body) else { return Wanted::NoShape };
        match (derived.sheet, derived.shape) {
            (Sheetness::Mesh, _) => Wanted::NoShape,
            (Sheetness::Solid | Sheetness::Sheet, ShapeHeld::InKernel) => Wanted::Held,
            (Sheetness::Solid | Sheetness::Sheet, ShapeHeld::BlobOnly | ShapeHeld::None) => {
                if self.tried.bodies.contains(&body) {
                    return Wanted::NoShape;
                }
                self.wanted.insert(body);
                Wanted::Coming
            }
        }
    }

    /// Asks a question about bodies without waiting: [`AskAnswer::NotReady`] while a body it reads is still coming
    /// into the session ([`Rebuilder::want`]), the kernel's answer otherwise ([`KernelHost::ask_if_free`]).
    pub fn ask(&mut self, kernel: &KernelHost, ask: &BodyAsk) -> AskAnswer {
        match self.want_all(ask.reads.iter().copied()) {
            Wanted::Coming => AskAnswer::NotReady,
            Wanted::Held | Wanted::NoShape => kernel.ask_if_free(&ask.question),
        }
    }

    /// WANTS EVERY BODY OF `bodies` ([`Rebuilder::want`]), each asked for before the answer is read:
    /// [`Wanted::Coming`] while one of them is still coming, [`Wanted::Held`] otherwise (a body with no shape to have
    /// is no wait).
    pub fn want_all(&mut self, bodies: impl IntoIterator<Item = BodyKey>) -> Wanted {
        let mut wanted = Wanted::Held;
        for body in bodies {
            if self.want(body) == Wanted::Coming {
                wanted = Wanted::Coming;
            }
        }
        wanted
    }

    /// WANTS EVERY BODY THE MEMO HOLDS ONLY AS A BLOB OF THE BUNDLE ([`Rebuilder::want_all`]): a document opened whole
    /// from its cache holds no shape in the kernel, and an operation tried on such a body is refused as a body not
    /// held. Every such body is wanted, not only those an operation reads: the bodies a trial reads are known only
    /// inside it.
    pub fn want_blobs(&mut self) -> Wanted {
        let blobs: Vec<BodyKey> = self
            .memo
            .bodies()
            .iter()
            .filter(|(_, body)| body.shape == ShapeHeld::BlobOnly)
            .map(|(key, _)| *key)
            .collect();
        self.want_all(blobs)
    }

    /// The bodies wanted and not held, as the next run loads or builds them.
    fn loads(&self) -> Loads {
        let mut loads = Loads::default();
        for body in self.wanted.iter().filter(|b| !self.tried.bodies.contains(b)) {
            let Some(derived) = self.memo.body(*body) else { continue };
            match derived.shape {
                ShapeHeld::InKernel => {}
                ShapeHeld::BlobOnly => match body.kernel().ok().and_then(|key| self.blobs.get(&key)) {
                    Some(blob) => loads.blobs.push(Load { body: *body, blob: blob.clone() }),
                    None => loads.lost.push(*body),
                },
                ShapeHeld::None => loads.lost.push(*body),
            }
        }
        loads
    }

    /// The derived data last installed.
    #[must_use]
    pub fn derived(&self) -> Arc<Derived> {
        Arc::clone(&self.memo)
    }

    /// Remembers the newest head revision; the next tick derives it. The derived data of a document opened from its
    /// bundle ([`Derived::from_cache`]) is of no revision yet: the first head of the document whose key it was derived
    /// from takes it as its own, so opening does not rebuild.
    pub fn follow(&mut self, head: &DocState) {
        if self.tried.rev != Some(head.rev) {
            self.tried = Tried { rev: Some(head.rev), bodies: BTreeSet::new() };
        }
        if self.memo.for_doc().is_none() && self.memo.for_key() == Some(head.key) {
            self.memo = Arc::new(self.memo.bound_to(head));
        }
        self.head = Some(head.clone());
    }

    /// THE HEAD MOVED TO `to` IN WHAT ONLY PART OF THE DERIVED DATA READS, and as much is derived again as reads what
    /// moved: nothing for what no node reads (the names of bodies the session wrote in after the rebuild of `from`,
    /// [`crate::first_names`]: the derived data of `from` stands for `to` as it is, unless a run is going or the
    /// derived data is of another revision, left to the next tick); the assembly alone for a frame of a gesture, solved
    /// over the bodies last derived and installed for `to` (a frame going starts no run for its revision, the revision
    /// a gesture finished as is run once from it, [`FrameOf::Finished`]). The head is followed either way. Returns the
    /// derived data installed.
    pub fn moved(&mut self, to: &DocState, moved: Moved) -> Arc<Derived> {
        match moved {
            Moved::Unread { from } => {
                if self.memo.for_doc() == Some(from) && self.running.is_none() {
                    self.memo = Arc::new(self.memo.bound_to(to));
                }
                self.follow(to);
            }
            Moved::Solve(frame) => {
                let derived = Arc::new(crate::frame::solved_frame(&self.memo, to, &self.threads, frame));
                self.follow(to);
                self.memo = derived;
            }
        }
        Arc::clone(&self.memo)
    }

    /// The next run starts from nothing.
    pub fn everything(&mut self) {
        self.next = Start::Scratch;
    }

    /// Once per frame: asks a run for an older revision (or one started from the memo while everything was asked) to
    /// stop, or starts a run when the derived data is not of the head and none is going. Returns the job started.
    pub fn tick<T>(&mut self, jobs: &mut JobRunner<T>, kernel: &KernelHost) -> Option<JobId>
    where
        T: From<Rebuilt> + Send + 'static,
    {
        let head = self.head.clone()?;
        if self.running.is_some() {
            self.stop_if_stale(jobs, head.rev);
            return None;
        }
        let from = if self.kernel == KernelState::Unknown { Start::Scratch } else { self.next };
        let loads = self.loads_from(from);
        match self.owed(from, &loads, head.rev, kernel) {
            Owed::Nothing => return None,
            Owed::Again => self.settled_for = Some(head.rev),
            Owed::Run => {}
        }
        self.tried.bodies.extend(loads.blobs.iter().map(|l| l.body).chain(loads.lost.iter().copied()));
        let memo = self.memo_from(from);
        // the look is the run's own: planned on the memo it starts from, the bodies it loads counted as loaded
        let look = rebuild_look(&crate::plan::plan_as_loaded(&head, &memo, kernel.quality()), head.view());
        let rev = head.rev;
        let given = RunGiven {
            state: head,
            memo,
            loads,
            kernel: kernel.clone(),
            threads: self.threads.clone(),
            files: Arc::clone(&self.files),
            imports: Arc::clone(&self.imports),
            blobs: Arc::clone(&self.blobs),
            hold: self.hold,
            saved: Arc::clone(&self.saved),
            marks: self.marks.clone(),
        };
        let job = move |watch: &JobWatch<'_>| JobEnd::Finished(T::from(Rebuilt { derived: given.run(watch) }));
        let spec =
            JobSpec { kind: JobKind::Rebuild, presence: look.presence, label: look.label, stoppable: Stoppable::Yes };
        let id = jobs.spawn(spec, Box::new(job));
        self.running = Some(Running { id, rev, from, asked: Asked::No });
        self.next = Start::Memo;
        self.kernel = KernelState::Known;
        Some(id)
    }

    /// Asks the run going to stop when it is for a revision older than `rev`, or started from the memo while
    /// everything was asked; asked once.
    fn stop_if_stale<T: Send + 'static>(&mut self, jobs: &mut JobRunner<T>, rev: DocRev) {
        let scratch = self.next == Start::Scratch;
        let Some(running) = self.running.as_mut() else { return };
        let stale = running.rev != rev || (scratch && running.from == Start::Memo);
        if stale && running.asked == Asked::No && jobs.stop(running.id).is_ok() {
            running.asked = Asked::Yes;
        }
    }

    /// The bodies the next run loads first: the wanted ones from the memo, none from nothing.
    fn loads_from(&self, from: Start) -> Loads {
        match from {
            Start::Memo => self.loads(),
            Start::Scratch => Loads::default(),
        }
    }

    /// The memo the next run starts from: the memo, or only its table of names.
    fn memo_from(&self, from: Start) -> Arc<Derived> {
        match from {
            Start::Memo => Arc::clone(&self.memo),
            Start::Scratch => Arc::new(self.memo.names_only()),
        }
    }

    /// What the head `rev` is owed when the next run starts `from` with `loads` to load. Derived data of another mesh
    /// quality than the kernel session's (a bundle saved at another density, the density changed) is not current: its
    /// meshes are laid again; a revision built with nodes held for a sketch open is built again once the sketch is
    /// closed.
    fn owed(&self, from: Start, loads: &Loads, rev: DocRev, kernel: &KernelHost) -> Owed {
        let current = self.memo.for_doc() == Some(rev) && self.memo.meshed_at() == kernel.quality();
        let again = current && self.memo.settle() == Settle::Again && self.settled_for != Some(rev);
        let released = current && self.memo.settle() == Settle::Held && self.hold.is_none();
        if again {
            return Owed::Again;
        }
        if from == Start::Memo && current && !released && loads.is_empty() { Owed::Nothing } else { Owed::Run }
    }

    /// Takes the landing of job `id`. Returns the derived data to install when it is of the head revision; the result
    /// of a run for an older revision is kept as the memo of the next run and not returned. A run that unwound
    /// returns the derived data last installed with a report saying so, and the next run starts from nothing.
    pub fn land(&mut self, id: JobId, landing: RebuildLanding) -> Option<Arc<Derived>> {
        if self.running.is_some_and(|r| r.id == id) {
            self.running = None;
        }
        match landing {
            RebuildLanding::Finished(rebuilt) => {
                let Rebuilt { derived } = *rebuilt;
                // compared once: a body the file kept is compared by the first run that builds its node, and a run
                // stopped or held short leaves the rest to the next
                self.saved = Arc::new(self.saved.past(&derived));
                self.memo = Arc::new(derived);
                self.forget_held();
                let current = self.head.as_ref().is_some_and(|h| self.memo.for_doc() == Some(h.rev));
                current.then(|| Arc::clone(&self.memo))
            }
            RebuildLanding::Unfinished(Unfinished::Panicked { .. }) => {
                self.kernel = KernelState::Unknown;
                let report = RebuildReport { ended: RebuildEnd::Panicked, ..RebuildReport::default() };
                Some(Arc::new(self.memo.with_report(report)))
            }
            RebuildLanding::Unfinished(Unfinished::Stopped { .. } | Unfinished::NotRun { .. }) => None,
        }
    }

    /// Asks the running rebuild to stop, once: a run asked before answers [`StopOutcome::AskedBefore`].
    pub fn stop<T>(&mut self, jobs: &mut JobRunner<T>) -> StopOutcome
    where
        T: Send + 'static,
    {
        let Some(running) = &mut self.running else { return StopOutcome::NothingRunning };
        if running.asked == Asked::Yes {
            return StopOutcome::AskedBefore;
        }
        match jobs.stop(running.id) {
            Ok(()) => {
                running.asked = Asked::Yes;
                StopOutcome::Asked { ran_for: running.rev }
            }
            Err(refused) => StopOutcome::Refused(refused),
        }
    }
}

impl Rebuilder {
    /// Forgets the wants that are met and the blobs that are loaded or whose bodies are gone.
    fn forget_held(&mut self) {
        let memo = Arc::clone(&self.memo);
        self.wanted
            .retain(|b| memo.body(*b).is_some_and(|d| d.shape != ShapeHeld::InKernel && d.sheet != Sheetness::Mesh));
        let waiting: BTreeSet<KernelKey> = memo
            .bodies()
            .iter()
            .filter(|(_, d)| d.shape == ShapeHeld::BlobOnly)
            .filter_map(|(key, _)| key.kernel().ok())
            .collect();
        Arc::make_mut(&mut self.blobs).retain(|key, _| waiting.contains(key));
    }
}

/// The memo of a run with the blobs of the bodies wanted loaded into the session, each on its own so one damaged blob
/// does not keep the others out; a body whose blob does not load, or that has none, has its node built again.
fn loaded(memo: &Derived, session: &mut dyn KernelSession, loads: &Loads) -> Derived {
    let mut shapes = ShapesNow { held: Vec::new(), lost: loads.lost.clone() };
    for load in &loads.blobs {
        match session.load_bodies(&BodyBlobs { blobs: vec![load.blob.clone()] }) {
            Ok(()) => shapes.held.push(load.body),
            Err(_) => shapes.lost.push(load.body),
        }
    }
    memo.with_shapes(&shapes)
}

/// How a rebuild shows while it runs, and what it says.
struct RebuildLook {
    presence: Presence,
    label: Phrase,
}

/// HOW A REBUILD OF `plan` SHOWS, as the released program chose it: loud - the panels dimmed and a card over the
/// view - when a thread is among its nodes or it builds half the timeline or more; quiet - a veil and a spinner over
/// the view - otherwise. A thread is the operation a person waits for (a helix swept and cut takes seconds); the time a
/// rebuild takes plays no part, so the look is known when it starts. A run with no node to build is not shown.
fn rebuild_look(plan: &crate::RebuildPlan, view: qymcad_doc::DocView<'_>) -> RebuildLook {
    let thread = plan
        .nodes
        .iter()
        .any(|node| view.node(*node).is_some_and(|record| matches!(record.kind, qymcad_doc::FeatureKind::Thread(_))));
    let count = plan.nodes.len();
    let quiet = !thread && count.saturating_mul(2) < usize::try_from(plan.total.max(1)).unwrap_or(usize::MAX);
    let nodes = qymcad_phrase::Arg::count(count);
    if count == 0 && !thread {
        RebuildLook { presence: Presence::Unseen, label: Phrase::new(key!("io-rebuilding")) }
    } else if thread {
        RebuildLook { presence: Presence::Loud, label: Phrase::new(key!("io-rebuilding-heavy-n")).with("n", nodes) }
    } else if quiet {
        RebuildLook { presence: Presence::Quiet, label: Phrase::new(key!("io-rebuilding-quiet")).with("n", nodes) }
    } else {
        RebuildLook { presence: Presence::Loud, label: Phrase::new(key!("io-rebuilding")) }
    }
}

/// What the head is owed by a tick with no run going.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Owed {
    /// Nothing: the derived data is of the head, settled, wanting nothing loaded.
    Nothing,
    /// A run.
    Run,
    /// A run again from the result of a solve that moved what a sketch stands on, once a revision.
    Again,
}

/// What one run of the rebuild is given, owned by its job: the head, the memo it starts from, the bodies it loads
/// first, the kernel and the reads it shares.
struct RunGiven {
    state: DocState,
    memo: Arc<Derived>,
    loads: Loads,
    kernel: KernelHost,
    threads: ThreadBudget,
    files: Arc<dyn EmbeddedFiles + Send>,
    imports: Arc<ImportReads>,
    blobs: Arc<BTreeMap<KernelKey, BodyBlob>>,
    hold: Option<Id<qymcad_doc::SketchRec>>,
    saved: Arc<SavedBodies>,
    marks: qymcad_ops::SolvedMarks,
}

impl RunGiven {
    /// The derived data of the head, the bodies wanted loaded first.
    fn run(&self, watch: &JobWatch<'_>) -> Derived {
        let rebuild = RebuildWatch {
            stop: watch.stop,
            progress: watch.progress,
            threads: &self.threads,
            files: self.files.as_ref(),
            imports: self.imports.as_ref(),
            saved: self.saved.as_ref(),
            marks: &self.marks,
        };
        let given = Given { blobs: &self.blobs, hold: self.hold };
        self.kernel.with(|session| {
            if self.loads.is_empty() {
                derive_from(&self.state, &self.memo, session, &rebuild, &given)
            } else {
                derive_from(&self.state, &loaded(&self.memo, session, &self.loads), session, &rebuild, &given)
            }
        })
    }
}
