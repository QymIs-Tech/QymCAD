//! The trials a check and a preview ask the kernel for, off the window's thread, and the answers kept per request.
//!
//! A field is checked on every keystroke and a preview is asked every frame. A kernel trial of a node takes from a
//! few milliseconds to seconds, so it never runs where it is asked: the ask waits on the desk ([`TrialDesk`]) until
//! the person has stopped typing for [`DEBOUNCE`], then runs as a job of the one job runner, and its answer is kept
//! for that request at that revision of the document and of the derived data. Until it lands the check gets
//! [`TrialAnswer::NotReady`], which judges nothing, and the preview is [`qymcad_ops::Preview::Pending`]. A newer ask
//! stops the trial of an older one.
//!
//! A trial of a request works on a scratch history made from a copy of the head: the request runs there through the
//! same edit door ([`qymcad_ops::run`]), the node it makes or changes is translated by the rebuild's translator
//! ([`body_operation`]) against the latest derived data, and the kernel tries it on copies
//! ([`qymcad_kernel_port::KernelSession::trial`]). Nothing lands, in the document or in the kernel. A check that asks
//! about a bare body operation ([`TrialProbe::trial_body`]) has that operation tried as it is, and its answer kept by
//! the operation itself.
//!
//! A trial never waits for the kernel ([`KernelHost::trial_if_free`]): while a rebuild holds the session, the trial
//! answers busy and its ask goes back on the desk to be tried after another pause, so a preview never queues behind a
//! rebuild of the revision it is about to replace.

use std::cell::RefCell;
use std::collections::{BTreeSet, VecDeque};
use std::num::NonZeroU16;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use qymcad_doc::{
    AnyId, Committed, ComponentRec, DocRev, DocState, DocView, Evaluation, FeatureKind, History, Id, Node, NodePlace,
    Refusal, RefusalCode, RefusalPlace, SketchRec, UndoCap,
};
use qymcad_jobs::{Job, JobEnd, JobId, JobWatch};
use qymcad_kernel_port::{
    Answer, BodyOperation, ChamferSize, FilletRadius, FirstLeg, KernelRefusal, NameId, Question, StationCount,
    TrialOutcome, Work,
};
use qymcad_mesh::Triangle3;
use qymcad_ops::{
    ApplyCtx, ContextPath, FeatureOp, Ghost, LegArrows, NewFeature, OpRequest, Operation, OpsSettle, PreviewBody,
    ReadAnswer, Ribbon, SketchReadings, SolveAnswer, StepDoes, TrialAnswer, TrialProbe, drag_sketch_on, read_sketch_on,
    run, solve_sketch_on,
};
use qymcad_phrase::{Phrase, key};
use qymcad_rebuild::{AskAnswer, Derived, DerivedRev, KernelHost, TrialTry, body_operation};
use qymcad_solver::sketch::{DiagnosisMemo, Drag, SketchProblem};
use qymcad_threads::ThreadBudget;

use crate::facts::Facts;
use crate::output::JobOut;

/// How long an ask waits after the last keystroke before its trial runs: the pause between two keys of a person
/// typing a number is under 200 ms, so a trial starts once per value typed, not once per key.
pub const DEBOUNCE: Duration = Duration::from_millis(250);

/// How many asks wait on the desk at once, and how many asks a look keeps current. One round of a tool asks more than
/// one trial: the check of a rounding asks the kernel whether the node fits and the preview asks for the body of the
/// request. Reported behaviour: with one place for a waiting ask, the two asks of a rounding took it from each other
/// every frame, each starting its pause afresh, so no pause ever passed, no trial ran, and the rounding stood "being
/// checked" for good. Four hold the asks of one check and its preview with room to spare; a newer ask pushes the
/// oldest out, so the asks of a value typed over stop counting.
const ASKS: usize = 4;

/// How many answers the desk keeps. A tool in hand asks about one request at a time and a check about a node or two;
/// sixteen hold the answers of a person stepping a value back and forth without a trial again.
const KEPT: usize = 16;

/// What a trial is asked about.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum TrialAsk {
    /// The request of a tool, for its preview.
    Request(Box<OpRequest>),
    /// A node of `kind` at `place` in the timeline of `part`, for the check of a node.
    Feature(Box<FeatureAsk>),
    /// A body operation as a check built it ([`TrialProbe::trial_body`]).
    Body(Box<BodyOperation>),
}

