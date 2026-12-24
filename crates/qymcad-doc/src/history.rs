//! The history: revisions of the document, the one commit pipeline, undo and redo, the sketch scope and gestures.
//!
//! A revision ([`DocState`]) is immutable and cheap to keep: the document behind an `Arc`, its stores shared with the
//! revisions around it, its evaluation and its key computed once when it was committed. Undo and redo swap the head
//! revision; nothing is restored field by field, and nothing derived is in a step, so whatever is derived from a
//! revision (meshes, solved placements) is derived again from the revision undo brings back.
//!
//! [`History::run`] is the only way a change becomes a revision: open an [`Edit`] on the head, run the body, settle
//! ([`Settle`]: values, counts, sketch solves), audit in debug builds, take the key, then either push one named
//! [`Step`] or answer [`Committed::Unchanged`]. A body or a settle that refuses drops the draft: the head, the steps and
//! the redo list are exactly as they were. There is no commit on drop and no nested run.
//!
//! Ids are allocated by the history's [`IdAlloc`], which undo never winds back, so an id is never handed out twice in
//! a document's life, not even after the record that had it was undone away.
//!
//! The sketch scope: inside a sketch, undo walks the sketch's own steps and stops at the floor, the step that was on
//! top when the sketch was entered (named by [`StepId`], so dropping old steps for the cap cannot shift it); leaving
//! folds the sketch's steps into one. Reported behaviour: a new sketch drawn, Ctrl+Z pressed once more than the lines
//! were drawn - and the extrusion of the part before it was gone.
//!
//! A gesture (a drag, a value tried while typed, a joint being edited) is one pending change: every update applies
//! the whole request again to the revision the gesture began on, so nothing accumulates, or, for a request that says
//! where things end up, to the revision of the last update ([`History::gesture_follow`]); the frames of a drag of
//! sketch points are written by what their caller holds from frame to frame, without a settle or a key of their own
//! ([`History::gesture_hold`]). [`History::shown`] is the pending revision while it lasts; finishing commits one step,
//! cancelling drops it. A save writes [`History::head`], never a pending revision.

mod audited;
mod fill;
mod gesture;

use std::collections::VecDeque;
use std::num::NonZeroU16;
use std::sync::Arc;

use crate::edit::{Drafted, StoreKind};
use crate::evaluate::written::values_written;
use crate::key::{KeyParts, Reuse, frame_key};
use crate::record::Between;
use crate::records::SketchRec;
use crate::{
    DocKey, DocView, Document, Edit, Evaluation, Fault, Id, IdAlloc, OpName, Refusal, RefusalCode, RefusalPlace,
    SpecSource, evaluate,
};
use audited::Audited;

/// The first id of a new document: there is no zero id.
const FIRST_ID: u64 = 1;

/// The number of a revision: it grows on every commit, undo, redo, gesture update that changes the document, and is 1
/// for a new or loaded document. Caches of derived data are keyed by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DocRev {
    number: u64,
}

impl DocRev {
    /// The revision number.
    #[must_use]
    pub fn number(self) -> u64 {
        self.number
    }

    fn after(self) -> DocRev {
        DocRev { number: self.number.saturating_add(1) }
    }
}

/// One immutable revision of the document, with what is computed once per revision: the evaluation of every value
/// and the dirty key. Cloning it clones `Arc`s. Only the history makes one.
#[derive(Clone)]
pub struct DocState {
    /// The revision number.
    pub rev: DocRev,
    /// The document.
    pub doc: Arc<Document>,
    /// Every value of the document evaluated ([`evaluate`]); readers take numbers from here, never evaluate again.
    pub evaluation: Arc<Evaluation>,
    /// The dirty key ([`Document::authored_key`]); for a frame of a held gesture, the frame's own key
    /// ([`History::gesture_hold`]).
    pub key: DocKey,
    /// The key split by store; none for a frame of a held gesture, whose content no key was taken of.
    parts: Option<Arc<KeyParts>>,
    /// What the audit of the document found where the step that made it audited it (a build with debug checks);
    /// none where no audit ran. A step on it reads the faults it had here instead of auditing it again: a step on a
    /// sketch of 4096 rectangles audited both documents whole, 1.18 s a step.
    audited: Option<Audited>,
}

