//! The rounds a recognition is built in, driven by trials that say what a kernel would: a face that is not built goes
//! to a free form and then to the mesh; a face at an unsewn side goes to the mesh where that sews more; a round that
//! sews no more is not taken.

use core::sync::atomic::{AtomicUsize, Ordering};

use qymcad_kernel_port::KindCounts;
use qymcad_meshfit::{
    FaceBuild, FaceTrial, FaceTrialReport, FaceTried, RecogniseSettings, RecognisedFace, Recognition, Stop,
    SurfaceKind, recognise,
};

use crate::specimens::{Counting, cylinder};

/// What a trial says of a face that is not a plane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    /// Not built.
    Fails,
    /// Built on its region, one side unsewn.
    Unsewn,
    /// Built on its region, five sides unsewn, whatever becomes of it - and five on every face left as mesh too.
    NeverCloses,
}

/// A trial that builds planes exactly and says `verdict` of every other face, counting its rounds.
struct Judging {
    verdict: Verdict,
    rounds: AtomicUsize,
}

impl Judging {
    fn new(verdict: Verdict) -> Judging {
        Judging { verdict, rounds: AtomicUsize::new(0) }
    }
}

impl FaceTrial for Judging {
    fn try_faces(&self, recognition: &Recognition, _: &dyn Stop) -> FaceTrialReport {
        self.rounds.fetch_add(1, Ordering::SeqCst);
        let faces = recognition
            .faces
            .iter()
            .map(|face| match face {
                RecognisedFace::Surface(face) if face.surface.kind() == SurfaceKind::Plane => {
                    FaceTried { build: FaceBuild::Built { area: face.region_area }, unsewn: 0 }
                }
                RecognisedFace::Surface(face) => match self.verdict {
                    Verdict::Fails => FaceTried { build: FaceBuild::Failed, unsewn: 0 },
                    Verdict::Unsewn => FaceTried { build: FaceBuild::Built { area: face.region_area }, unsewn: 1 },
                    Verdict::NeverCloses => FaceTried { build: FaceBuild::Built { area: face.region_area }, unsewn: 5 },
                },
                RecognisedFace::Mesh(_) => {
                    let unsewn = if self.verdict == Verdict::NeverCloses { 5 } else { 0 };
                    FaceTried { build: FaceBuild::Failed, unsewn }
                }
            })
            .collect();
        FaceTrialReport { faces }
    }
}

/// The regions of each kind among the faces.
fn kinds(found: &Recognition) -> KindCounts {
    let mut counts = KindCounts::default();
    for face in &found.faces {
        match face.kind() {
            Some(SurfaceKind::Plane) => counts.plane += 1,
            Some(SurfaceKind::Cylinder) => counts.cylinder += 1,
            Some(SurfaceKind::Cone) => counts.cone += 1,
            Some(SurfaceKind::Sphere) => counts.sphere += 1,
            Some(SurfaceKind::Torus) => counts.torus += 1,
            Some(SurfaceKind::Free) => counts.free += 1,
            Some(SurfaceKind::Helix) => counts.helix += 1,
            Some(SurfaceKind::Coil) => counts.coil += 1,
            None => counts.mesh += 1,
        }
    }
    counts
}

/// A row: what the trial says, what the cylinder must come to, how many rounds the trial is asked.
struct Row {
    verdict: Verdict,
    expected: KindCounts,
    rounds: usize,
}

#[test]
fn the_rounds_take_back_what_the_trial_refuses_and_keep_what_it_cannot_mend() {
    let mesh = cylinder(0.1).mesh().expect("a generated mesh");
    let walls = |cylinder: u32, mesh: u32| KindCounts { plane: 2, cylinder, mesh, ..KindCounts::default() };
    let table = [
        // failed: the wall is offered a free form, which no one surface over a whole turn holds, so it is left as mesh;
        // a second look finds nothing wrong
        Row { verdict: Verdict::Fails, expected: walls(0, 1), rounds: 2 },
        // unsewn: the wall goes back to the mesh, which sews; a second look finds every side met
        Row { verdict: Verdict::Unsewn, expected: walls(0, 1), rounds: 2 },
        // never closing: taking the wall back sews no more, so it stays
        Row { verdict: Verdict::NeverCloses, expected: walls(1, 0), rounds: 2 },
    ];
    let mut failures = Vec::new();
    for row in table {
        let trial = Judging::new(row.verdict);
        let found = recognise(&mesh, &RecogniseSettings::default(), &trial, &Counting::never()).expect("a recognition");
        let got = kinds(&found);
        if got != row.expected {
            failures.push(format!("{:?}: came to {got:?}, expected {:?}", row.verdict, row.expected));
        }
        let rounds = trial.rounds.load(Ordering::SeqCst);
        if rounds != row.rounds {
            failures.push(format!("{:?}: the trial was asked {rounds} times, expected {}", row.verdict, row.rounds));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