/// A node asked about by a check ([`TrialProbe::try_feature`]).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FeatureAsk {
    /// The part.
    pub(crate) part: Id<ComponentRec>,
    /// Where in its timeline.
    pub(crate) place: NodePlace,
    /// The node's operation.
    pub(crate) kind: FeatureKind,
}

/// What a trial works on: a request run on a scratch history, or a body operation tried as it is.
enum Tried {
    Request(OpRequest),
    Body(BodyOperation),
}

impl TrialAsk {
    /// The ask of the preview of `request`. A new node is asked as the check of that node asks it
    /// ([`TrialProbe::try_feature`]): both try the same node at the same place, and one trial answers both. Asked
    /// apart, the check and the preview of every command that makes a node built it twice: the trial of a shell of
    /// the propeller took 5.9 s against 3.0 s for its apply. A change of a node is asked as its check asks it too: the
    /// node as it would stand, tried right below the node above it ([`qymcad_ops::trial_place_of`]). Asked as the
    /// request, a change equal to the node stored committed nothing and drew no preview (a rounding reopened showed
    /// none until its value changed), and a refusal of the check found no trial to draw its ghost from.
    pub(crate) fn of_request(view: DocView<'_>, request: &OpRequest) -> TrialAsk {
        match request {
            OpRequest::Feature(FeatureOp::Create(new)) => {
                TrialAsk::Feature(Box::new(FeatureAsk { part: new.part, place: new.place, kind: new.spec.clone() }))
            }
            OpRequest::Feature(FeatureOp::Change(change)) => {
                let asked = view.timeline().node(change.node).and_then(|node| {
                    let place = qymcad_ops::trial_place_of(view, change.node)?;
                    Some(FeatureAsk { part: node.part, place, kind: change.spec.clone() })
                });
                asked.map_or_else(
                    || TrialAsk::Request(Box::new(request.clone())),
                    |ask| TrialAsk::Feature(Box::new(ask)),
                )
            }
            OpRequest::Feature(_)
            | OpRequest::Doc(_)
            | OpRequest::Value(_)
            | OpRequest::Sketch(_)
            | OpRequest::Timeline(_)
            | OpRequest::Assembly(_)
            | OpRequest::Land(_)
            | OpRequest::Paste(_)
            | OpRequest::Named(_)
            | OpRequest::Batch(_) => TrialAsk::Request(Box::new(request.clone())),
        }
    }

    /// What the trial works on.
    fn work(&self) -> Tried {
        match self {
            TrialAsk::Request(request) => Tried::Request(request.as_ref().clone()),
            TrialAsk::Feature(ask) => Tried::Request(OpRequest::Feature(FeatureOp::Create(Box::new(NewFeature {
                spec: ask.kind.clone(),
                part: ask.part,
                place: ask.place,
            })))),
            TrialAsk::Body(op) => Tried::Body(op.as_ref().clone()),
        }
    }
}

/// The revisions an answer holds for: the document's and the derived data's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Stamp {
    /// The revision of the document.
    pub(crate) doc: DocRev,
    /// The revision of the derived data.
    pub(crate) derived: DerivedRev,
}

/// The answer of one trial.
#[derive(Clone, Debug)]
pub(crate) struct TrialDone {
    /// What was asked.
    pub(crate) ask: TrialAsk,
    /// For which revisions.
    pub(crate) at: Stamp,
    /// Whether it lands.
    pub(crate) answer: TrialAnswer,
    /// What it would land, when it builds a body.
    pub(crate) outcome: Option<Arc<PreviewBody>>,
    /// The ghost of a rounding the kernel refused.
    pub(crate) ghost: Option<Ghost>,
    /// The arrows of the first legs of a chamfer the kernel refused.
    pub(crate) legs: Option<LegArrows>,
}

/// An ask waiting for the person to stop typing.
#[derive(Clone, Debug)]
pub(crate) struct Waiting {
    /// What is asked.
    pub(crate) ask: TrialAsk,
    /// For which revisions.
    pub(crate) at: Stamp,
    /// When it was asked last.
    since: Instant,
}

/// A trial running as a job.
#[derive(Clone, Debug)]
struct Running {
    id: JobId,
    ask: TrialAsk,
    at: Stamp,
}

/// Whether a look at the desk leaves the ask waiting for a trial.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Asking {
    /// A tool's check or preview: the trial runs once the person stops typing.
    Remember,
    /// The edit door's own check: it reads what is known and starts nothing, since the revision it reads is about to
    /// change.
    Only,
}

