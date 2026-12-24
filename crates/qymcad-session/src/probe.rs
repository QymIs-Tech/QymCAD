//! The trials a check and a preview ask the kernel for, off the window's thread, and the answers kept per request.
//!
//! A field is checked on every keystroke and a preview is asked every frame. A kernel trial of a node takes from a
//! few milliseconds to seconds, so it never runs where it is asked: the ask waits on the desk ([`TrialDesk`]) and runs
//! as a job of the one job runner - at the next tick where nothing was asked for [`DEBOUNCE`] before it, a region
//! clicked, and once the person has stopped typing for as long where it follows another ask. Its answer is kept for
//! that request at that revision of the document and of the derived data. Until it lands the check gets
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
use std::collections::BTreeSet;
use std::num::NonZeroU16;
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

use qymcad_doc::{
    AnyId, Committed, ComponentRec, DocRev, DocState, DocView, Evaluation, FeatureKind, History, Id, Node, NodePlace,
    Refusal, RefusalCode, RefusalPlace, SketchRec, UndoCap,
};
use qymcad_jobs::{Job, JobEnd, JobWatch};
use qymcad_kernel_port::{
    Answer, BodyOperation, ChamferSize, FilletRadius, FirstLeg, KernelRefusal, NameId, Question, StationCount,
    TrialOutcome, Work,
};
use qymcad_mesh::Triangle3;
use qymcad_ops::{
    ApplyCtx, ContextPath, FeatureOp, Ghost, LegArrows, NewFeature, OpRequest, Operation, OpsSettle, PreviewBody,
    ProblemOf, ReadAnswer, Ribbon, SolveAnswer, StepDoes, TrialAnswer, TrialProbe, drag_sketch_on, read_sketch_on, run,
    solve_sketch_on,
};
use qymcad_phrase::{Phrase, key};
use qymcad_rebuild::{AskAnswer, BodyDerived, Derived, DerivedRev, KernelHost, TrialTry, body_operation, mesh_trial};
use qymcad_solver::sketch::{DiagnosisMemo, Drag, SketchProblem};
use qymcad_threads::ThreadBudget;

use crate::facts::Facts;
use crate::output::JobOut;

mod desk;
pub(crate) use desk::{Asking, Previewed, TrialDesk, TrialStands, Waiting};

/// How long an ask that follows another waits before its trial runs: the pause between two keys of a person typing a
/// number is under 200 ms, so the keys after the first start one trial, not one each. An ask after a longer quiet waits
/// for nothing. Reported behaviour: every region of a drawing clicked for an extrusion showed its body a quarter of a
/// second late.
pub const DEBOUNCE: Duration = Duration::from_millis(250);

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
    /// The settle of the edit door.
    pub(crate) settle: &'a OpsSettle,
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

    fn solve_sketch(&self, problem: &SketchProblem, of: ProblemOf) -> SolveAnswer {
        let mut readings = self.desk.readings.lock().unwrap_or_else(PoisonError::into_inner);
        SolveAnswer::Solved(readings.solve(problem, of, self.threads))
    }

    fn drag_sketch(&self, problem: &SketchProblem, drag: Drag) -> SolveAnswer {
        SolveAnswer::Solved(drag_sketch_on(problem, drag, self.threads))
    }

    fn read_sketch(&self, problem: &SketchProblem, of: ProblemOf) -> ReadAnswer {
        let mut readings = self.desk.readings.lock().unwrap_or_else(PoisonError::into_inner);
        ReadAnswer::Read(readings.read(problem, of, self.threads))
    }
    fn sketch_problem(&self, sketch: &SketchRec, evaluation: &Evaluation) -> SketchProblem {
        let mut readings = self.desk.readings.lock().unwrap_or_else(PoisonError::into_inner);
        readings.problem(sketch, evaluation)
    }

    fn settle(&self) -> &OpsSettle {
        self.settle
    }
}

