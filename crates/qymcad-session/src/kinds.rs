//! The seat of the counts of surfaces a mesh body is found to hold before a recognition is built from it
//! ([`qymcad_ops::DerivedFacts::surface_kinds`]). The one job owned here: a count asked through the facts of a read
//! view is noted as wanted, started as a job of the one job runner by the next tick (the count asks the kernel in
//! rounds and takes seconds on a large mesh, and a frame never waits for it), and answered from what landed, for the
//! derived revision, the body and the settings it was asked with.
//!
//! The seat keeps the counts of the latest derived revision only: a count of a body as an earlier rebuild left it
//! answers nothing about the body now.
//!
//! The count of a recognition just applied is let finish ([`KindsSeat::applying`]): the build waits for what it finds
//! and never finds it again, as the trial of a request applied is let finish for its rebuild.

use std::collections::BTreeMap;
use std::sync::{Arc, PoisonError};

use qymcad_doc::{AnyId, DocState, FeatureField, FeatureKind, FeatureValue, Id, Node, ValueKey};
use qymcad_jobs::{Job, JobEnd, JobId, JobKind, JobSpec, JobWatch, Stoppable};
use qymcad_kernel_port::{KindCounts, RecogniseAsk, RefusalReason};
use qymcad_math::{Angle, Length, Point3, Relative, Vec3};
use qymcad_mesh::{Mesh, Simplifying};
use qymcad_meshfit::RecogniseSettings;
use qymcad_ops::{KindFacts, MeshPart, OpRequest, PlaneHalf, PlaneSide};
use qymcad_phrase::{Phrase, key};
use qymcad_rebuild::{BodyKey, Derived, DerivedRev, mesh_within};

use crate::Session;
use crate::output::JobOut;
use crate::probe::node_of;
use crate::seat::quiet_spec;
use crate::side_kernel::SideKernel;

/// What a count is asked for: the body, the derived revision it was built at, and the settings, by the bits of their
/// numbers (two settings that print alike but differ in the last bit are two counts).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct KindsKey {
    body: BodyKey,
    rev: DerivedRev,
    factor: u64,
    sharp: u64,
    within: u64,
    of: PartKey,
}

/// What of the mesh is counted, by the bits of the numbers of its plane.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum PartKey {
    /// All of it.
    Whole,
    /// A side of a plane.
    Side { origin: Bits3, normal: Bits3, half: PlaneHalf },
}

/// The bits of three numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Bits3 {
    x: u64,
    y: u64,
    z: u64,
}

impl Bits3 {
    /// The bits of `v`.
    fn of(v: Vec3) -> Bits3 {
        Bits3 { x: v.x.to_bits(), y: v.y.to_bits(), z: v.z.to_bits() }
    }
}

impl PartKey {
    /// The key of `part`.
    fn of(part: MeshPart) -> PartKey {
        match part {
            MeshPart::Whole => PartKey::Whole,
            MeshPart::Side(PlaneSide { plane, half }) => PartKey::Side {
                origin: Bits3::of(plane.origin - Point3::ORIGIN),
                normal: Bits3::of(plane.normal.get()),
                half,
            },
        }
    }
}

/// What a count is made at: how strictly, and of what of the mesh, its plane in the frame of the body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CountOf {
    pub(crate) settings: RecogniseSettings,
    pub(crate) part: MeshPart,
}

impl KindsKey {
    /// The key of a count of `body` in `derived` as `of` says.
    pub(crate) fn of(body: BodyKey, derived: &Derived, of: CountOf) -> KindsKey {
        let CountOf { settings, part } = of;
        KindsKey {
            body,
            rev: derived.rev(),
            factor: settings.tolerance_factor.share.to_bits(),
            sharp: settings.sharp.to_radians().to_bits(),
            within: settings.within.mm.to_bits(),
            of: PartKey::of(part),
        }
    }

    /// The key of the count of what the recognition `node` of `state` builds: the mesh it reads as `derived` holds it,
    /// at the numbers it holds, read as the tool reads them for the count. `None` for a node that recognises nothing or
    /// a number at fault.
    fn of_node(state: &DocState, derived: &Derived, node: Id<Node>) -> Option<KindsKey> {
        let FeatureKind::MeshRecognised(recognised) = &state.view().node(node)?.kind else { return None };
        let number = |field| state.evaluation.number(&ValueKey::Feature(FeatureValue { node, field })).ok();
        let settings = RecogniseSettings {
            tolerance_factor: Relative::of(number(FeatureField::RecogniseTolerance)?),
            sharp: Angle::degrees(number(FeatureField::SharpAngle)?),
            within: Length::mm(number(FeatureField::Simplify)?.max(0.0)),
        };
        let of = CountOf { settings, part: MeshPart::Whole };
        Some(KindsKey::of(BodyKey::from(recognised.source), derived, of))
    }
}