#[derive(Debug, Default)]
struct Desk {
    tried: VecDeque<TrialDone>,
    /// The asks waiting for their pause, oldest first, at most [`ASKS`].
    waiting: VecDeque<Waiting>,
    running: Vec<Running>,
    /// The asks looked at last, oldest first, at most [`ASKS`]: a trial running for one of them is still wanted, while
    /// it is looked at in the round of the ask that starts ([`TrialDesk::older_than`]).
    current: VecDeque<Looked>,
    /// The ask of the request the edit door applied last: its trial running is let finish when the tool is put down,
    /// and the rebuild of that request lands the body it built ([`TrialDesk::let_go`]).
    applied: Option<TrialAsk>,
}

/// An ask looked at, for which revisions, and when last.
#[derive(Clone, Debug, PartialEq)]
struct Looked {
    ask: TrialAsk,
    at: Stamp,
    seen: Instant,
}

impl Desk {
    /// `looked` made the newest of the current asks.
    fn note(&mut self, looked: Looked) {
        self.current.retain(|one| one.ask != looked.ask || one.at != looked.at);
        self.current.push_back(looked);
        while self.current.len() > ASKS {
            let _oldest = self.current.pop_front();
        }
    }

    /// `ask` waiting from `since`, unless it waits already; the oldest pushed out past [`ASKS`].
    fn wait(&mut self, ask: Waiting) {
        if self.waiting.iter().any(|one| one.at == ask.at && one.ask == ask.ask) {
            return;
        }
        self.waiting.push_back(ask);
        while self.waiting.len() > ASKS {
            let _oldest = self.waiting.pop_front();
        }
    }
}

/// The trials of one document: answers kept, the ask waiting, the jobs running. Behind a lock, because a check asks
/// through `&self`.
#[derive(Debug, Default)]
pub(crate) struct TrialDesk {
    desk: Mutex<Desk>,
    /// The readings of sketch problems, remembered by the problem: the one memo the badges, the freedom and the checks
    /// of a sketch read through.
    readings: Mutex<SketchReadings>,
}

impl TrialDesk {
    /// How many sketch problems the readings read anew ([`SketchReadings::read_anew`]).
    pub(crate) fn readings_anew(&self) -> u64 {
        self.readings.lock().unwrap_or_else(PoisonError::into_inner).read_anew()
    }

    fn desk(&self) -> MutexGuard<'_, Desk> {
        self.desk.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The answer kept for `ask` at `at`; none kept, the ask waits for a trial when `asking` remembers it.
    pub(crate) fn look(&self, ask: &TrialAsk, at: Stamp, now: Instant, asking: Asking) -> Option<TrialDone> {
        let mut desk = self.desk();
        if let Some(done) = desk.tried.iter().find(|d| d.at == at && d.ask == *ask) {
            return Some(done.clone());
        }
        if asking == Asking::Only {
            return None;
        }
        desk.note(Looked { ask: ask.clone(), at, seen: now });
        let running = desk.running.iter().any(|r| r.at == at && r.ask == *ask);
        if !running {
            desk.wait(Waiting { ask: ask.clone(), at, since: now });
        }
        None
    }

    /// The ask whose pause has passed at `now`, taken off the desk; an ask for revisions other than `current` is
    /// dropped, as its answer would hold for nothing shown.
    pub(crate) fn due(&self, now: Instant, current: Stamp) -> Option<Waiting> {
        let mut desk = self.desk();
        desk.waiting.retain(|w| w.at == current);
        let ready = desk.waiting.iter().position(|w| now.saturating_duration_since(w.since) >= DEBOUNCE)?;
        desk.waiting.remove(ready)
    }

    /// THE TRIALS RUNNING FOR AN ASK NO LONGER LOOKED AT, other than `ask`: the ones a newer ask stops. An ask the
    /// tool still looks at since `ask` began to wait - the check of the value whose preview starts - is wanted; an ask
    /// of a value typed over is looked at no more. Reported behaviour: 2, 3 and 4 typed into the radius of a rounding
    /// of a grid, the trial of 2 - still among the asks looked at last - ran its 15 s, holding the kernel, and the
    /// preview of 4 came after it and the trial of 3.
    pub(crate) fn older_than(&self, ask: &Waiting) -> Vec<JobId> {
        let desk = self.desk();
        let looked_since =
            |r: &Running| desk.current.iter().any(|one| one.ask == r.ask && one.at == r.at && one.seen >= ask.since);
        let wanted = |r: &Running| (r.ask == ask.ask && r.at == ask.at) || looked_since(r);
        desk.running.iter().filter(|r| !wanted(r)).map(|r| r.id).collect()
    }

