//! A mesh recognised into exact surfaces and built into faces: [`qymcad_meshfit::recognise`] finds the surfaces, the
//! edges and the corners, asking the kernel in rounds what each face came to ([`FaceTrial`]); the faces found are then
//! built on their surfaces and sewn (`qym_build_recognised`), or counted by kind with nothing built.

use qymcad_kernel_port::{RecogniseAsk, RecogniseStage, RecognisedKinds, RefusalReason, Stop};
use qymcad_math::Length;
use qymcad_meshfit::{
    FaceBuild, FaceTrial, FaceTrialReport, FaceTried, RecogniseRefusal, RecogniseSettings, Recognition,
};

use crate::bridge::{self, Context, Refused, Shape};

/// THE KERNEL'S TRIAL OF THE FACES OF A RECOGNITION, face by face in one call of the bridge (`qym_try_recognised`):
/// every face built on its surface as the build builds it, the area it took of its surface measured exactly; a region
/// left as mesh takes the area of its triangles; then the faces sewn as the build sews them, and the sides no second
/// face met told against the face each stands on. So the rounds that hand a face back to the mesh where its shell does
/// not close see the same sewing the body gets.
struct Trial<'a> {
    /// The context of the session's calls.
    cx: &'a Context,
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
        // a trial the bridge refused as a whole (a fault of the kernel) builds no face; the rounds then give every
        // region its free form, then the mesh, which builds without the trial
        let faces = bridge::try_recognised(self.cx, recognition, self.tolerance)
            .unwrap_or_else(|_| vec![failed; recognition.faces.len()]);
        FaceTrialReport { faces }
    }
}

/// The recognition of `ask` in the rounds that ask the kernel what each face came to, and the distance its faces are
/// held to: what the build builds and the count counts, the one way both find it.
struct Found {
    recognition: Recognition,
    tolerance: Length,
}

/// The regions of `ask` found in rounds with the kernel's trial, the stop asked at least once per region.
fn found(cx: &Context, ask: &RecogniseAsk, stop: &dyn Stop) -> Result<Found, Refused> {
    let at = "recognise/regions";
    let settings = RecogniseSettings { tolerance_factor: ask.tolerance, sharp: ask.sharp, within: ask.within };
    let tolerance = settings.tolerance(&ask.mesh).distance();
    let trial = Trial { cx, tolerance };
    let recognition =
        qymcad_meshfit::recognise(&ask.mesh, &settings, &trial, stop).map_err(|refusal| match refusal {
            RecogniseRefusal::Stopped => Refused::of(RefusalReason::Stopped, at),
            RecogniseRefusal::NothingLeft { .. } => {
                Refused::of(RefusalReason::MeshNotRecognised { stage: RecogniseStage::Regions }, at)
            }
        })?;
    Ok(Found { recognition, tolerance })
}

/// The body `ask` recognises: the regions found and built.
pub(crate) fn build(cx: &Context, ask: &RecogniseAsk, stop: &dyn Stop) -> Result<Shape, Refused> {
    let Found { recognition, tolerance } = found(cx, ask, stop)?;
    bridge::build_recognised(cx, &recognition, tolerance)
}

/// The faces of each kind the body `ask` recognises would hold, found as the build finds them, nothing built.
pub(crate) fn kinds(cx: &Context, ask: &RecogniseAsk, stop: &dyn Stop) -> Result<RecognisedKinds, Refused> {
    found(cx, ask, stop).map(|found| found.recognition.kinds())
}
