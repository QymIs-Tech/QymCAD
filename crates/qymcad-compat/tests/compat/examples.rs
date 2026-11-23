//! The files of schema 2 opened as the person opens them - through the session's open door, with the real kernel -
//! and rebuilt: the bodies of every node the old bundle kept a mesh for come out with the volume of that mesh, within
//! what two tessellations of one body may differ by. The old meshes are the oracle: they are what the released
//! program showed for the same document.
//!
//! The examples the program shipped are the fixtures of this crate; the private samples of the machine are looked at
//! where they are, and passed over in words where they are not.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long a check waits for the jobs of one file: the slowest shipped example rebuilds in 6 s.
pub(crate) const PATIENCE: Duration = Duration::from_secs(300);

use qymcad_compat::stored_mesh;
use qymcad_doc::{FeatureKind, Id, Node, Producer};
use qymcad_home::{Home, RunId, UnixSecs};
use qymcad_jobs::RunMode;
use qymcad_kernel_port::{Answer, DiagnosticSink, Question};
use qymcad_mesh::Mesh;
use qymcad_occt::OcctFactory;
use qymcad_phrase::{Arg, Phrase, Said, Tone};
use qymcad_rebuild::{AskAnswer, BodyAsk, BodyKey, ShapeHeld};
use qymcad_session::{FileOutcome, FileRequest, NoJournal, NoRunsSeen, Session, SessionStart};
use qymcad_settings::GeneralSettings;
use qymcad_threads::{ThreadCount, ThreadPool};

use crate::old_bundle::{OldBundle, fixtures, name, open};
use crate::private_samples::every_sample;

/// The share of a body's diagonal its display mesh may stand off its exact surface at the normal quality: the sag of
/// one tessellation. Two tessellations of one body differ in volume by at most the area times twice the sag.
const NORMAL_SAG: f64 = 0.0015;

/// A fresh, empty folder for one check, under the build's temporary folder.
pub(crate) fn folder(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("qymcad-compat").join(name);
    let _gone = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("a folder for the check");
    root
}

/// A session on the real kernel in a home of its own, and the pool it computes on.
pub(crate) struct Bench {
    pub(crate) session: Session,
    _pool: ThreadPool,
}

/// Where the jobs of a check's session run.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Jobs {
    /// In place, inside the tick that starts them.
    InPlace,
    /// On the workers of the pool, as the window runs them.
    OnWorkers,
}

impl Bench {
    /// A session in `home`, its jobs run in place.
    fn new(home: &Path) -> Bench {
        Bench::with_jobs(home, Jobs::InPlace)
    }

    /// A session in `home`, its jobs run as `jobs` says.
    pub(crate) fn with_jobs(home: &Path, jobs: Jobs) -> Bench {
        let pool = ThreadPool::start(ThreadCount::new(4)).expect("a pool");
        let mode = match jobs {
            Jobs::InPlace => RunMode::Inline,
            Jobs::OnWorkers => RunMode::Threads { budget: pool.budget() },
        };
        let kernels = OcctFactory::start(&pool.budget(), &DiagnosticSink::silent()).expect("the kernel starts");
        let start = SessionStart {
            run: RunId::of_this_process(UnixSecs(1)),
            home: Home::under(home.to_path_buf()),
            general: GeneralSettings::default(),
            kernels: Arc::new(kernels),
            threads: pool.budget(),
            mode,
            view: crate::opening::opening_view(),
            journal: Box::new(NoJournal),
            diagnostics: DiagnosticSink::silent(),
            producer: Producer { build: "qymcad-compat checks".to_owned() },
            now: Instant::now(),
            runs: Arc::new(NoRunsSeen),
        };
        Bench { session: Session::new(start).expect("a session"), _pool: pool }
    }

    /// The answer of `question` about `body`, asked until the session is free to answer it.
    pub(crate) fn asked(&mut self, body: BodyKey, question: Question) -> AskAnswer {
        let ask = BodyAsk { reads: vec![body], question };
        for _ in 0..64 {
            match self.session.ask_kernel(&ask) {
                AskAnswer::Busy | AskAnswer::NotReady => self.settle(),
                answer @ (AskAnswer::Answer(_) | AskAnswer::Refused(_)) => return answer,
            }
        }
        self.session.ask_kernel(&ask)
    }

    /// The exact volume of `body` held by the kernel; `None` when it is not held or not answered.
    pub(crate) fn exact_volume(&mut self, body: BodyKey) -> Option<f64> {
        let held = body.kernel().ok()?;
        match self.asked(body, Question::Volume { body: held }) {
            AskAnswer::Answer(Answer::Volume(volume)) => Some(volume.mm3),
            AskAnswer::Answer(_) | AskAnswer::Refused(_) | AskAnswer::Busy | AskAnswer::NotReady => None,
        }
    }