    /// A trial of `ask` started as job `id`.
    pub(crate) fn started(&self, id: JobId, ask: Waiting) {
        self.desk().running.push(Running { id, ask: ask.ask, at: ask.at });
    }

    /// Whether job `id` is a trial of this desk.
    pub(crate) fn owns(&self, id: JobId) -> bool {
        self.desk().running.iter().any(|r| r.id == id)
    }

    /// The trial `id` landed with `done`: kept, the oldest answer going past [`KEPT`]. A trial that found the kernel
    /// busy is not an answer: its ask waits again from `now`.
    pub(crate) fn landed(&self, id: JobId, done: TrialDone, now: Instant) {
        let mut desk = self.desk();
        desk.running.retain(|r| r.id != id);
        if matches!(done.answer, TrialAnswer::Busy) {
            desk.wait(Waiting { ask: done.ask, at: done.at, since: now });
            return;
        }
        desk.tried.retain(|d| d.ask != done.ask || d.at != done.at);
        desk.tried.push_back(done);
        while desk.tried.len() > KEPT {
            desk.tried.pop_front();
        }
    }

    /// The trial `id` ended without an answer (stopped, or unwound).
    pub(crate) fn dropped(&self, id: JobId) {
        self.desk().running.retain(|r| r.id != id);
    }

    /// Every ask waiting and current let go; the trials running, to be stopped - but the trial of the request just
    /// applied, which the rebuild of that request takes its body from (stopped, the rebuild built the whole body again
    /// from nothing). The answers kept stay: a tool taken again on the same request reads them at once.
    pub(crate) fn let_go(&self) -> Vec<JobId> {
        let mut desk = self.desk();
        desk.waiting.clear();
        desk.current.clear();
        let applied = desk.applied.take();
        desk.running.iter().filter(|running| applied.as_ref() != Some(&running.ask)).map(|running| running.id).collect()
    }

    /// Every trial running, the trial of the request just applied among them: what a stop of the rebuild stops, so the
    /// lock of the kernel a trial holds is let go and the stopped run takes it at once.
    pub(crate) fn every_running(&self) -> Vec<JobId> {
        self.desk().running.iter().map(|running| running.id).collect()
    }

    /// The request applied, asked as its preview asked it: a trial of it running is not stopped by the put down.
    pub(crate) fn applying(&self, ask: TrialAsk) {
        self.desk().applied = Some(ask);
    }
}

/// The trials a check reads: the desk's answers at the revisions checked against, and sketch solves on the program's
/// thread budget.
pub(crate) struct Probe<'a> {
    /// The desk.
    pub(crate) desk: &'a TrialDesk,
    /// The revisions the check reads.
    pub(crate) at: Stamp,
    /// The time of the session's last tick: the clock the pause is measured by.
    pub(crate) now: Instant,
    /// Whether the check leaves its asks waiting.
    pub(crate) asking: Asking,
    /// The program's thread budget.
    pub(crate) threads: &'a ThreadBudget,
}

impl TrialProbe for Probe<'_> {
    /// The answer kept for the operation at the revisions checked; none kept, it waits on the desk for a trial.
    fn trial_body(&self, op: &BodyOperation) -> TrialAnswer {
        let ask = TrialAsk::Body(Box::new(op.clone()));
        self.desk.look(&ask, self.at, self.now, self.asking).map_or(TrialAnswer::NotReady, |done| done.answer)
    }

    fn try_feature(&self, part: Id<ComponentRec>, place: NodePlace, kind: &FeatureKind) -> TrialAnswer {
        let ask = TrialAsk::Feature(Box::new(FeatureAsk { part, place, kind: kind.clone() }));
        self.desk.look(&ask, self.at, self.now, self.asking).map_or(TrialAnswer::NotReady, |done| done.answer)
    }

    fn solve_sketch(&self, problem: &SketchProblem) -> SolveAnswer {
        let mut readings = self.desk.readings.lock().unwrap_or_else(PoisonError::into_inner);
        SolveAnswer::Solved(readings.solve(problem, self.threads))
    }

    fn drag_sketch(&self, problem: &SketchProblem, drag: Drag) -> SolveAnswer {
        SolveAnswer::Solved(drag_sketch_on(problem, drag, self.threads))
    }

    fn read_sketch(&self, problem: &SketchProblem) -> ReadAnswer {
        let mut readings = self.desk.readings.lock().unwrap_or_else(PoisonError::into_inner);
        ReadAnswer::Read(readings.read(problem, self.threads))
    }
    fn sketch_problem(&self, sketch: &SketchRec, evaluation: &Evaluation) -> SketchProblem {
        let mut readings = self.desk.readings.lock().unwrap_or_else(PoisonError::into_inner);
        readings.problem(sketch, evaluation)
    }
}

