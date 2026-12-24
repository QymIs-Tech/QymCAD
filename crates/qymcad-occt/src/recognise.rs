//! A mesh recognised into exact surfaces and built into faces: [`qymcad_meshfit::recognise`] finds the surfaces, the
//! edges and the corners, asking the kernel in rounds what each face came to ([`FaceTrial`]); the faces found are then
//! built on their surfaces and sewn (`qym_build_recognised`), or counted by kind with nothing built. What was found is
//! kept by the factory ([`Recognised`]): the count before Enter and the build after it recognise one mesh once - 14 s
//! of a handle of 178 032 triangles.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use qymcad_kernel_port::{RecogniseAsk, RecogniseStage, RecognisedKinds, RefusalReason, Stop};
use qymcad_math::Length;
use qymcad_mesh::Mesh;
use qymcad_meshfit::{
    FaceBuild, FaceTrial, FaceTrialReport, FaceTried, RecogniseRefusal, RecogniseSettings, Recognition,
};
use qymcad_threads::ThreadBudget;

use crate::bridge::{self, Context, Hearing, Refused, Shape};
use crate::session::Call;

/// THE KERNEL'S TRIAL OF THE FACES OF A RECOGNITION, face by face in one call of the bridge (`qym_try_recognised`):
/// every face built on its surface as the build builds it, the area it took of its surface measured exactly; a region
/// left as mesh takes the area of its triangles; then the faces sewn as the build sews them, and the sides no second
/// face met told against the face each stands on. So the rounds that hand a face back to the mesh where its shell does
/// not close see the same sewing the body gets.
struct Trial<'a> {
    /// What the recognition is worked with.
    asking: Asking<'a>,
    /// The distance the faces are held to.
    tolerance: Length,
}

impl FaceTrial for Trial<'_> {
    fn try_faces(&self, recognition: &Recognition, stop: &dyn Stop) -> FaceTrialReport {
        // a stopped recognition ends at its next phase; a trial it no longer waits for says every face failed
        let failed = FaceTried { build: FaceBuild::Failed, unsewn: 0 };
        if stop.asked() {
            return FaceTrialReport { faces: vec![failed; recognition.faces.len()] };
        }
        // the pool of the call that holds it already, else the pool for this one trial when nobody holds a thread: the
        // faces are measured and looked at side by side, a fifth of a trial's time on one thread
        let own = (!self.asking.cx.on_the_pool()).then(|| Call::within(self.asking.threads, Duration::ZERO));
        let cx = own.as_ref().map_or(self.asking.cx, |call| &call.cx);
        let hearing = Hearing { stop, tally: crate::ffi::QymWorkTally::default() };
        let heard = cx.hearing(&hearing);
        // a trial the bridge refused as a whole (a fault of the kernel) builds no face; the rounds then cut every
        // region into smooth walls, and leave as mesh what is refused to the last, which builds without the trial
        let faces = bridge::try_recognised(heard.cx(), recognition, self.tolerance)
            .unwrap_or_else(|_| vec![failed; recognition.faces.len()]);
        hearing.count_here();
        FaceTrialReport { faces }
    }
}

/// The recognition of `ask` in the rounds that ask the kernel what each face came to, and the distance its faces are
/// held to: what the build builds and the count counts, the one way both find it.
pub(crate) struct Found {
    recognition: Recognition,
    tolerance: Length,
}

/// THE RECOGNITIONS OF A FACTORY: what the meshes asked last came to, shared by every session, so the build after Enter
/// takes what the count before it found. Kept by the mesh itself - its lists, not a copy of them - and the bits of the
/// settings; a stop is no outcome and is not kept.
#[derive(Clone, Default)]
pub(crate) struct Recognised {
    kept: Arc<Mutex<Vec<Kept>>>,
}

/// How many recognitions are kept: the one counted, and the one of the value typed before it.
const KEPT: usize = 2;

/// What a recognition is worked with: the context of the kernel's calls, the threads its regions are tried for on, and
/// the stop asked every few thousand triangles.
#[derive(Clone, Copy)]
pub(crate) struct Asking<'a> {
    pub(crate) cx: &'a Context,
    pub(crate) threads: &'a ThreadBudget,
    pub(crate) stop: &'a dyn Stop,
}

/// What a recognition came to.
type Outcome = Result<Arc<Found>, Refused>;

/// A recognition kept, and what it was asked.
struct Kept {
    ask: Asked,
    outcome: Outcome,
}

/// A mesh and the bits of the settings it was recognised with.
struct Asked {
    mesh: Arc<Mesh>,
    tolerance: u64,
    sharp: u64,
    within: u64,
}

impl Asked {
    fn of(ask: &RecogniseAsk) -> Asked {
        Asked {
            mesh: Arc::clone(&ask.mesh),
            tolerance: ask.tolerance.share.to_bits(),
            sharp: ask.sharp.to_radians().to_bits(),
            within: ask.within.mm.to_bits(),
        }
    }

    fn same(&self, other: &Asked) -> bool {
        self.mesh.shares(&other.mesh)
            && self.tolerance == other.tolerance
            && self.sharp == other.sharp
            && self.within == other.within
    }
}

impl Recognised {
    /// What `ask` came to: as it was found before, else found now and kept. The lock is held for a look and a keep
    /// only.
    fn found(&self, asking: Asking<'_>, ask: &RecogniseAsk) -> Outcome {
        let asked = Asked::of(ask);
        if let Some(kept) = self.lock().iter().find(|kept| kept.ask.same(&asked)) {
            return kept.outcome.clone();
        }
        let outcome = found(asking, ask).map(Arc::new);
        if !matches!(&outcome, Err(refused) if matches!(refused.reason(), RefusalReason::Stopped)) {
            let mut kept = self.lock();
            kept.retain(|kept| !kept.ask.same(&asked));
            kept.insert(0, Kept { ask: asked, outcome: outcome.clone() });
            kept.truncate(KEPT);
        }
        outcome
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Kept>> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The regions of `ask` found in rounds with the kernel's trial.
fn found(asking: Asking<'_>, ask: &RecogniseAsk) -> Result<Found, Refused> {
    let at = "recognise/regions";
    let settings = RecogniseSettings { tolerance_factor: ask.tolerance, sharp: ask.sharp, within: ask.within };
    let tolerance = settings.tolerance(&ask.mesh).distance();
    let trial = Trial { asking, tolerance };
    let recognition = qymcad_meshfit::recognise(&ask.mesh, &settings, &trial, Some(asking.threads), asking.stop)
        .map_err(|refusal| match refusal {
            RecogniseRefusal::Stopped => Refused::of(RefusalReason::Stopped, at),
            RecogniseRefusal::NothingLeft { .. } => {
                Refused::of(RefusalReason::MeshNotRecognised { stage: RecogniseStage::Regions }, at)
            }
            RecogniseRefusal::FreeForm { regions } => Refused::of(RefusalReason::MeshIsFreeForm { faces: regions }, at),
        })?;
    Ok(Found { recognition, tolerance })
}

/// The body `ask` recognises: the regions found and built.
pub(crate) fn build(asking: Asking<'_>, kept: &Recognised, ask: &RecogniseAsk) -> Result<Shape, Refused> {
    let found = kept.found(asking, ask)?;
    bridge::build_recognised(asking.cx, &found.recognition, found.tolerance)
}

/// The faces of each kind the body `ask` recognises would hold, found as the build finds them, nothing built.
pub(crate) fn kinds(asking: Asking<'_>, kept: &Recognised, ask: &RecogniseAsk) -> Result<RecognisedKinds, Refused> {
    kept.found(asking, ask).map(|found| found.recognition.kinds())
}