impl DocState {
    /// The read view of this revision.
    #[must_use]
    pub fn view(&self) -> DocView<'_> {
        self.doc.view()
    }

    /// The same revision under a new number: what undo and redo make the head.
    fn renumbered(&self, rev: DocRev) -> DocState {
        DocState { rev, ..self.clone() }
    }
}

impl core::fmt::Debug for DocState {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("DocState").field("rev", &self.rev).field("key", &self.key).finish_non_exhaustive()
    }
}

/// The id of a step. Monotonic: a sketch floor names a step by it, so dropping old steps cannot move the floor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StepId {
    number: u64,
}

/// The id of a gesture, so a late update of a gesture already finished or cancelled does nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GestureId {
    number: u64,
}

/// Where a step was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScopeTag {
    /// In the document.
    Document,
    /// Inside the sketch scope of this sketch.
    Sketch(Id<SketchRec>),
}

/// One undo step: the revisions before and after it, and its name.
#[derive(Clone, Debug)]
pub struct Step {
    /// The id.
    pub id: StepId,
    /// The name shown in the Edit menu.
    pub name: OpName,
    /// The revision undo goes back to.
    pub before: DocState,
    /// The revision redo brings back.
    pub after: DocState,
    /// Where it was made.
    pub scope: ScopeTag,
}

/// How many steps undo keeps. A setting of the person (factory 40); the oldest steps are dropped past it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct UndoCap {
    /// The number of steps kept.
    pub steps: NonZeroU16,
}

impl UndoCap {
    /// The factory cap: 40 steps.
    pub const FACTORY: UndoCap = UndoCap { steps: NonZeroU16::MIN.saturating_add(39) };
}

/// The scope undo walks in.
#[derive(Clone, Debug)]
pub enum Scope {
    /// The whole document.
    Document,
    /// The steps of one sketch.
    Sketch(SketchScope),
}

/// The scope of a sketch being edited.
#[derive(Clone, Debug)]
pub struct SketchScope {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The step on top when the sketch was entered; undo inside the sketch never takes it or anything below it, the
    /// step that made a sketch just made included: the sketch and what stood before it stay while it is open.
    /// `None` when there was no step.
    pub floor: Option<StepId>,
    /// The head when the sketch was entered: the "before" of the one step the sketch folds into.
    pub entry: DocState,
    /// The document's redo steps, set aside while the sketch has its own; given back when the sketch changed nothing.
    pub outer_redo: Vec<Step>,
}

/// A pending change: a drag, a value tried while typed, a joint being edited.
#[derive(Clone, Debug)]
pub struct Gesture {
    /// The id.
    pub id: GestureId,
    /// The name of the step it will make.
    pub name: OpName,
    /// The head when it began: an update applies to this, a follow to `pending`; the finish steps from it.
    pub before: DocState,
    /// The revision of the last update; shown while the gesture lasts.
    pub pending: DocState,
}

/// Which revision a frame of a gesture applies its request to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FrameFrom {
    /// The revision the gesture began on.
    Began,
    /// The revision of its last update.
    Last,
}

/// A frame of the open gesture `id`, applied to the revision `from` names.
#[derive(Clone, Copy, Debug)]
struct GestureFrame {
    id: GestureId,
    from: FrameFrom,
}

/// What undo or redo did.
#[derive(Clone, Debug, PartialEq)]
pub enum UndoOutcome {
    /// This step was taken back.
    Undone {
        /// Its name.
        name: OpName,
    },
    /// This step was brought back.
    Redone {
        /// Its name.
        name: OpName,
    },
    /// There was nothing to take back or bring back.
    Nothing,
    /// Inside a sketch, the sketch's first step is already taken back; the steps below belong to the document.
    AtSketchFloor,
    /// A gesture was open: it was dropped, and no step moved.
    GestureDropped {
        /// The gesture's name.
        name: OpName,
    },
}

