//! A mesh recognised into exact surfaces and built into faces: [`qymcad_meshfit::recognise`] finds the surfaces, the
//! edges and the corners, asking the kernel in rounds what each face came to ([`FaceTrial`]); the faces found are then
//! built on their surfaces and sewn (`qym_build_recognised`), or counted by kind with nothing built. What was found is
//! kept by the factory ([`Recognised`]): the count before Enter and the build after it recognise one mesh once - 14 s
//! of a handle of 178 032 triangles - and a build asked while the count runs waits for that one.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use qymcad_kernel_port::{GeomQuality, RecogniseAsk, RecogniseStage, RecognisedKinds, RefusalReason, Stop};
use qymcad_math::Length;
use qymcad_mesh::Mesh;
use qymcad_meshfit::{
    FaceBuild, FaceTrial, FaceTrialReport, FaceTried, RecogniseRefusal, RecogniseSettings, Recognition,
};
use qymcad_threads::ThreadBudget;

use crate::bridge::{self, Context, Hearing, HeldTo, Refused, Shape};
use crate::session::Call;

/// THE KERNEL'S TRIAL OF THE FACES OF A RECOGNITION, face by face in one call of the bridge (`qym_try_recognised`):
/// every face built on its surface as the build builds it, the area it took of its surface measured exactly; a region
/// left as mesh takes the area of its triangles; then the faces sewn as the build sews them, and the sides no second
/// face met told against the face each stands on. So the rounds that hand a face back to the mesh where its shell does
/// not close see the same sewing the body gets - and the same drawing: a face of a closed body left with a hole when it
/// is drawn is told as not built, and is mended as one.
struct Trial<'a> {
    /// What the recognition is worked with.
    asking: Asking<'a>,
    /// What the faces are held to.
    held: HeldTo,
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
        let faces = bridge::try_recognised(heard.cx(), recognition, self.held)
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
/// takes what the count before it found, or waits for it while it is being found. Kept by the mesh itself - its lists,
/// not a copy of them - and the bits of the settings; a stop is no outcome and is not kept.
///
/// One mesh at one setting is recognised by one asker at a time: the first asks the kernel, the others wait for its
/// outcome, each until its own stop is asked. The work goes on while any of them wants it ([`Wanted`]).
#[derive(Clone, Default)]
pub(crate) struct Recognised {
    shared: Arc<Shared>,
}

/// What the sessions of a factory share: the desk, and the word that a recognition ended.
#[derive(Default)]
struct Shared {
    desk: Mutex<Desk>,
    ended: Condvar,
}

/// The recognitions kept and the ones being made.
#[derive(Default)]
struct Desk {
    kept: Vec<Kept>,
    going: Vec<Arc<Going>>,
}

/// How many recognitions are kept: the one counted, and the one of the value typed before it.
const KEPT: usize = 2;

/// How long an asker waits for the recognition another makes before it asks its own stop again: a person who cancels
/// is let go within two frames of the view.
const HEARD_EVERY: Duration = Duration::from_millis(30);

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

/// A recognition being made, and who waits for it beside the one that makes it.
struct Going {
    ask: Asked,
    /// How many askers wait for it.
    waiting: AtomicUsize,
    /// Whether it was given up: its maker was told to stop while nobody waited. Never taken back - a phase that heard
    /// the stop told every face it tried as failed, and what follows must not be built on that.
    given_up: AtomicBool,
}

/// An asker waiting for a recognition another makes, counted for as long as it waits.
struct Waiting {
    on: Arc<Going>,
}

impl Waiting {
    fn on(going: &Arc<Going>) -> Waiting {
        going.waiting.fetch_add(1, Ordering::SeqCst);
        Waiting { on: Arc::clone(going) }
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        self.on.waiting.fetch_sub(1, Ordering::SeqCst);
    }
}

/// WHETHER A RECOGNITION IS WANTED STILL: the stop its phases ask. Asked once the stop of its maker is and nobody waits
/// for it, and asked from then on.
struct Wanted<'a> {
    own: &'a dyn Stop,
    going: &'a Going,
}