    /// Ticks until no job runs, waiting for the workers, at most [`PATIENCE`]. Sixty-four ticks with no wait came back
    /// while the load of a file still ran on the workers, and every check after it read an empty document.
    pub(crate) fn settle(&mut self) {
        self.settle_until("the jobs", Instant::now() + PATIENCE);
    }

    /// Ticks until no job runs, `label` said when `until` passes first.
    pub(crate) fn settle_until(&mut self, label: &str, until: Instant) {
        loop {
            let tick = self.session.tick(Instant::now());
            if tick.running.is_empty() && tick.landed == 0 {
                return;
            }
            assert!(Instant::now() < until, "{label}: the jobs did not land");
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

/// The volume of a mesh and the most two tessellations of its body may differ in it by.
pub(crate) struct Measured {
    pub(crate) volume: f64,
    pub(crate) slack: f64,
}

/// The volume of `mesh` and its slack: the area times twice the sag of the normal quality.
pub(crate) fn measured(mesh: &Mesh) -> Measured {
    let area: f64 = mesh.placed_triangles().map(|t| t.area_vector().length() * 0.5).sum();
    let sag = NORMAL_SAG * mesh.bounds().diagonal();
    Measured { volume: mesh.volume(), slack: (area * 2.0 * sag).max(1e-6) }
}

/// A node of a private sample the released program refuses when it rebuilds the file, and what it said. Each row is
/// the released program's own rebuild of the file, run on its build of main (its bench, `rebuild error`); this build
/// refuses the node saying the same, and passes its body on as the released program did.
struct RefusedAsReleased {
    /// The path of the sample, from the folder of the samples.
    file: &'static str,
    /// The node.
    node: u64,
    /// What the released program said.
    said: ReleasedSaid,
}

/// What the released program said of a node it refused.
enum ReleasedSaid {
    /// `FilletRadiusTooBig`: a rounding whose radius is too big for the edges it found.
    RadiusTooBig(TooBig),
    /// `SourceBodyDeleted`: what the node was built on is deleted.
    BodyDeleted,
}

/// The numbers of a rounding too big: the radius asked, the edges refused, the most the edges found take, the smooth
/// edges passed over.
struct TooBig {
    /// The radius asked, mm.
    radius: f64,
    /// How many edges were refused.
    edges: f64,
    /// Where the largest radius every edge found takes stands, mm.
    up_to: Within,
    /// How many smooth edges were passed over.
    smooth: f64,
}

/// The nodes the released program refuses, and what this build says of them. The bridge's rounding R2:
/// `FilletRadiusTooBig { radius: 2.0, 1 issue, smooth_skipped: 4 }` as released, the largest radius its edge takes
/// said as the largest share of R2 the whole build takes: at least R1.4, which the kernel rounds that edge of that body
/// at, and under R2, which it refuses (the released program said 0.5, the largest of the shares 0.5, 0.25 and 0.1 it
/// tried). The axis of issue 239 on a face of a deleted body: `SourceBodyDeleted`.
/// The cooler's rounding R1 the released program refuses for 13 of its 22 edges, having lost 9 drawn with other chords
/// than the build that saved the file drew them; found within the bend of their lines, the rounding builds the body
/// the file kept.
const REFUSED_AS_RELEASED: [RefusedAsReleased; 2] = [
    RefusedAsReleased {
        file: "test_bridge_resize_body.qcad",
        node: 679,
        said: ReleasedSaid::RadiusTooBig(TooBig {
            radius: 2.0,
            edges: 1.0,
            up_to: Within { least: 1.4, under: 2.0 },
            smooth: 4.0,
        }),
    },
    RefusedAsReleased { file: "issue-239/project.qcad", node: 254, said: ReleasedSaid::BodyDeleted },
];

/// The phrase of the key `key` in `phrase`: itself, or nested in its arguments.
fn phrase_of<'p>(phrase: &'p Phrase, key: &str) -> Option<&'p Phrase> {
    if format!("{:?}", phrase.key).contains(&format!("\"{key}\"")) {
        return Some(phrase);
    }
    phrase.args.iter().find_map(|arg| match &arg.value {
        Arg::Phrase(inner) => phrase_of(inner, key),
        Arg::Count(_) | Arg::Length(_) | Arg::Angle(_) | Arg::Number(_) | Arg::Text(_) | Arg::List(_) => None,
    })
}

/// The number of the argument `name` of `phrase`.
fn number_of(phrase: &Phrase, name: &str) -> Option<f64> {
    phrase.args.iter().find(|arg| arg.name == name).and_then(|arg| match &arg.value {
        Arg::Length(length) => Some(length.mm),
        Arg::Angle(value) => Some(*value),
        Arg::Number(m) => Some(m.value),
        Arg::Count(c) => i32::try_from(*c).ok().map(f64::from),
        Arg::Text(_) | Arg::Phrase(_) | Arg::List(_) => None,
    })
}

/// The id of the datum a node of the kind `kind` holds, `None` for a node of no datum.
fn datum_of(kind: &FeatureKind) -> Option<u64> {
    if let FeatureKind::Plane(plane) = kind {
        return Some(plane.raw());
    }
    if let FeatureKind::Point(point) = kind {
        return Some(point.raw());
    }
    if let FeatureKind::Axis(axis) = kind {
        return Some(axis.raw());
    }
    None
}

/// Whether `words` say what `released` said: the radius too big with the same numbers, or the input gone.
fn says_as_released(words: &Phrase, released: &RefusedAsReleased) -> bool {
    let numbers = match &released.said {
        ReleasedSaid::BodyDeleted => return phrase_of(words, "rebuild-input-gone").is_some(),
        ReleasedSaid::RadiusTooBig(numbers) => numbers,
    };
    let Some(too_big) = phrase_of(words, "kernel-fillet-radius-too-big") else { return false };
    let takes = phrase_of(too_big, "kernel-fillet-takes-up-to");
    let same = |a: Option<f64>, b: f64| a.is_some_and(|a| (a - b).abs() <= 1e-9);
    same(number_of(too_big, "radius"), numbers.radius)
        && same(number_of(too_big, "edges"), numbers.edges)
        && same(number_of(too_big, "smooth"), numbers.smooth)
        && takes
            .and_then(|t| number_of(t, "radius"))
            .is_some_and(|up_to| up_to >= numbers.up_to.least && up_to < numbers.up_to.under)
}

/// Where a number stands: at least `least`, under `under`.
struct Within {
    least: f64,
    under: f64,
}

/// A body of a private sample whose kept mesh is not what the released program builds of the file: the bundle was
/// written by a build with a fault the released program has not, and the body is compared with the released program's
/// own rebuild of the file (its bench, `rebuild body volume`).
struct KeptFault {
    /// The path of the sample, from the folder of the samples.
    file: &'static str,
    /// The body.
    body: u64,
    /// Its volume as the released program rebuilds it, mm^3.
    released: f64,
}

/// How far a body may stand from the released program's rebuild of it, as a share: two tessellations of one body;
/// measured on these rows at most 0.015 per cent (the union of test-bspline, 1 298 928.3 against 1 299 123.7 of the
/// released mesh; the sweep of issue 239 to 0.0001 mm^3).
const RELEASED_SHARE: f64 = 0.0002;

/// The sweep of issue 239 the file holds as the misplacing build left it, 32 mm off (9.659 mm^3 kept), the released
/// program building it along the arc (20.768 mm^3); the union of test-bspline the file holds as the block (1 079 175.3
/// mm^3: the build that saved it refused the boss), the released program building it 1 299 123.7.
const KEPT_FAULTS: [KeptFault; 2] = [
    KeptFault { file: "issue-239/project.qcad", body: 323, released: 20.768 },
    KeptFault { file: "test-bspline.qcad", body: 1498, released: 1_299_123.688 },
];

/// Whether `path` is the sample `file` names.
fn is_sample(path: &Path, file: &str) -> bool {
    path.ends_with(file)
}

/// One thing the board said: its tone and the key of its words.
#[derive(Debug)]
struct Told {
    tone: Tone,
    key: String,
}

/// What opening and rebuilding one file found: a line per body compared, and what is wrong.
#[derive(Default)]
struct Found {
    lines: Vec<String>,
    wrong: Vec<String>,
}

/// The file `path` of schema 2 copied into a folder of its own, opened through the session, rebuilt; every body the
/// old bundle kept a mesh for compared with the body of the same node now. Opening takes the shapes the file kept; the
/// rebuild every node runs its operation in is asked for, as the person asks for it.
fn rebuilt(path: &Path, old: &OldBundle) -> Found {
    let label = name(path);
    let home = folder(&format!("home-{label}"));
    let copy = home.join(&label);
    fs::copy(path, &copy).expect("a copy of the file");
    let mut bench = Bench::new(&home);
    let opened = bench.session.file(FileRequest::Open(copy));
    bench.settle();
    bench.session.rebuild_everything();
    bench.settle();
    let mut found = Found { lines: Vec::new(), wrong: Vec::new() };
    let read = bench.session.read();
    let said: Vec<Told> = read
        .board()
        .history()
        .map(|told| Told { tone: told.notice.tone, key: format!("{:?}", told.notice.phrase.key) })
        .collect();
    if !matches!(opened, FileOutcome::Started(_)) {
        found.wrong.push(format!("{label}: it does not open: {opened:?}, said {said:?}"));
        return found;
    }
    let upgrade_said = said.iter().filter(|told| told.key.contains("upgrade-brought")).count();
    let refused: Vec<&Told> = said.iter().filter(|told| matches!(told.tone, Tone::Refusal | Tone::Error)).collect();
    if !refused.is_empty() {
        found.wrong.push(format!("{label}: refused on opening: {refused:?}"));
    }
    if upgrade_said != 1 {
        found.wrong.push(format!("{label}: the upgrade was said {upgrade_said} times: {said:?}"));
    }
    let derived = read.derived();
    // the node of a datum the released program numbered as its datum: a record and a node of schema 3 never share an
    // id, so the step gives the node another one
    let released_id = |node: Id<Node>| {
        let held = read.doc().timeline().in_order().find(|n| n.id == node).and_then(|n| datum_of(&n.kind));
        held.unwrap_or(node.raw())
    };
    let failed: Vec<u64> = derived.report().failed.iter().map(|f| released_id(f.node)).collect();
    for (failure, node) in derived.report().failed.iter().zip(&failed) {
        let words = failure.refusal.phrase();
        let as_released = REFUSED_AS_RELEASED
            .iter()
            .any(|r| is_sample(path, r.file) && r.node == *node && says_as_released(&words, r));
        if as_released {
            found.lines.push(format!("{label}: node {:?} refused as the released program refuses it", failure.node));
        } else {
            found.wrong.push(format!("{label}: node {:?} did not build: {words:?}", failure.node));
        }
    }
    for released in REFUSED_AS_RELEASED.iter().filter(|r| is_sample(path, r.file)) {
        if !failed.contains(&released.node) {
            found.wrong.push(format!("{label}: node {} builds, the released program refuses it", released.node));
        }
    }
    for (body, bytes) in &old.meshes {
        let Ok(old_mesh) = stored_mesh(bytes) else {
            found.wrong.push(format!("{label}: the mesh of body {body} does not read"));
            continue;
        };
        let before = measured(&old_mesh);
        let node: Id<Node> = crate::table::id(*body);
        let Some(now) = derived.body(BodyKey::own(node)) else {
            found
                .lines
                .push(format!("{label} body {body}: {:.3} mm^3 kept, no body of node {body} now", before.volume));
            found.wrong.push(format!("{label}: body {body} is not built"));
            continue;
        };
        if now.shape == ShapeHeld::None {
            found.wrong.push(format!("{label}: body {body} is the one the bundle kept, not rebuilt"));
        }
        let after = measured(now.built.mesh());
        let off = (after.volume - before.volume).abs();
        let slack = before.slack.max(after.slack);
        let mark = if off <= slack { "=" } else { "DIFFERS" };
        found.lines.push(format!(
            "{label} body {body}: {:.3} mm^3 kept, {:.3} mm^3 now, off {:.4} within {:.4} {mark}",
            before.volume, after.volume, off, slack
        ));
        if let Some(fault) = KEPT_FAULTS.iter().find(|k| is_sample(path, k.file) && k.body == *body) {
            let from_released = (after.volume - fault.released).abs();
            found.lines.push(format!(
                "{label} body {body}: the released program builds {:.3} mm^3, off {from_released:.4}",
                fault.released
            ));
            if from_released > RELEASED_SHARE * fault.released {
                found.wrong.push(format!(
                    "{label}: body {body} is {:.3} mm^3, the released program builds {:.3}",
                    after.volume, fault.released
                ));
            }
            continue;
        }
        if off > slack {
            found.wrong.push(format!(
                "{label}: body {body} is {:.3} mm^3, its old mesh {:.3} mm^3 (off {off:.4}, slack {slack:.4})",
                after.volume, before.volume
            ));
        }
    }
    found
}

/// Every file of `files` opened and rebuilt: the table of volumes and every fault gathered, the check printing the
/// table.
fn check_all(files: &[PathBuf]) -> Found {
    let mut all = Found::default();
    for path in files {
        let old = open(path);
        let found = rebuilt(path, &old);
        all.lines.extend(found.lines);
        all.wrong.extend(found.wrong);
    }
    all
}

#[test]
fn every_shipped_example_of_schema_two_rebuilds_into_the_bodies_its_bundle_kept() {
    let found = check_all(&fixtures());
    for line in &found.lines {
        println!("{line}");
    }
    assert!(found.wrong.is_empty(), "{}", found.wrong.join("\n"));
}

#[test]
fn every_private_sample_of_schema_two_rebuilds_into_the_bodies_its_bundle_kept() {
    let Some(files) = every_sample() else { return };
    let found = check_all(&files);
    for line in &found.lines {
        println!("{line}");
    }
    assert!(found.wrong.is_empty(), "{}", found.wrong.join("\n"));
}