/// What a commit did.
#[derive(Clone, Debug)]
#[must_use]
pub enum Committed {
    /// One step was made; this is the new head.
    Step {
        /// The step's name.
        name: OpName,
        /// The new head.
        state: DocState,
    },
    /// The document did not change: no step, the head as it was.
    Unchanged,
}

/// What a run did, and what its body answered.
#[derive(Clone, Debug)]
pub struct RunResult<A> {
    /// The step, or none.
    pub committed: Committed,
    /// What the body answered (the operation's account of what it made and removed).
    pub applied: A,
}

/// What a gesture update did, and what its body answered.
#[derive(Clone, Debug)]
pub struct Updated<A> {
    /// The pending revision now shown.
    pub state: DocState,
    /// What the body answered.
    pub applied: A,
}

/// What the body of a frame of a held gesture answers ([`History::gesture_hold`]).
#[derive(Clone, Debug)]
pub struct HeldFrame<A> {
    /// What the body answered.
    pub applied: A,
    /// The values of the document the frame wrote: the frame is shown with them, and no evaluation is made of it.
    pub values: Arc<Evaluation>,
}

/// The names in the Edit menu.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HistoryNames {
    /// The steps undo can take back, the next first.
    pub undo: Vec<OpName>,
    /// The steps redo can bring back, the next first.
    pub redo: Vec<OpName>,
    /// The open gesture, if any.
    pub gesture: Option<OpName>,
}

/// What entering a sketch scope did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SketchEntered {
    /// The scope of the sketch is open (it may have been open already).
    Entered,
    /// The scope of another sketch is open; it has to be left first. Nothing changed.
    AlreadyIn {
        /// The sketch whose scope is open.
        sketch: Id<SketchRec>,
    },
}

/// What the commit does to a draft after the body of a run and before the key: evaluates values, materialises what
/// counts drive (polygon sides, pattern copies), solves the sketches the edit touched. Implemented by the operations
/// crate, which knows the behaviour of every kind; this crate only calls it, inside the run that changed the count.
///
/// A settle is also the [`SpecSource`] of the run: the operations crate declares every range, and the commit hands
/// the settle to [`evaluate`], so the evaluation of the new revision judges every number against its spec.
pub trait Settle: SpecSource {
    /// Settles the draft.
    ///
    /// # Errors
    ///
    /// A [`Refusal`] when the draft cannot be settled (a count past its limit, a sketch that does not solve); the run
    /// is then refused and nothing changes.
    fn settle(&self, edit: &mut Edit<'_>) -> Result<(), Refusal>;
}

/// The body of a run or a gesture update: writes through the edit and answers its account, or refuses.
pub type RunBody<'b, A> = dyn FnMut(&mut Edit<'_>) -> Result<A, Refusal> + 'b;

/// What a history starts from: the document, its id allocator and the undo cap.
struct Start {
    doc: Document,
    ids: IdAlloc,
    cap: UndoCap,
}

/// A step about to be pushed: its name and the revisions around it.
struct Change {
    name: OpName,
    before: DocState,
    after: DocState,
}

/// A draft closed with what its body answered.
struct DraftDone<A> {
    drafted: Drafted,
    applied: A,
}

/// The history of one document. See the module documentation.
#[derive(Debug)]
pub struct History {
    head: DocState,
    undo: VecDeque<Step>,
    redo: Vec<Step>,
    cap: UndoCap,
    ids: IdAlloc,
    scope: Scope,
    gesture: Option<Gesture>,
    last_rev: DocRev,
    last_step: StepId,
    last_gesture: GestureId,
}

impl History {
    /// The history of a new document. Its ids continue past every id in `start`; its first evaluation judges every
    /// number against `specs`.
    #[must_use]
    pub fn new(start: Document, cap: UndoCap, specs: &dyn SpecSource) -> History {
        let ids = IdAlloc::past(FIRST_ID, start.greatest_id());
        History::starting(Start { doc: start, ids, cap }, specs)
    }