/// The trials a tool's hooks read before Apply ([`crate::SessionView::trials`], handed to a tool as its read's
/// probe): the ones the check a tool asks reads, at the revisions shown, so what a tool says of its request before
/// Apply (a dimension the others hold laid as a reference) is what the check and the run of that request find. A
/// trial of the kernel not known yet waits on the desk until the person stops typing, as for that check.
pub struct Trials<'s> {
    /// The probe of the check.
    pub(crate) probe: Probe<'s>,
}

impl TrialProbe for Trials<'_> {
    fn trial_body(&self, op: &BodyOperation) -> TrialAnswer {
        self.probe.trial_body(op)
    }

    fn try_feature(&self, part: Id<ComponentRec>, place: NodePlace, kind: &FeatureKind) -> TrialAnswer {
        self.probe.try_feature(part, place, kind)
    }

    fn solve_sketch(&self, problem: &SketchProblem) -> SolveAnswer {
        self.probe.solve_sketch(problem)
    }

    fn drag_sketch(&self, problem: &SketchProblem, drag: Drag) -> SolveAnswer {
        self.probe.drag_sketch(problem, drag)
    }

    fn read_sketch(&self, problem: &SketchProblem) -> ReadAnswer {
        self.probe.read_sketch(problem)
    }
    fn sketch_problem(&self, sketch: &SketchRec, evaluation: &Evaluation) -> SketchProblem {
        self.probe.sketch_problem(sketch, evaluation)
    }
}

/// The trials inside a trial job, answered by the job's own kernel and threads, never by the desk, so a trial never
/// waits for another trial. A body operation is tried on the document's kernel as the job tries its own
/// ([`KernelHost::trial_if_free`]). A node is tried as a job of its own would try it (`tried`), on a scratch history
/// of the same head, except the node the job tries itself: a request's check asks about the node the request makes
/// or changes before it is written, and the job tries that node right after the run, through the same translator and
/// door, so the first node asked is the job's own and is left to that trial ([`TrialAnswer::NotReady`]). Tried here
/// as well, every node a tool previews would be built twice, as the check and the preview asked apart built it
/// ([`TrialAsk::of_request`]).
struct InTrial<'a> {
    /// The job's work: its head, derived data, kernel and threads.
    work: &'a TrialWork,
    /// The job's stop.
    watch: &'a JobWatch<'a>,
    /// The node the job tries after its run: the first a check asked about.
    own: RefCell<Option<FeatureAsk>>,
}

impl<'a> InTrial<'a> {
    fn new(work: &'a TrialWork, watch: &'a JobWatch<'a>) -> InTrial<'a> {
        InTrial { work, watch, own: RefCell::new(None) }
    }
}

impl TrialProbe for InTrial<'_> {
    fn trial_body(&self, op: &BodyOperation) -> TrialAnswer {
        kernel_trial(self.work, op, self.watch).answer
    }

    fn try_feature(&self, part: Id<ComponentRec>, place: NodePlace, kind: &FeatureKind) -> TrialAnswer {
        let asked = FeatureAsk { part, place, kind: kind.clone() };
        {
            let mut own = self.own.borrow_mut();
            match own.as_ref() {
                None => {
                    *own = Some(asked);
                    return TrialAnswer::NotReady;
                }
                Some(own) if *own == asked => return TrialAnswer::NotReady,
                Some(_) => {}
            }
        }
        tried(self.work, &TrialAsk::Feature(Box::new(asked)), self.watch).answer
    }

    fn solve_sketch(&self, problem: &SketchProblem) -> SolveAnswer {
        SolveAnswer::Solved(solve_sketch_on(problem, &self.work.threads))
    }