impl Session {
    /// THE COUNT OF THE RECOGNITION `request` JUST MADE OR CHANGED IS LET FINISH where it runs: the build of the node
    /// waits for it. Reported behaviour: Enter pressed while the surfaces of a heavy mesh were counted stopped the
    /// count and recognised the mesh from its first triangle again.
    pub(crate) fn count_applied(&self, request: &OpRequest, made: &[AnyId]) {
        let host = &self.host;
        let nodes = made.iter().filter_map(|id| if let AnyId::Node(node) = id { Some(*node) } else { None });
        let key = nodes
            .chain(node_of(request, &[]))
            .find_map(|node| KindsKey::of_node(host.history.head(), &host.derived, node));
        host.kinds.lock().unwrap_or_else(PoisonError::into_inner).applying(key);
    }

    /// EVERY COUNT RUNNING IS LET GO, that of the recognition just applied among them, and handed back to be stopped:
    /// the recognition is taken back, or its rebuild stopped.
    pub(crate) fn counts_let_go(&self) -> Vec<JobId> {
        let mut seat = self.host.kinds.lock().unwrap_or_else(PoisonError::into_inner);
        seat.applied = None;
        seat.let_go()
    }
}

/// Where a count stands.
enum KindsState {
    /// Asked, waiting for the next tick to start it: the derived data holding the body, and the settings.
    Wanted(Box<Wanted>),
    /// Running as this job.
    Running(JobId),
    /// Landed.
    Counted(KindCounts),
    /// The kernel refused the recognition, for this reason.
    Refused(RefusalReason),
    /// Ended without an answer.
    Ended,
}

/// A count asked and not started yet.
struct Wanted {
    derived: Arc<Derived>,
    of: CountOf,
}

/// The counts asked, by what they were asked for.
#[derive(Default)]
pub(crate) struct KindsSeat {
    asked: BTreeMap<KindsKey, KindsState>,
    /// The jobs of counts nobody waits for any more, to be stopped.
    stale: Vec<JobId>,
    /// The count of the recognition applied last, while it runs: let finish, whoever asked it put down or not.
    applied: Option<JobId>,
}

/// A count landed: the faces of each kind, or the kernel's refusal; the job it ran as tells which count it answers.
#[derive(Debug)]
pub(crate) struct Classified {
    answer: CountAnswer,
}

/// What a count came to.
#[derive(Debug)]
enum CountAnswer {
    /// The faces of each kind.
    Counted(KindCounts),
    /// The kernel refused the recognition.
    Refused(RefusalReason),
}

impl KindsSeat {
    /// The answer for `key`: what landed, or that it runs; a key never asked is noted as wanted, with the derived data
    /// that holds its body, and the counts of other revisions, and those of the body going at other settings, are let
    /// go.
    pub(crate) fn answer(&mut self, key: KindsKey, derived: &Arc<Derived>, of: CountOf) -> KindFacts {
        match self.asked.get(&key) {
            Some(KindsState::Counted(counts)) => KindFacts::Counted(*counts),
            Some(KindsState::Refused(reason)) => KindFacts::Refused(reason.clone()),
            Some(KindsState::Ended) => KindFacts::NotCounted,
            Some(KindsState::Wanted(_) | KindsState::Running(_)) => KindFacts::Counting,
            None => {
                // a count of an earlier revision answers nothing any more, and one of this body at the settings before
                // these is waited for by nobody: its job is stopped by the next tick, and the counts landed keep their
                // answer - the settings put back are answered at once
                let stale = &mut self.stale;
                let applied = self.applied;
                self.asked.retain(|held, state| {
                    let waited = held.rev == key.rev && held.body != key.body;
                    match state {
                        KindsState::Running(id) if !waited && applied != Some(*id) => {
                            stale.push(*id);
                            false
                        }
                        KindsState::Wanted(_) => waited,
                        KindsState::Running(_)
                        | KindsState::Counted(_)
                        | KindsState::Refused(_)
                        | KindsState::Ended => held.rev == key.rev,
                    }
                });
                let wanted = Wanted { derived: Arc::clone(derived), of };
                self.asked.insert(key, KindsState::Wanted(Box::new(wanted)));
                KindFacts::Counting
            }
        }
    }

    /// The counts wanted and not started, each taken as running, counted by a session of `kernel` of its own: what
    /// the tick starts. `start` hands back the id of the job it started.
    pub(crate) fn start_wanted(&mut self, kernel: &SideKernel, start: &mut dyn FnMut(Box<dyn Job<JobOut>>) -> JobId) {
        for (key, state) in &mut self.asked {
            let KindsState::Wanted(wanted) = state else { continue };
            let job = count_job(key.body, Arc::clone(&wanted.derived), wanted.of, kernel.clone());
            *state = KindsState::Running(start(job));
        }
    }

    /// A count landed as the job `id`; `false` when no count of the seat runs as that job.
    pub(crate) fn landed(&mut self, id: JobId, classified: &Classified) -> bool {
        let state = match &classified.answer {
            CountAnswer::Counted(counts) => KindsState::Counted(*counts),
            CountAnswer::Refused(reason) => KindsState::Refused(reason.clone()),
        };
        self.settle(id, state)
    }

    /// Whether a count waits to be started.
    pub(crate) fn wants_any(&self) -> bool {
        self.asked.values().any(|state| matches!(state, KindsState::Wanted(_)))
    }

