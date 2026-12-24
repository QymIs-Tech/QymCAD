//! THE SPEED OF THE PROGRAM ON ITS OWN DOORS, one document per process, measured as the released program's numbers
//! were (`bench-old` beside the tree): open, full rebuild three times, the two largest sketches dragged, and the
//! trial and the apply of a fillet, a shell and a hole on the heaviest body. Every door is the one the window calls:
//! [`Session::file`] and its jobs on the pool, [`Session::rebuild_everything`], [`Session::gesture`] with the drag of
//! the sketch, [`OpDoor::preview`] for the trial and [`Session::run`] for the apply.
//!
//! Usage: `speed <file.qcad> [all | trials | drag-only | rebuild-only]`. Every number is printed as a
//! `R\t<area>\t<what>\t<value>` line, each with the load of the machine (`L` lines) beside it.

mod meter;
mod sketch;
mod trial;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use qymcad_doc::Producer;
use qymcad_home::{Home, RunId, UnixSecs};
use qymcad_jobs::RunMode;
use qymcad_kernel_port::DiagnosticSink;
use qymcad_math::{Angle, Point3};
use qymcad_occt::OcctFactory;
use qymcad_ops::OpDoor;
use qymcad_session::{FileOutcome, FileRequest, NewKind, NoJournal, NoRunsSeen, Session, SessionStart};
use qymcad_settings::GeneralSettings;
use qymcad_threads::{ThreadCount, ThreadPool};
use qymcad_view::{Camera, Orbit, Projection, Scale, SceneExtent, ScreenPoint, ScreenRect, ScreenVec, View};

use crate::meter::{Cost, Meter, load, status_kb};

/// How long the bench waits for its jobs before it calls the wait a fault: the slowest rebuild of the samples took 26 s
/// on the released program.
const PATIENCE: Duration = Duration::from_secs(600);

/// The pause between two ticks while a job runs: the window ticks once a frame, 16 ms; a millisecond keeps the measure
/// of a landing within a millisecond of it.
const POLL: Duration = Duration::from_millis(1);

/// How long a loop for a profile lasts.
const PROFILE_SPAN: Duration = Duration::from_secs(20);

/// What the bench is asked to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// Open, rebuild, sketches.
    All,
    /// Open, rebuild, sketches, and the trials of a fillet, a shell and a hole.
    Trials,
    /// The largest sketch dragged for 20 s, for a profile.
    DragOnly,
    /// Open and three rebuilds, for a profile.
    RebuildOnly,
    /// Open only, and the file saved by the program kept beside the homes.
    OpenOnly,
    /// The file opened again and again for 20 s, for a profile.
    OpenLoop,
    /// The largest sketch dragged and released again and again for 20 s, for a profile.
    ReleaseOnly,
    /// Open, then the drags of the two largest sketches only: the rows of the sketch, paired between two builds.
    DragRows,
    /// Open, then the last node of the timeline deleted alone, as the tree deletes it, and undone.
    DeleteLast,
    /// Open, then the radius of the last rounding typed 2, 3 and 4 a pause apart, as a person retypes it.
    Retype,
}

/// What a line of output is about.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Area {
    Doc,
    Open,
    Reopen,
    Rebuild,
    Sketch,
    Trial,
    Apply,
    Mem,
}

impl std::fmt::Display for Area {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Area::Doc => "doc",
            Area::Open => "open",
            Area::Reopen => "reopen",
            Area::Rebuild => "rebuild",
            Area::Sketch => "sketch",
            Area::Trial => "trial",
            Area::Apply => "apply",
            Area::Mem => "mem",
        })
    }
}

/// A line of output.
pub(crate) fn row(area: Area, what: &str, value: impl std::fmt::Display) {
    let mut out = std::io::stdout().lock();
    let _written = writeln!(out, "R\t{area}\t{what}\t{value}");
}

