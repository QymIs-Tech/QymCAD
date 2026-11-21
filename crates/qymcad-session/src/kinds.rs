//! The seat of the counts of surfaces a mesh body is found to hold before a recognition is built from it
//! ([`qymcad_ops::DerivedFacts::surface_kinds`]). The one job owned here: a count asked through the facts of a read
//! view is noted as wanted, started as a job of the one job runner by the next tick ([`qymcad_meshfit::classify`]
//! takes seconds on a large mesh, and a frame never waits for it), and answered from what landed, for the derived
//! revision, the body and the settings it was asked with.
//!
//! The seat keeps the counts of the latest derived revision only: a count of a body as an earlier rebuild left it
//! answers nothing about the body now.

use std::collections::BTreeMap;
use std::sync::Arc;

use qymcad_jobs::{Job, JobEnd, JobId, JobKind, JobSpec, JobWatch, Presence, Stoppable};
use qymcad_meshfit::{KindCounts, RecogniseSettings, classify};
use qymcad_ops::KindFacts;
use qymcad_phrase::{Phrase, key};
use qymcad_rebuild::{BodyKey, Derived, DerivedRev};

use crate::output::JobOut;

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
}

/// A count landed: the regions of each kind; the job it ran as tells which count it answers.
#[derive(Debug)]
pub(crate) struct Classified {
    counts: KindCounts,
}

impl KindsSeat {
    /// The answer for `key`: what landed, or that it runs; a key never asked is noted as wanted, with the derived data
    /// that holds its body, and the counts of other revisions are let go.
    pub(crate) fn answer(&mut self, key: KindsKey, derived: &Arc<Derived>, settings: RecogniseSettings) -> KindFacts {
        match self.asked.get(&key) {
            Some(KindsState::Counted(counts)) => KindFacts::Counted(*counts),
            Some(KindsState::Ended) => KindFacts::NotCounted,
            Some(KindsState::Wanted(_) | KindsState::Running(_)) => KindFacts::Counting,
            None => {
                self.asked.retain(|held, _| held.rev == key.rev);
                let wanted = Wanted { derived: Arc::clone(derived), settings };
                self.asked.insert(key, KindsState::Wanted(Box::new(wanted)));
                KindFacts::Counting
            }
        }
    }

    /// The counts wanted and not started, each taken as running: what the tick starts. `start` hands back the id of
    /// the job it started.
    pub(crate) fn start_wanted(&mut self, start: &mut dyn FnMut(Box<dyn Job<JobOut>>) -> JobId) {
        for (key, state) in &mut self.asked {
            let KindsState::Wanted(wanted) = state else { continue };
            let job = count_job(key.body, Arc::clone(&wanted.derived), wanted.settings);
            *state = KindsState::Running(start(job));
        }
    }

    /// A count landed as the job `id`; `false` when no count of the seat runs as that job.
    pub(crate) fn landed(&mut self, id: JobId, classified: &Classified) -> bool {
        self.settle(id, KindsState::Counted(classified.counts))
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
    JobSpec {
        kind: JobKind::Recognise,
        presence: Presence::Quiet,
        label: Phrase::new(key!("session-classify-running")),
        stoppable: Stoppable::Yes,
    }
}

/// The job counting the regions of `body` in `derived`: the one split a recognition makes ([`classify`]), on the mesh
/// the node recognises ([`qymcad_rebuild::BodyDerived::lighter`]: the body's mesh made lighter within the
/// simplification asked) and held to that distance, so the count before Enter reads what Enter builds from. The
/// lighter mesh is kept beside the body, and the build after Enter takes it as made: a sheet of 51 200 triangles took
/// 25 s to simplify, paid once. A body not there counts nothing and ends without an answer.
fn count_job(body: BodyKey, derived: Arc<Derived>, settings: RecogniseSettings) -> Box<dyn Job<JobOut>> {
    Box::new(move |watch: &JobWatch<'_>| {
        let Some(found) = derived.body(body) else { return JobEnd::Stopped };
        let mesh = found.lighter(settings.within);
        match classify(&mesh, &settings, watch.stop) {
            Ok(classification) => JobEnd::Finished(JobOut::Classified(Classified { counts: classification.counts })),
            Err(_stopped) => JobEnd::Stopped,
        }
    })
}