    /// The history of a document read from a file, with the `next_id` the file stored. The allocator starts past both
    /// that and every id in the document, so a hand-edited file cannot make it hand out an id in use.
    #[must_use]
    pub fn from_loaded(doc: Document, stored_next: u64, cap: UndoCap, specs: &dyn SpecSource) -> History {
        let ids = IdAlloc::past(stored_next, doc.greatest_id());
        History::starting(Start { doc, ids, cap }, specs)
    }

    /// The history of a revision another history holds, as a scratch is started from it to try a change: the
    /// revision's document, the evaluation of its values and its key taken as they stand, not worked out again. The
    /// allocator starts past `stored_next` - the next id the history it is taken from hands out, so a scratch hands out
    /// the ids its run would - and past every id in the document, as [`History::from_loaded`] starts it. Measured on a
    /// document of 300 parameters reading each other in a chain (debug build, mean of 50): a scratch started by
    /// [`History::new`] spent 2.74 ms on the copy, the key and the evaluation before its body ran, one started here
    /// 0.003 ms; a check of a value runs one scratch per keystroke, and a kernel trial of a request one per trial.
    #[must_use]
    pub fn from_state(state: &DocState, stored_next: u64, cap: UndoCap) -> History {
        let ids = IdAlloc::past(stored_next, state.doc.greatest_id());
        let parts = state.parts.clone().unwrap_or_else(|| Arc::new(KeyParts::of(&state.doc, None)));
        let head = DocState {
            rev: DocRev { number: 1 },
            key: parts.key(),
            evaluation: Arc::clone(&state.evaluation),
            doc: Arc::clone(&state.doc),
            parts: Some(parts),
            audited: state.audited.clone(),
        };
        History::with_head(head, ids, cap)
    }

    fn starting(start: Start, specs: &dyn SpecSource) -> History {
        let Start { doc, ids, cap } = start;
        let parts = KeyParts::of(&doc, None);
        let head = DocState {
            rev: DocRev { number: 1 },
            key: parts.key(),
            evaluation: Arc::new(evaluate(&doc, specs)),
            doc: Arc::new(doc),
            parts: Some(Arc::new(parts)),
            audited: None,
        };
        History::with_head(head, ids, cap)
    }

    /// A history whose head is `head`, revision 1, with nothing to undo or redo.
    fn with_head(head: DocState, ids: IdAlloc, cap: UndoCap) -> History {
        let first = head.rev;
        History {
            head,
            undo: VecDeque::new(),
            redo: Vec::new(),
            cap,
            ids,
            scope: Scope::Document,
            gesture: None,
            last_rev: first,
            last_step: StepId { number: 0 },
            last_gesture: GestureId { number: 0 },
        }
    }

    /// The committed revision: what a save writes and what dirty is measured on.
    #[must_use]
    pub fn head(&self) -> &DocState {
        &self.head
    }

    /// What is shown: the pending revision of an open gesture, else the head.
    #[must_use]
    pub fn shown(&self) -> &DocState {
        self.gesture.as_ref().map_or(&self.head, |g| &g.pending)
    }

    /// The id allocator, for the `next_id` a save writes.
    #[must_use]
    pub fn ids(&self) -> &IdAlloc {
        &self.ids
    }

    /// The undo cap.
    #[must_use]
    pub fn cap(&self) -> UndoCap {
        self.cap
    }

    /// Changes the undo cap; the oldest steps past it are dropped at once.
    pub fn set_cap(&mut self, cap: UndoCap) {
        self.cap = cap;
        self.evict();
    }

    /// The scope undo walks in.
    #[must_use]
    pub fn scope(&self) -> &Scope {
        &self.scope
    }

    /// The open gesture, if any.
    #[must_use]
    pub fn gesture(&self) -> Option<&Gesture> {
        self.gesture.as_ref()
    }

