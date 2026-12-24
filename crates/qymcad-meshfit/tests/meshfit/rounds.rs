//! The rounds a recognition is built in, driven by trials that say what a kernel would: a face that is not built goes
//! to smooth walls and then to the mesh; a face at an unsewn side goes to the mesh where that sews more; a round that
//! sews no more is not taken.

use core::sync::atomic::{AtomicUsize, Ordering};

use qymcad_kernel_port::KindCounts;
use qymcad_meshfit::{
    FaceBuild, FaceTrial, FaceTrialReport, FaceTried, RecogniseSettings, RecognisedFace, Recognition, Stop,
    SurfaceKind, recognise,
};
use qymcad_threads::{ThreadBudget, ThreadCount, ThreadPool};

use crate::shapes::sheet;
use crate::specimens::{Counting, cylinder};

/// What a trial says of a face that is not a plane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    /// Not built.
    Fails,
    /// Not built on a cylinder, a cone, a sphere or a torus; built on a fitted wall.
    FailsOnPrimitives,
    /// Built on its region, one side unsewn.
    Unsewn,
    /// Built on its region, five sides unsewn, whatever becomes of it - and five on every face left as mesh too.
    NeverCloses,
    /// Built on its region, five sides unsewn, as mesh too, while any face stands on a surface; sewn once all are mesh.
    ClosesAsMesh,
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
        let all_mesh = recognition.faces.iter().all(|face| matches!(face, RecognisedFace::Mesh(_)));
        let faces = recognition
            .faces
            .iter()
            .map(|face| match face {
                RecognisedFace::Surface(face) if face.surface.kind() == SurfaceKind::Plane => {
                    FaceTried { build: FaceBuild::Built { area: face.region_area }, unsewn: 0 }
                }
                RecognisedFace::Surface(face) => match self.verdict {
                    Verdict::FailsOnPrimitives if face.surface.kind() == SurfaceKind::Free => {
                        FaceTried { build: FaceBuild::Built { area: face.region_area }, unsewn: 0 }
                    }
                    Verdict::Fails | Verdict::FailsOnPrimitives => FaceTried { build: FaceBuild::Failed, unsewn: 0 },
                    Verdict::Unsewn => FaceTried { build: FaceBuild::Built { area: face.region_area }, unsewn: 1 },
                    Verdict::NeverCloses | Verdict::ClosesAsMesh => {
                        FaceTried { build: FaceBuild::Built { area: face.region_area }, unsewn: 5 }
                    }
                },
                RecognisedFace::Mesh(_) => {
                    let unsewn = match self.verdict {
                        Verdict::NeverCloses => 5,
                        Verdict::ClosesAsMesh if !all_mesh => 5,
                        Verdict::ClosesAsMesh | Verdict::Fails | Verdict::FailsOnPrimitives | Verdict::Unsewn => 0,
                    };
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
        // failed on the cylinder: no one surface holds a whole turn, so it is cut into walls that face one way - and
        // not a triangle of it is left as mesh
        Row {
            verdict: Verdict::FailsOnPrimitives,
            expected: KindCounts { plane: 2, free: 4, ..KindCounts::default() },
            rounds: 2,
        },
        // failed on every wall too: each has its borders put back on the sides of the mesh, is halved until it is too
        // small, then left as mesh
        Row { verdict: Verdict::Fails, expected: walls(0, 5), rounds: 6 },
        // unsewn: the wall goes back to the mesh, which sews; a second look finds every side met
        Row { verdict: Verdict::Unsewn, expected: walls(0, 1), rounds: 2 },
        // never closing: taking the wall back sews no more, nor does the whole mesh, so it stays
        Row { verdict: Verdict::NeverCloses, expected: walls(1, 0), rounds: 3 },
        // closing as mesh alone: taking the wall back sews no more, and its neighbours go back with it
        Row { verdict: Verdict::ClosesAsMesh, expected: KindCounts { mesh: 3, ..KindCounts::default() }, rounds: 3 },
    ];
    let mut failures = Vec::new();
    for row in table {
        let trial = Judging::new(row.verdict);
        let found =
            recognise(&mesh, &RecogniseSettings::default(), &trial, None, &Counting::never()).expect("a recognition");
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

/// A WALL REFUSED TO THE LAST IS LEFT AS MESH, however many triangles it has: a wave of 9 800 triangles whose every face
/// fails is halved round after round, and what the last of them leaves on a surface the kernel makes no face of goes
/// back to its triangles, so the body closes without it.
#[test]
fn a_dense_wall_refused_in_every_round_is_left_as_mesh_whole() {
    let mesh = sheet(30.0, 70, &|p| 2.0 * (p.x / 8.0).sin() * (p.y / 10.0).cos()).mesh().expect("a generated mesh");
    let trial = Judging::new(Verdict::Fails);
    let found = recognise(&mesh, &RecogniseSettings::default(), &trial, None, &Counting::never()).expect("recognised");
    let got = kinds(&found);
    assert!(got.mesh > 0 && got.mesh == qymcad_value::count32(found.faces.len()), "came to {got:?}");
    let rounds = trial.rounds.load(Ordering::SeqCst);
    assert!(rounds <= 8, "asked {rounds} times: six rounds of walls, the first and the last");
}

/// THE SAME FACES ON ANY NUMBER OF THREADS: a wave and a rounded bar, walls that fail cut again, recognised on the calling
/// thread and on budgets of 1, 2 and 8.
#[test]
fn a_mesh_is_recognised_alike_on_any_number_of_threads() {
    let wave = sheet(30.0, 70, &|p| 2.0 * (p.x / 8.0).sin() * (p.y / 10.0).cos());
    for soup in [wave, crate::shapes::rounded_bar(0.002)] {
        let mesh = soup.mesh().expect("a generated mesh");
        assert!(mesh.triangles().len() > 2_000, "GUARD: a mesh large enough to be spread");
        let on = |threads: Option<&ThreadBudget>| {
            let trial = Judging::new(Verdict::FailsOnPrimitives);
            recognise(&mesh, &RecogniseSettings::default(), &trial, threads, &Counting::never()).expect("recognised")
        };
        let alone = on(None);
        for threads in [1, 2, 8] {
            let pool = ThreadPool::start(ThreadCount::new(threads)).expect("a pool");
            assert!(on(Some(&pool.budget())) == alone, "other faces on {threads} threads");
        }
    }
}