    fn drag_sketch(&self, problem: &SketchProblem, drag: Drag) -> SolveAnswer {
        SolveAnswer::Solved(drag_sketch_on(problem, drag, &self.work.threads))
    }

    fn read_sketch(&self, problem: &SketchProblem) -> ReadAnswer {
        ReadAnswer::Read(Arc::new(read_sketch_on(problem, &self.work.threads, &mut DiagnosisMemo::default())))
    }
    fn sketch_problem(&self, sketch: &SketchRec, evaluation: &Evaluation) -> SketchProblem {
        qymcad_ops::sketch_problem(sketch, evaluation)
    }
}

/// What a trial job reads: all of it shared or copied, so the job runs off the window's thread.
pub(crate) struct TrialWork {
    /// What is tried, for which revisions.
    pub(crate) ask: Waiting,
    /// The head the trial starts from.
    pub(crate) head: DocState,
    /// The next id of the head's allocator, so the scratch hands out the ids the edit door would.
    pub(crate) next_id: u64,
    /// The latest derived data.
    pub(crate) derived: Arc<Derived>,
    /// The active context.
    pub(crate) context: ContextPath,
    /// The settle of the edit door.
    pub(crate) settle: OpsSettle,
    /// The document's kernel.
    pub(crate) kernel: KernelHost,
    /// The program's thread budget.
    pub(crate) threads: ThreadBudget,
}

/// The job of one trial.
pub(crate) fn trial_job(work: TrialWork) -> Box<dyn Job<JobOut>> {
    Box::new(move |watch: &JobWatch<'_>| {
        let tried = tried(&work, &work.ask.ask, watch);
        if watch.stop.asked() {
            return JobEnd::Stopped;
        }
        let Waiting { ask, at, .. } = work.ask;
        JobEnd::Finished(JobOut::Trial(Box::new(TrialDone {
            ask,
            at,
            answer: tried.answer,
            outcome: tried.outcome,
            ghost: tried.ghost,
            legs: tried.legs,
        })))
    })
}

/// What a trial found.
struct Found {
    answer: TrialAnswer,
    outcome: Option<Arc<PreviewBody>>,
    ghost: Option<Ghost>,
    legs: Option<LegArrows>,
}

/// The answer of a refusal.
fn refused(refusal: Refusal) -> Found {
    Found { answer: TrialAnswer::Refused(refusal), outcome: None, ghost: None, legs: None }
}

/// The answer of a kernel taken by a job: asked again.
fn busy() -> Found {
    Found { answer: TrialAnswer::Busy, outcome: None, ghost: None, legs: None }
}

/// The kernel's trial of `op`, without waiting for the session.
fn kernel_trial(work: &TrialWork, op: &BodyOperation, watch: &JobWatch<'_>) -> Found {
    match work.kernel.trial_if_free(op, watch.stop) {
        TrialTry::Tried(Ok(trial)) => {
            let fresh = fresh_faces(&work.derived, op, &trial);
            let world = part_world(work);
            let legs = first_legs(work, op);
            let outline: Arc<[qymcad_mesh::BorderRun]> = trial.built.face_borders().into();
            let outcome = Some(Arc::new(PreviewBody { trial, fresh, world, legs, outline }));
            Found { answer: TrialAnswer::Fits, outcome, ghost: None, legs: None }
        }
        TrialTry::Tried(Err(kernel)) => {
            let ghost = match ghost_of(work, op, &kernel) {
                GhostAsked::Drawn(ghost) => Some(ghost),
                GhostAsked::NoGhost => None,
                GhostAsked::KernelBusy => return busy(),
            };
            // the kernel lays the first legs of a chamfer it refuses as of one it builds: the arrows the person flips
            // an edge by stand at the refusal too
            let first = first_legs(work, op);
            let legs = (!first.is_empty()).then(|| LegArrows { legs: first, world: part_world(work) });
            Found { ghost, legs, ..refused(Refusal { cause: RefusalCode::Kernel(kernel), at: RefusalPlace::Whole }) }
        }
        TrialTry::Busy => busy(),
    }
}

/// Where the part the trial works in stands in the world: the trial's body and what is asked of it are laid in the
/// frame of the part.
fn part_world(work: &TrialWork) -> qymcad_math::Placement {
    let view = work.head.view();
    let part = qymcad_ops::component_worked_in(view, &work.context);
    qymcad_doc::component_world(&view, part, work.derived.assembly()).unwrap_or(qymcad_math::Placement::IDENTITY)
}