    /// The names of the steps undo and redo can reach, for the Edit menu.
    #[must_use]
    pub fn names(&self) -> HistoryNames {
        HistoryNames {
            undo: self.undo.iter().rev().take_while(|s| self.reaches(s)).map(|s| s.name.clone()).collect(),
            redo: self.redo.iter().rev().map(|s| s.name.clone()).collect(),
            gesture: self.gesture.as_ref().map(|g| g.name.clone()),
        }
    }

    /// Runs one change: the one way the document changes. An open gesture is finished first (it is what is shown).
    ///
    /// # Errors
    ///
    /// The [`Refusal`] of the body or of the settle, or [`RefusalCode::Broken`] when (in a debug build) the result
    /// would have faults the head did not have. The head, the steps and the redo list are then as they were; ids
    /// handed out to the dropped draft stay used.
    pub fn run<A>(
        &mut self,
        name: OpName,
        settle: &dyn Settle,
        body: &mut RunBody<'_, A>,
    ) -> Result<RunResult<A>, Refusal> {
        self.finish_open();
        let base = self.head.clone();
        let done = draft(&mut self.ids, &base, name, settle, body)?;
        let name = done.drafted.name.clone();
        let committed = match self.commit(&base, done.drafted, settle)? {
            Some(state) => {
                self.push_step(Change { name: name.clone(), before: base, after: state.clone() });
                self.head = state.clone();
                Committed::Step { name, state }
            }
            None => Committed::Unchanged,
        };
        Ok(RunResult { committed, applied: done.applied })
    }

    /// Pops the last step the scope reaches, the head going to the revision before it, and hands it to `then` for what
    /// becomes of it. With a gesture open, drops the gesture instead; at the bottom of the scope, says why nothing came
    /// off.
    fn pop_reached(&mut self, then: impl FnOnce(&mut History, Step) -> UndoOutcome) -> UndoOutcome {
        if let Some(gesture) = self.gesture.take() {
            return UndoOutcome::GestureDropped { name: gesture.name };
        }
        if !self.undo.back().is_some_and(|s| self.reaches(s)) {
            return match self.scope {
                Scope::Document => UndoOutcome::Nothing,
                Scope::Sketch(_) => UndoOutcome::AtSketchFloor,
            };
        }
        let Some(step) = self.undo.pop_back() else {
            return UndoOutcome::Nothing;
        };
        self.head = step.before.renumbered(self.fresh_rev());
        then(self, step)
    }

    /// Takes back the last step the scope reaches. With a gesture open, drops the gesture instead.
    pub fn undo(&mut self) -> UndoOutcome {
        self.pop_reached(|history, step| {
            let name = step.name.clone();
            history.redo.push(step);
            UndoOutcome::Undone { name }
        })
    }

    /// Brings back the last step taken back. With a gesture open, drops the gesture instead.
    pub fn redo(&mut self) -> UndoOutcome {
        if let Some(gesture) = self.gesture.take() {
            return UndoOutcome::GestureDropped { name: gesture.name };
        }
        let Some(step) = self.redo.pop() else {
            return UndoOutcome::Nothing;
        };
        self.head = step.after.renumbered(self.fresh_rev());
        let name = step.name.clone();
        self.undo.push_back(step);
        self.evict();
        UndoOutcome::Redone { name }
    }

    /// TAKES BACK AND FORGETS the last step the scope reaches: the head is the revision before it and no redo brings
    /// it back. For a step a tool laid on its way and put down without finishing (the curves a corner cut at a
    /// crossing, the corner never cut). The redo steps go too: they were made on top of the step forgotten, and
    /// bringing one back would bring the forgotten change with it. With a gesture open, drops the gesture instead, as
    /// undo does.
    pub fn take_back(&mut self) -> UndoOutcome {
        self.pop_reached(|history, step| {
            history.redo.clear();
            UndoOutcome::Undone { name: step.name }
        })
    }

    /// The last step undo reaches in the scope, if any: what it changed from and to, read before it is taken back.
    #[must_use]
    pub fn last_step(&self) -> Option<&Step> {
        self.undo.back().filter(|s| self.reaches(s))
    }