    /// The tool that asked is put down: the counts waiting are dropped, the ones running are handed back to be stopped,
    /// and both are asked anew when a tool asks again; the counts landed keep their answer, and the count of the
    /// recognition just applied goes on.
    pub(crate) fn let_go(&mut self) -> Vec<JobId> {
        let mut running = Vec::new();
        let applied = self.applied;
        self.asked.retain(|_, state| match state {
            KindsState::Running(id) if applied != Some(*id) => {
                running.push(*id);
                false
            }
            KindsState::Wanted(_) => false,
            KindsState::Running(_) | KindsState::Counted(_) | KindsState::Refused(_) | KindsState::Ended => true,
        });
        running
    }

    /// The recognition applied, by the count of what it builds: that count running is not stopped by the put down.
    fn applying(&mut self, key: Option<KindsKey>) {
        let state = key.and_then(|key| self.asked.get(&key));
        self.applied = if let Some(KindsState::Running(id)) = state { Some(*id) } else { None };
    }

    /// The jobs of counts nobody waits for any more, taken out to be stopped.
    pub(crate) fn take_stale(&mut self) -> Vec<JobId> {
        std::mem::take(&mut self.stale)
    }

    /// The job `id` ended without an answer; `false` when no count of the seat runs as that job.
    pub(crate) fn ended(&mut self, id: JobId) -> bool {
        self.settle(id, KindsState::Ended)
    }

    /// The count running as `id` put in `to`.
    fn settle(&mut self, id: JobId, to: KindsState) -> bool {
        self.applied = self.applied.filter(|applied| *applied != id);
        let found =
            self.asked.values_mut().find(|state| matches!(state, KindsState::Running(running) if *running == id));
        match found {
            Some(state) => {
                *state = to;
                true
            }
            None => false,
        }
    }
}

/// How the side of a mesh is made lighter: within what, and on which threads, till it is stopped.
#[derive(Clone, Copy)]
struct WithinHow<'a> {
    within: Length,
    how: Simplifying<'a>,
}

/// The mesh the recognition of `side` of `mesh` reads after Enter: cut as the node of the split cuts it, and made
/// lighter as the node of the recognition does. `None` where the plane misses the mesh, or the cut is stopped.
fn side_within(mesh: &Mesh, side: PlaneSide, by: WithinHow<'_>) -> Option<Arc<Mesh>> {
    let halves = mesh.halves(side.plane, by.how.stopped).ok()?;
    let half = match side.half {
        PlaneHalf::Below => halves.below,
        PlaneHalf::Above => halves.above,
    };
    mesh_within(&half, by.within, by.how).map(Arc::new)
}

/// The spec of a count: quiet, stopped when nobody waits for it.
pub(crate) fn count_spec() -> JobSpec {
    quiet_spec(JobKind::Recognise, Phrase::new(key!("session-classify-running")), Stoppable::Yes)
}

/// The job counting the faces of each kind a recognition of `body` in `derived` builds: the recognition the node makes
/// ([`qymcad_kernel_port::KernelSession::recognised_kinds`], the rounds that ask the kernel what each face came to),
/// on the mesh the node recognises ([`qymcad_rebuild::BodyDerived::lighter`]: the body's mesh made lighter within the
/// simplification asked), asked of a kernel session of its own that holds no body, so the count before Enter reads
/// what Enter builds and holds no lock of the document. The lighter mesh is kept beside the body, and the build after
/// Enter takes it as made. The side of a plane
/// is cut first ([`side_within`]). A body not there, or a plane that misses it, ends without an answer; a count the
/// kernel refuses lands its reason, said on the bar as Enter would say it.
fn count_job(body: BodyKey, derived: Arc<Derived>, of: CountOf, kernel: SideKernel) -> Box<dyn Job<JobOut>> {
    Box::new(move |watch: &JobWatch<'_>| {
        let Some(found) = derived.body(body) else { return JobEnd::Stopped };
        let stopped = || watch.stop.asked();
        let how = Simplifying { threads: Some(&kernel.settings.threads), stopped: &stopped };
        let CountOf { settings, part } = of;
        let mesh = match part {
            MeshPart::Whole => found.lighter(settings.within, how),
            MeshPart::Side(side) => side_within(found.built.mesh(), side, WithinHow { within: settings.within, how }),
        };
        let Some(mesh) = mesh else { return JobEnd::Stopped };
        let ask =
            RecogniseAsk { mesh, tolerance: settings.tolerance_factor, sharp: settings.sharp, within: settings.within };
        let session = kernel.session();
        match session.recognised_kinds(&ask, watch.stop) {
            Ok(kinds) => {
                JobEnd::Finished(JobOut::Classified(Classified { answer: CountAnswer::Counted(kinds.counts) }))
            }
            Err(refused) if refused.reason == RefusalReason::Stopped => JobEnd::Stopped,
            Err(refused) => {
                JobEnd::Finished(JobOut::Classified(Classified { answer: CountAnswer::Refused(refused.reason) }))
            }
        }
    })
}
