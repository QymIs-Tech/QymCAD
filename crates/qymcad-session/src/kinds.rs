//! The seat of the counts of surfaces a mesh body is found to hold before a recognition is built from it
//! ([`qymcad_ops::DerivedFacts::surface_kinds`]). The one job owned here: a count asked through the facts of a read
//! view is noted as wanted, started as a job of the one job runner by the next tick (the count asks the kernel in
//! rounds and takes seconds on a large mesh, and a frame never waits for it), and answered from what landed, for the
//! derived revision, the body and the settings it was asked with.
//!
//! The seat keeps the counts of the latest derived revision only: a count of a body as an earlier rebuild left it
//! answers nothing about the body now.

use std::collections::BTreeMap;
use std::sync::Arc;

use qymcad_jobs::{Job, JobEnd, JobId, JobKind, JobSpec, JobWatch, Stoppable};
use qymcad_kernel_port::{KindCounts, RecogniseAsk, RefusalReason};
use qymcad_mesh::Simplifying;
use qymcad_meshfit::RecogniseSettings;
use qymcad_ops::KindFacts;
use qymcad_phrase::{Phrase, key};
use qymcad_rebuild::{BodyKey, Derived, DerivedRev};

use crate::output::JobOut;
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
}

impl KindsKey {
    /// The key of a count of `body` in `derived` at `settings`.
    pub(crate) fn of(body: BodyKey, derived: &Derived, settings: RecogniseSettings) -> KindsKey {
        KindsKey {
            body,
            rev: derived.rev(),
            factor: settings.tolerance_factor.share.to_bits(),
            sharp: settings.sharp.to_radians().to_bits(),
            within: settings.within.mm.to_bits(),
        }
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
    settings: RecogniseSettings,
}

/// The counts asked, by what they were asked for.
#[derive(Default)]
pub(crate) struct KindsSeat {
    asked: BTreeMap<KindsKey, KindsState>,
    /// The jobs of counts nobody waits for any more, to be stopped.
    stale: Vec<JobId>,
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
    pub(crate) fn answer(&mut self, key: KindsKey, derived: &Arc<Derived>, settings: RecogniseSettings) -> KindFacts {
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
                self.asked.retain(|held, state| {
                    let waited = held.rev == key.rev && held.body != key.body;
                    match state {
                        KindsState::Running(id) if !waited => {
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
                let wanted = Wanted { derived: Arc::clone(derived), settings };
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
            let job = count_job(key.body, Arc::clone(&wanted.derived), wanted.settings, kernel.clone());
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
    /// and both are asked anew when a tool asks again; the counts landed keep their answer.
    pub(crate) fn let_go(&mut self) -> Vec<JobId> {
        let mut running = Vec::new();
        self.asked.retain(|_, state| match state {
            KindsState::Running(id) => {
                running.push(*id);
                false
            }
            KindsState::Wanted(_) => false,
            KindsState::Counted(_) | KindsState::Refused(_) | KindsState::Ended => true,
        });
        running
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

/// The spec of a count: quiet, stopped when nobody waits for it.
pub(crate) fn count_spec() -> JobSpec {
    quiet_spec(JobKind::Recognise, Phrase::new(key!("session-classify-running")), Stoppable::Yes)
}

/// The job counting the faces of each kind a recognition of `body` in `derived` builds: the recognition the node makes
/// ([`qymcad_kernel_port::KernelSession::recognised_kinds`], the rounds that ask the kernel what each face came to),
/// on the mesh the node recognises ([`qymcad_rebuild::BodyDerived::lighter`]: the body's mesh made lighter within the
/// simplification asked), asked of a kernel session of its own that holds no body, so the count before Enter reads
/// what Enter builds and holds no lock of the document. The lighter mesh is kept beside the body, and the build after
/// Enter takes it as made. A body not there ends without
/// an answer; a count the kernel refuses lands its reason, said on the bar as Enter would say it.
fn count_job(
    body: BodyKey,
    derived: Arc<Derived>,
    settings: RecogniseSettings,
    kernel: SideKernel,
) -> Box<dyn Job<JobOut>> {
    Box::new(move |watch: &JobWatch<'_>| {
        let Some(found) = derived.body(body) else { return JobEnd::Stopped };
        let stopped = || watch.stop.asked();
        let how = Simplifying { threads: Some(&kernel.settings.threads), stopped: &stopped };
        let Some(mesh) = found.lighter(settings.within, how) else { return JobEnd::Stopped };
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