    /// Every step kept, the newest first, whatever the scope reaches.
    pub fn steps_back(&self) -> impl Iterator<Item = &Step> {
        self.undo.iter().rev()
    }

    /// Opens the scope of a sketch: undo now stops at the step on top, and the document's redo steps wait aside. An
    /// open gesture is finished first.
    pub fn enter_sketch(&mut self, sketch: Id<SketchRec>) -> SketchEntered {
        self.finish_open();
        if let Scope::Sketch(open) = &self.scope {
            return if open.sketch == sketch {
                SketchEntered::Entered
            } else {
                SketchEntered::AlreadyIn { sketch: open.sketch }
            };
        }
        self.scope = Scope::Sketch(SketchScope {
            sketch,
            floor: self.undo.back().map(|s| s.id),
            entry: self.head.clone(),
            outer_redo: core::mem::take(&mut self.redo),
        });
        SketchEntered::Entered
    }

    /// Leaves the sketch scope: the sketch's steps fold into one step named `folded` - or, folded with the step that
    /// made the sketch, named as that step - so one undo takes the whole
    /// session back and one redo brings it whole. A session that left the document as it found it makes no step and
    /// gives the document its redo steps back. An open gesture is finished first.
    pub fn leave_sketch(&mut self, folded: OpName) -> Committed {
        self.finish_open();
        let Scope::Sketch(scope) = core::mem::replace(&mut self.scope, Scope::Document) else {
            return Committed::Unchanged;
        };
        while self.undo.back().is_some_and(|s| scope.floor.is_none_or(|floor| s.id > floor)) {
            self.undo.pop_back();
        }
        self.redo.clear();
        if self.head.key == scope.entry.key {
            self.redo = scope.outer_redo;
            return Committed::Unchanged;
        }
        // A SKETCH MADE AND ENTERED AT ONCE FOLDS WITH ITS MAKING: the step that made it, the floor of the scope, goes
        // into the folded one, so one undo takes the sketch away whole with its lines; a floor step that did not make
        // the sketch (it held none before and none after) stays a step of its own
        let made = self.undo.back().is_some_and(|s| {
            Some(s.id) == scope.floor
                && s.before.view().sketch(scope.sketch).is_none()
                && s.after.view().sketch(scope.sketch).is_some()
        });
        // folded with its making, the step is named as the making was: the sketch is new, not edited
        let making = if made { self.undo.pop_back() } else { None };
        let name = making.as_ref().map_or(folded, |step| step.name.clone());
        let entry = making.map_or(scope.entry, |step| step.before);
        let state = self.head.clone();
        self.push_step(Change { name: name.clone(), before: entry, after: state.clone() });
        Committed::Step { name, state }
    }

    /// Finishes an open gesture before anything else moves the history.
    fn finish_open(&mut self) {
        if let Some(id) = self.gesture.as_ref().map(|g| g.id) {
            let _finished = self.gesture_finish(id);
        }
    }

    /// Whether undo in the current scope may take `step`: inside a sketch its own steps only.
    fn reaches(&self, step: &Step) -> bool {
        match &self.scope {
            Scope::Document => true,
            Scope::Sketch(scope) => scope.floor.is_none_or(|floor| step.id > floor),
        }
    }