/// How many sections a ribbon of a ghost is asked at along an edge, from end to end: 24 lay an edge that is a quarter
/// circle of R5 in 23 chords, each within 0.003 mm of the arc - finer than a line of the view at the zoom an edge is
/// picked at.
const RIBBON_STATIONS: u32 = 24;

/// What the kernel answered of the ghost of a refused rounding.
enum GhostAsked {
    /// The ribbons it drew.
    Drawn(Ghost),
    /// No ghost for this work: not a rounding of a constant radius, no edge named, no ribbon laid.
    NoGhost,
    /// A job took the kernel between the trial and the question: the trial is asked again, not remembered without its
    /// ghost. Reported behaviour: the red preview of a refusal shown one time and not the next.
    KernelBusy,
}

/// THE GHOST OF A ROUNDING THE KERNEL REFUSED, asked right after its trial: the ribbon of its radius along each edge
/// the refusal names, where the person sees it run past a face.
fn ghost_of(work: &TrialWork, op: &BodyOperation, kernel: &KernelRefusal) -> GhostAsked {
    let Work::Fillet(ask) = &op.work else { return GhostAsked::NoGhost };
    let FilletRadius::Constant { radius } = ask.radius else { return GhostAsked::NoGhost };
    let Some(body) = op.source else { return GhostAsked::NoGhost };
    let Some(stations) = StationCount::of(RIBBON_STATIONS) else { return GhostAsked::NoGhost };
    let mut ribbons: Vec<Ribbon> = Vec::new();
    for edge in kernel.reason.edges() {
        match work.kernel.ask_if_free(&Question::BlendRibbon { body, edge, radius, stations }) {
            AskAnswer::Answer(Answer::BlendRibbon(sections)) if !sections.is_empty() => {
                ribbons.push(Ribbon { edge, sections });
            }
            AskAnswer::Busy | AskAnswer::NotReady => return GhostAsked::KernelBusy,
            AskAnswer::Answer(_) | AskAnswer::Refused(_) => {}
        }
    }
    if ribbons.is_empty() { GhostAsked::NoGhost } else { GhostAsked::Drawn(Ghost { ribbons, world: part_world(work) }) }
}

/// The face the first leg of each edge of the chamfer or the rounding of two legs `op` lies on, asked of the kernel
/// right after its trial: the work the rebuild translated, its edges flipped already resolved. Nothing for any other work, a chamfer whose every edge
/// is bevelled by one leg, or a kernel a job took between the trial and the question - the arrows come with the next
/// trial.
fn first_legs(work: &TrialWork, op: &BodyOperation) -> Vec<FirstLeg> {
    // a rounding of two legs lays its first legs as a bevel of the same legs does
    let ask = if let Work::Chamfer(ask) = &op.work {
        ask.clone()
    } else if let Work::Fillet(fillet) = &op.work
        && let Some(ask) = fillet.first_legs_ask()
    {
        ask
    } else {
        return Vec::new();
    };
    let Some(body) = op.source else { return Vec::new() };
    if matches!(ask.size, ChamferSize::Equal { .. }) && ask.sets.is_empty() {
        return Vec::new();
    }
    match work.kernel.ask_if_free(&Question::ChamferLegs { body, ask }) {
        AskAnswer::Answer(Answer::ChamferLegs(legs)) => legs,
        AskAnswer::Answer(_) | AskAnswer::Busy | AskAnswer::NotReady | AskAnswer::Refused(_) => Vec::new(),
    }
}

/// The triangles of the faces of the body `trial` lands that the body `op` works on does not have, by name: what the
/// node adds. A face the work leaves as it was keeps its name, so it is not among them; a face it cuts in pieces is
/// named anew and is, as the released preview filled it; with no body worked on, every face is.
fn fresh_faces(derived: &Derived, op: &BodyOperation, trial: &TrialOutcome) -> Arc<[Triangle3]> {
    // the derived bodies are keyed by node and slot; the kernel's key is their packing, which has no way back
    let worked = op.source.and_then(|source| {
        derived.bodies().iter().find(|(key, _)| key.kernel().ok() == Some(source)).map(|(_, body)| body)
    });
    let had: BTreeSet<NameId> =
        worked.map(|body| body.built.faces().iter().map(|face| face.name).collect()).unwrap_or_default();
    let mesh = trial.built.mesh();
    trial
        .built
        .faces()
        .iter()
        .filter(|face| !had.contains(&face.name))
        .flat_map(|face| face.face.triangles())
        .filter_map(|index| mesh.placed(*index))
        .collect()
}