/// The load of the machine now.
pub(crate) fn load_row(at: &str) {
    let mut out = std::io::stdout().lock();
    let _written = writeln!(out, "L\tload\t{at}\t{}", load());
}

/// Milliseconds, one decimal.
pub(crate) fn ms(d: Duration) -> String {
    format!("{:.1}", d.as_secs_f64() * 1000.0)
}

/// A cost as one line.
pub(crate) fn cost_row(area: Area, what: &str, cost: Cost) {
    row(
        area,
        what,
        format!(
            "wall {} ms, work {} ms, cpu {} ms, waited {} ms, load {}",
            ms(cost.wall),
            ms(cost.work),
            ms(cost.cpu),
            ms(cost.waited),
            load()
        ),
    );
}

fn mem_row(at: &str) {
    row(Area::Mem, at, format!("rss {} MB, peak {} MB", status_kb("VmRSS:") / 1024, status_kb("VmHWM:") / 1024));
}

/// The view a document opens with.
fn opening_view() -> View {
    let deg = Angle::degrees;
    View::Space(Camera {
        frame: qymcad_math::Placement::IDENTITY,
        orbit: Orbit { yaw: deg(-45.0), pitch: deg(30.0), roll: deg(0.0) },
        target: Point3::ORIGIN,
        scale: Scale::px_per_mm(4.0),
        framed_at: Scale::px_per_mm(4.0),
        projection: Projection::Ortho,
        viewport: ScreenRect::at(ScreenPoint { x: 0.0, y: 0.0 }, ScreenVec { x: 1280.0, y: 800.0 }),
        scene: SceneExtent::Unmeasured,
    })
}

/// A session as the window starts it: every core but one, the jobs on the workers of the pool.
pub(crate) struct Bench {
    pub(crate) session: Session,
    /// How far the clock the session is ticked with runs ahead of the wall: a trial waits for the person to stop
    /// typing ([`qymcad_session::DEBOUNCE`]); the bench does not, it moves its clock past the pause.
    skew: Duration,
    home: PathBuf,
    _pool: ThreadPool,
}

impl Bench {
    fn new(home: &Path) -> Bench {
        let pool = ThreadPool::start(ThreadCount::all_but_one()).expect("a pool");
        row(Area::Doc, "workers", ThreadCount::all_but_one().get());
        let budget = pool.budget();
        let kernels = OcctFactory::start(&budget, &DiagnosticSink::silent()).expect("the kernel starts");
        let start = SessionStart {
            run: RunId::of_this_process(UnixSecs(1)),
            home: Home::under(home.to_path_buf()),
            general: GeneralSettings::default(),
            kernels: Arc::new(kernels),
            threads: budget.clone(),
            mode: RunMode::Threads { budget },
            view: opening_view(),
            journal: Box::new(NoJournal),
            diagnostics: DiagnosticSink::silent(),
            producer: Producer { build: "qymcad speed".to_owned() },
            now: Instant::now(),
            runs: Arc::new(NoRunsSeen),
        };
        Bench {
            session: Session::new(start).expect("a session"),
            skew: Duration::ZERO,
            home: home.to_path_buf(),
            _pool: pool,
        }
    }

    /// The clock the session is ticked with.
    pub(crate) fn now(&self) -> Instant {
        Instant::now() + self.skew
    }

    /// The clock moved past the pause a trial waits for.
    pub(crate) fn skip_pause(&mut self) {
        self.skew += qymcad_session::DEBOUNCE + POLL;
    }

    /// One tick.
    pub(crate) fn tick(&mut self) -> qymcad_session::Tick {
        let now = self.now();
        self.session.tick(now)
    }

    /// Ticks until no job runs and nothing lands.
    pub(crate) fn settle(&mut self) {
        let until = Instant::now() + PATIENCE;
        loop {
            let tick = self.tick();
            if tick.running.is_empty() && tick.landed == 0 {
                return;
            }
            assert!(Instant::now() < until, "the jobs did not land in {PATIENCE:?}");
            if !tick.running.is_empty() {
                std::thread::sleep(POLL);
            }
        }
    }
}