    /// Turns a draft into a revision: `None` when it holds what `base` holds. The key reuses every part of `base`'s
    /// key whose store the draft still shares; the values are judged against the settle's specs.
    fn commit(&mut self, base: &DocState, drafted: Drafted, settle: &dyn Settle) -> Result<Option<DocState>, Refusal> {
        let Drafted { draft, name: _, touched } = drafted;
        if touched.is_empty() {
            return Ok(None);
        }
        let parts = KeyParts::of(&draft, self.reuse_for(base).as_ref());
        let key = parts.key();
        if key == base.key {
            return Ok(None);
        }
        // A STEP PAYS FOR THE STORE IT WROTE: the meta of the document (its title, its notes) holds no record, no
        // reference and no value, so a step writing it alone audits nothing and keeps the values of `base` - audited
        // whole and evaluated again, a title written on a document of 1000 parameters took 14.5 ms against 0.9 ms for
        // the whole key
        let meta_alone = touched.only(StoreKind::Meta);
        let mut audited = base.audited.clone().filter(|_| meta_alone);
        if cfg!(debug_assertions) && !meta_alone {
            let had = base.audited.clone().unwrap_or_else(|| Audited::whole(&base.doc));
            let now = had.after(Between { was: &base.doc, now: &draft });
            let faults: Vec<Fault> = now.faults.iter().filter(|f| !had.faults.contains(f)).cloned().collect();
            if !faults.is_empty() {
                return Err(Refusal { cause: RefusalCode::Broken { faults }, at: RefusalPlace::Whole });
            }
            audited = Some(now);
        }
        let same_values = meta_alone
            || base.parts.as_ref().is_some_and(|had| parts.same_but_sketches(had))
                && !values_written(Between { was: &base.doc, now: &draft });
        let evaluation = if same_values { Arc::clone(&base.evaluation) } else { Arc::new(evaluate(&draft, settle)) };
        Ok(Some(DocState {
            rev: self.fresh_rev(),
            doc: Arc::new(draft),
            evaluation,
            key,
            parts: Some(Arc::new(parts)),
            audited,
        }))
    }

    /// The revision whose key parts a commit on `base` reuses: `base`, or, for a frame of a held gesture (no parts),
    /// the revision its gesture began on. A part is reused only where the draft still shares its store with the
    /// revision the parts were taken of, so any keyed revision is a sound source.
    fn reuse_for<'a>(&'a self, base: &'a DocState) -> Option<Reuse<'a>> {
        let keyed = match &base.parts {
            Some(_) => base,
            None => &self.gesture.as_ref()?.before,
        };
        keyed.parts.as_deref().map(|parts| Reuse { doc: &keyed.doc, parts })
    }

    /// A frame of a held gesture made a revision of its own: its key taken (the parts of the revision the gesture
    /// began on reused where the frame shares their stores), its values the ones the frame was shown with. A keyed
    /// revision is answered as it is.
    fn keyed(&mut self, state: DocState) -> DocState {
        if state.parts.is_some() {
            return state;
        }
        let parts = KeyParts::of(&state.doc, self.reuse_for(&state).as_ref());
        DocState { rev: self.fresh_rev(), key: parts.key(), parts: Some(Arc::new(parts)), ..state }
    }

    /// Pushes a step made in the current scope; the redo steps of the scope go, the oldest steps past the cap go.
    fn push_step(&mut self, change: Change) {
        let Change { name, before, after } = change;
        let id = StepId { number: self.last_step.number.saturating_add(1) };
        self.last_step = id;
        let scope = match &self.scope {
            Scope::Document => ScopeTag::Document,
            Scope::Sketch(open) => ScopeTag::Sketch(open.sketch),
        };
        self.undo.push_back(Step { id, name, before, after, scope });
        self.redo.clear();
        self.evict();
    }

    /// Drops the oldest steps past the cap: the one place steps are evicted. A sketch floor names a step by id, so it
    /// needs no adjusting.
    fn evict(&mut self) {
        let cap = usize::from(self.cap.steps.get());
        while self.undo.len() > cap {
            self.undo.pop_front();
        }
    }

    fn fresh_rev(&mut self) -> DocRev {
        self.last_rev = self.last_rev.after();
        self.last_rev
    }
}

/// Opens an edit on `base`, runs the body and the settle, and closes the edit.
fn draft<A>(
    ids: &mut IdAlloc,
    base: &DocState,
    name: OpName,
    settle: &dyn Settle,
    body: &mut RunBody<'_, A>,
) -> Result<DraftDone<A>, Refusal> {
    let mut edit = Edit::open(base.clone(), ids, name);
    let applied = body(&mut edit)?;
    settle.settle(&mut edit)?;
    Ok(DraftDone { drafted: edit.close(), applied })
}