/// Tries a body operation as it is, or runs a request on a scratch history and tries the node it makes or changes.
fn tried(work: &TrialWork, ask: &TrialAsk, watch: &JobWatch<'_>) -> Found {
    let request = match ask.work() {
        Tried::Body(op) => return kernel_trial(work, &op, watch),
        Tried::Request(request) => request,
    };
    let scratch_cap = UndoCap { steps: NonZeroU16::MIN };
    let mut scratch = History::from_state(&work.head, work.next_id, scratch_cap);
    let facts = Facts::new(Arc::clone(&work.derived), work.head.clone());
    let probe = InTrial::new(work, watch);
    let ctx = ApplyCtx { context: &work.context, facts: &facts, probe: &probe };
    let name = request.name(&work.head.view());
    let ran = scratch.run(name, &work.settle.reading(&facts), &mut |edit| run(&request, edit, &ctx));
    let ran = match ran {
        Ok(ran) => ran,
        Err(refusal) => return refused(refusal),
    };
    let fits = Found { answer: TrialAnswer::Fits, outcome: None, ghost: None, legs: None };
    // a command that makes a node and laid none is refused in words, as the released trial refused a command whose
    // run on the copy laid nothing (a status of its own, `cmd_failed`), not shown ready
    let laid_nothing = || match creates(&request) {
        Creates::Node => refused(Refusal::said(Phrase::new(key!("trial-laid-nothing")), RefusalPlace::Whole)),
        Creates::Nothing => Found { answer: TrialAnswer::Fits, outcome: None, ghost: None, legs: None },
    };
    // a change that names the node as it stands commits nothing, and the node is tried as the head holds it: a
    // feature reopened, or its old value typed back, previews its body
    let state = match ran.committed {
        Committed::Step { state, .. } => state,
        Committed::Unchanged => work.head.clone(),
    };
    let Some(node) = node_of(&request, &ran.applied.made) else { return laid_nothing() };
    match body_operation(&state, &work.derived, node) {
        Ok(Some(op)) => kernel_trial(work, &op, watch),
        Ok(None) => fits,
        Err(refusal) => refused(refusal),
    }
}

/// Whether a request is meant to lay a node.
enum Creates {
    /// It makes one.
    Node,
    /// It changes what stands, or makes no node.
    Nothing,
}

/// Whether `request` is meant to lay a node: a feature made, alone or named, or a batch with such a step.
fn creates(request: &OpRequest) -> Creates {
    match request {
        OpRequest::Feature(FeatureOp::Create(_)) => Creates::Node,
        OpRequest::Named(named) => creates(&named.request),
        OpRequest::Batch(batch) => {
            let made = batch.steps.iter().any(|step| match &step.does {
                StepDoes::Request(request) => matches!(creates(request), Creates::Node),
                StepDoes::MadeValue(_) | StepDoes::OnMade(_) => false,
            });
            if made { Creates::Node } else { Creates::Nothing }
        }
        OpRequest::Feature(_)
        | OpRequest::Doc(_)
        | OpRequest::Value(_)
        | OpRequest::Sketch(_)
        | OpRequest::Timeline(_)
        | OpRequest::Assembly(_)
        | OpRequest::Land(_)
        | OpRequest::Paste(_) => Creates::Nothing,
    }
}

/// The node a request makes or changes: the first node it made, else the node it names.
fn node_of(request: &OpRequest, made: &[AnyId]) -> Option<Id<Node>> {
    let made = qymcad_doc::first_node(made);
    made.or(match request {
        OpRequest::Feature(FeatureOp::Change(change)) => Some(change.node),
        OpRequest::Feature(_)
        | OpRequest::Doc(_)
        | OpRequest::Value(_)
        | OpRequest::Sketch(_)
        | OpRequest::Timeline(_)
        | OpRequest::Assembly(_)
        | OpRequest::Land(_)
        | OpRequest::Paste(_) => None,
        OpRequest::Named(named) => node_of(&named.request, &[]),
        OpRequest::Batch(batch) => batch.steps.iter().find_map(|step| match &step.does {
            StepDoes::Request(request) => node_of(request, &[]),
            StepDoes::MadeValue(_) | StepDoes::OnMade(_) => None,
        }),
    })
}