/// Whether the volume of every body is listed.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Volumes {
    Listed,
    Left,
}

/// The triangles, bodies and failures of what is derived now, and the volume of each body.
fn derived_rows(bench: &Bench, area: Area, volumes: Volumes) {
    let read = bench.session.read();
    let derived = read.derived();
    let shown = derived.bodies().values().filter(|b| b.consumed_by.is_none());
    let triangles: usize = shown.map(|b| b.built.mesh().triangles().len()).sum();
    row(area, "nodes", read.doc().timeline().len());
    row(area, "bodies", derived.bodies().len());
    row(area, "triangles of the bodies shown", triangles);
    row(area, "nodes failed", derived.report().failed.len());
    for failure in &derived.report().failed {
        row(area, "failed", format!("{:?}", failure.node));
    }
    row(area, "rebuild report spent (ms)", ms(derived.report().spent));
    if volumes == Volumes::Listed {
        for (key, body) in derived.bodies() {
            row(area, "body volume", format!("{} {:.3}", key.node.raw(), body.built.mesh().volume()));
        }
    }
}

/// Opens `path` and waits for what follows: the document read, then, for a file of the released schema, which keeps
/// no derived data the new rebuild reads, a full rebuild.
fn open(bench: &mut Bench, path: &Path, what: &str) {
    load_row(&format!("before {what}"));
    let before = bench.session.read().head().key;
    let meter = Meter::start();
    let outcome = bench.session.file(FileRequest::Open(path.to_path_buf()));
    assert!(matches!(outcome, FileOutcome::Started(_)), "{what}: {outcome:?}");
    let mut landed = None;
    let mut shown = None;
    let until = Instant::now() + PATIENCE;
    loop {
        let tick = bench.tick();
        if landed.is_none() && bench.session.read().head().key != before {
            landed = Some(meter.cost());
        }
        if shown.is_none() && landed.is_some() && !bench.session.read().derived().bodies().is_empty() {
            shown = Some(meter.cost());
        }
        if tick.running.is_empty() && tick.landed == 0 && landed.is_some() {
            break;
        }
        assert!(Instant::now() < until, "{what} did not land");
        std::thread::sleep(POLL);
    }
    let all = meter.cost();
    if let Some(landed) = landed {
        cost_row(Area::Open, &format!("{what}: the document read"), landed);
    }
    if let Some(shown) = shown {
        cost_row(Area::Open, &format!("{what}: bodies shown"), shown);
    }
    cost_row(Area::Open, &format!("{what}: read and derived (rebuild included where the file keeps no cache)"), all);
    load_row(&format!("after {what}"));
}