/// The trials a tool's hooks read before Apply ([`crate::SessionView::trials`], handed to a tool as its read's
/// probe): the ones the check a tool asks reads, at the revisions shown, so what a tool says of its request before
/// Apply (a dimension the others hold laid as a reference) is what the check and the run of that request find. A
/// trial of the kernel not known yet waits on the desk for the next tick or the pause of the typing, as for that check.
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

    fn solve_sketch(&self, problem: &SketchProblem, of: ProblemOf) -> SolveAnswer {
        self.probe.solve_sketch(problem, of)
    }

    fn drag_sketch(&self, problem: &SketchProblem, drag: Drag) -> SolveAnswer {
        self.probe.drag_sketch(problem, drag)
    }

    fn read_sketch(&self, problem: &SketchProblem, of: ProblemOf) -> ReadAnswer {
        self.probe.read_sketch(problem, of)
    }
    fn sketch_problem(&self, sketch: &SketchRec, evaluation: &Evaluation) -> SketchProblem {
        self.probe.sketch_problem(sketch, evaluation)
    }

    fn settle(&self) -> &OpsSettle {
        self.probe.settle()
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

    fn solve_sketch(&self, problem: &SketchProblem, _of: ProblemOf) -> SolveAnswer {
        SolveAnswer::Solved(solve_sketch_on(problem, &self.work.threads))
    }

    fn drag_sketch(&self, problem: &SketchProblem, drag: Drag) -> SolveAnswer {
        SolveAnswer::Solved(drag_sketch_on(problem, drag, &self.work.threads))
    }

    fn read_sketch(&self, problem: &SketchProblem, _of: ProblemOf) -> ReadAnswer {
        ReadAnswer::Read(Arc::new(read_sketch_on(problem, &self.work.threads, &mut DiagnosisMemo::default())))
    }
    fn sketch_problem(&self, sketch: &SketchRec, evaluation: &Evaluation) -> SketchProblem {
        qymcad_ops::sketch_problem(sketch, evaluation)
    }

    fn settle(&self) -> &OpsSettle {
        &self.work.settle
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
            shown(work, trial, Beside { had: faces_worked_on(&work.derived, op), legs: first_legs(work, op) })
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

/// What a trial's body is shown with: the faces that stood before it, and the first legs of a chamfer. None of either
/// for a node that works with no body the kernel holds.
#[derive(Default)]
struct Beside {
    had: BTreeSet<NameId>,
    legs: Vec<FirstLeg>,
}

/// The answer of a trial that built its body, as the view shows it.
fn shown(work: &TrialWork, trial: TrialOutcome, beside: Beside) -> Found {
    let fresh = fresh_faces(&trial, &beside.had);
    let outline: Arc<[qymcad_mesh::BorderRun]> = trial.built.face_borders().into();
    let outcome = Some(Arc::new(PreviewBody { trial, fresh, world: part_world(work), legs: beside.legs, outline }));
    Found { answer: TrialAnswer::Fits, outcome, ghost: None, legs: None }
}

/// The names of the faces of the body `op` works on; none with no body worked on.
fn faces_worked_on(derived: &Derived, op: &BodyOperation) -> BTreeSet<NameId> {
    // the derived bodies are keyed by node and slot; the kernel's key is their packing, which has no way back
    let worked = op.source.and_then(|source| {
        derived.bodies().iter().find(|(key, _)| key.kernel().ok() == Some(source)).map(|(_, body)| body)
    });
    worked.map(|body| face_names(body).collect()).unwrap_or_default()
}

/// The names of the faces of `body`.
fn face_names(body: &BodyDerived) -> impl Iterator<Item = NameId> + '_ {
    body.built.faces().iter().map(|face| face.name)
}

/// The triangles of the faces of the body `trial` lands that are not among `had`, the faces of the body worked on:
/// what the node adds. A face the work leaves as it was keeps its name, so it is not among them; a face it cuts in
/// pieces is named anew and is, as the released preview filled it; with no body worked on, every face is.
fn fresh_faces(trial: &TrialOutcome, had: &BTreeSet<NameId>) -> Arc<[Triangle3]> {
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
    match mesh_trial(&state, &work.derived, node, watch.stop) {
        Ok(Some(trial)) => {
            let had = trial.had.iter().filter_map(|key| work.derived.body(*key)).flat_map(face_names).collect();
            return shown(work, trial.outcome, Beside { had, legs: Vec::new() });
        }
        Ok(None) => {}
        Err(refusal) => return refused(refusal),
    }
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
                StepDoes::OnMadeBody(_) => true,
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
pub(crate) fn node_of(request: &OpRequest, made: &[AnyId]) -> Option<Id<Node>> {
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
            StepDoes::MadeValue(_) | StepDoes::OnMade(_) | StepDoes::OnMadeBody(_) => None,
        }),
    })
}