impl Stop for Wanted<'_> {
    fn asked(&self) -> bool {
        let given_up = &self.going.given_up;
        if !given_up.load(Ordering::SeqCst) && self.own.asked() && self.going.waiting.load(Ordering::SeqCst) == 0 {
            given_up.store(true, Ordering::SeqCst);
        }
        given_up.load(Ordering::SeqCst)
    }
}

/// The place of a recognition on the desk while it is made: taken off when it ends, by an unwind too, so an asker
/// waiting goes on - takes what was kept, or makes it itself.
struct Making<'a> {
    shared: &'a Shared,
    going: Arc<Going>,
}

impl Drop for Making<'_> {
    fn drop(&mut self) {
        self.shared.lock().going.retain(|going| !Arc::ptr_eq(going, &self.going));
        self.shared.ended.notify_all();
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Desk> {
        self.desk.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The desk after a recognition ended, or after [`HEARD_EVERY`].
    fn wait<'d>(&self, desk: MutexGuard<'d, Desk>) -> MutexGuard<'d, Desk> {
        let (woken, _) = self.ended.wait_timeout(desk, HEARD_EVERY).unwrap_or_else(PoisonError::into_inner);
        woken
    }
}

impl Recognised {
    /// What `ask` came to: as it was found before, as another asker finds it now, else found here and kept. The lock is
    /// held for a look and a keep only.
    fn found(&self, asking: Asking<'_>, ask: &RecogniseAsk) -> Outcome {
        let making = match self.kept_or_mine(asking.stop, ask) {
            Place::Kept(outcome) => return outcome,
            Place::Mine(making) => making,
        };
        let wanted = Wanted { own: asking.stop, going: &making.going };
        let outcome = found(Asking { stop: &wanted, ..asking }, ask).map(Arc::new);
        if !matches!(&outcome, Err(refused) if matches!(refused.reason(), RefusalReason::Stopped)) {
            // kept before the place is let go, so whoever waits finds it
            let mut desk = self.shared.lock();
            desk.kept.retain(|kept| !kept.ask.same(&making.going.ask));
            desk.kept.insert(0, Kept { ask: Asked::of(ask), outcome: outcome.clone() });
            desk.kept.truncate(KEPT);
        }
        outcome
    }

    /// What `ask` came to when it is kept - or once it is, where another makes it now - and the place to make it at
    /// when it is not. An asker whose `stop` is asked while it waits leaves with that.
    fn kept_or_mine(&self, stop: &dyn Stop, ask: &RecogniseAsk) -> Place<'_> {
        let asked = Asked::of(ask);
        let mut desk = self.shared.lock();
        loop {
            if let Some(kept) = desk.kept.iter().find(|kept| kept.ask.same(&asked)) {
                return Place::Kept(kept.outcome.clone());
            }
            let Some(going) = desk.going.iter().find(|going| going.ask.same(&asked)) else { break };
            let waiting = Waiting::on(going);
            while desk.going.iter().any(|going| Arc::ptr_eq(going, &waiting.on)) {
                if stop.asked() {
                    return Place::Kept(Err(Refused::of(RefusalReason::Stopped, "recognise/waiting")));
                }
                desk = self.shared.wait(desk);
            }
        }
        let going = Arc::new(Going { ask: asked, waiting: AtomicUsize::new(0), given_up: AtomicBool::new(false) });
        desk.going.push(Arc::clone(&going));
        Place::Mine(Making { shared: &self.shared, going })
    }
}

/// Where an asker stands: with an outcome, or making it.
enum Place<'a> {
    /// The outcome, kept or waited for.
    Kept(Outcome),
    /// Nobody makes it: this asker does.
    Mine(Making<'a>),
}

/// The regions of `ask` found in rounds with the kernel's trial.
fn found(asking: Asking<'_>, ask: &RecogniseAsk) -> Result<Found, Refused> {
    let at = "recognise/regions";
    let settings = RecogniseSettings { tolerance_factor: ask.tolerance, sharp: ask.sharp, within: ask.within };
    let tolerance = settings.tolerance(&ask.mesh).distance();
    // drawn as finely as a body of ordinary quality of the size of the mesh, whatever quality the view is set to: the
    // faces found, and their names, do not hang on how the body is shown
    let drawn = GeomQuality::Normal.step(Length::mm(ask.mesh.bounds().diagonal()));
    let trial = Trial { asking, held: HeldTo { tolerance, drawn } };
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