fn main() {
    // the memory is measured with the heaps of the program, bounded before any thread starts
    OcctFactory::bound_heaps();
    let path = PathBuf::from(std::env::args().nth(1).expect("a .qcad path"));
    let mode = match std::env::args().nth(2).as_deref() {
        Some("trials") => Mode::Trials,
        Some("drag-only") => Mode::DragOnly,
        Some("rebuild-only") => Mode::RebuildOnly,
        Some("open-only") => Mode::OpenOnly,
        Some("open-loop") => Mode::OpenLoop,
        Some("drag-rows") => Mode::DragRows,
        Some("release-only") => Mode::ReleaseOnly,
        Some("delete-last") => Mode::DeleteLast,
        Some("retype") => Mode::Retype,
        Some("all") | None => Mode::All,
        Some(other) => panic!("unknown mode {other}"),
    };
    let home = std::env::var_os("SPEED_HOME").map_or_else(std::env::temp_dir, PathBuf::from).join(format!(
        "speed-{}-{}",
        std::process::id(),
        path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
    ));
    let _gone = fs::remove_dir_all(&home);
    fs::create_dir_all(&home).expect("a home");
    let copy = home.join(path.file_name().expect("a file name"));
    fs::copy(&path, &copy).expect("a copy of the file");
    row(Area::Doc, "path", path.display());
    mem_row("start");
    let mut bench = Bench::new(&home);
    bench.settle();

    if mode == Mode::OpenLoop {
        let began = Instant::now();
        let mut opened = 0u32;
        while began.elapsed() < PROFILE_SPAN {
            let _new = bench.session.file(FileRequest::New(NewKind::Part));
            bench.settle();
            let _open = bench.session.file(FileRequest::Open(copy.clone()));
            bench.settle();
            opened += 1;
        }
        row(Area::Open, "openings in 20 s", opened);
        return;
    }
    open(&mut bench, &copy, "open schema 2");
    derived_rows(&bench, Area::Open, Volumes::Left);
    mem_row("after open");
    if mode == Mode::DragOnly {
        sketch::drag_only(&mut bench);
        return;
    }
    if mode == Mode::DeleteLast {
        delete_last(&mut bench);
        return;
    }
    if mode == Mode::Retype {
        trial::retype(&mut bench);
        return;
    }
    if mode == Mode::ReleaseOnly {
        sketch::release_only(&mut bench);
        return;
    }
    if mode == Mode::DragRows {
        sketch::largest(&mut bench);
        return;
    }
    // the file saved by the new program, its derived data in it, and opened again: what a second opening costs
    let saved = bench.home.join("saved.qcad");
    let _saving = bench.session.file(FileRequest::SaveAs(saved.clone()));
    bench.settle();
    if let (Some(parent), Some(stem)) = (bench.home.parent(), path.file_stem()) {
        let _kept = fs::copy(&saved, parent.join(format!("{}.v3.qcad", stem.to_string_lossy())));
    }
    if mode == Mode::OpenOnly {
        return;
    }
    let _new = bench.session.file(FileRequest::New(NewKind::Part));
    bench.settle();
    open(&mut bench, &saved, "open schema 3 with its cache");
    derived_rows(&bench, Area::Reopen, Volumes::Left);
    mem_row("after reopen");

    for run in 1..=3 {
        load_row(&format!("before rebuild {run}"));
        let meter = Meter::start();
        bench.session.rebuild_everything();
        bench.settle();
        cost_row(Area::Rebuild, &format!("full rebuild, run {run}"), meter.cost());
        if run == 1 {
            derived_rows(&bench, Area::Rebuild, Volumes::Listed);
        }
        mem_row(&format!("after rebuild {run}"));
    }
    if mode == Mode::RebuildOnly {
        return;
    }
    sketch::largest(&mut bench);
    if mode == Mode::Trials {
        trial::features(&mut bench);
    }
    mem_row("end");
    let _gone = fs::remove_dir_all(&home);
}

/// The last node of the timeline deleted alone, through the door the tree calls, until its rebuild lands; then undone.
fn delete_last(bench: &mut Bench) {
    let last = bench.session.read().doc().timeline().order().last().copied().expect("a node");
    let request = qymcad_ops::OpRequest::Timeline(qymcad_ops::TimelineOp::Delete(qymcad_ops::DeleteNode {
        node: last,
        dependents: qymcad_ops::Cascade::Alone,
    }));
    let meter = Meter::start();
    let outcome = bench.session.run(&request);
    cost_row(Area::Apply, &format!("delete the last node: run ({outcome:?})"), meter.cost());
    bench.settle();
    cost_row(Area::Apply, "delete the last node: run and rebuild landed", meter.cost());
    derived_rows(bench, Area::Apply, Volumes::Left);
}

/// The trial door is the one the window's tools call.
pub(crate) fn preview(bench: &Bench, request: &qymcad_ops::OpRequest) -> qymcad_ops::Preview {
    bench.session.preview(request)
}
