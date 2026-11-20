//! THE SKETCHES OF THE EXAMPLES SOLVE AS THE RELEASED PROGRAM SOLVED THEM. Each example the released program shipped is
//! opened through the session's open door, and every sketch is put to its solver as this program puts it
//! ([`qymcad_ops::sketch_problem`]): what the checks say of it as opened (its freedom and excess, its free points, its
//! redundant and contradictory constraints, the residual of each constraint, the redundant dimensions, the lines a
//! Horizontal would hold), where a full solve puts its points and circles and what the checks say there, a frame of a
//! drag of its first free point, a value tried on its first driving distance, and three frames of a drag of its middle
//! point moved off its place unsolved.
//!
//! The oracle is the released program run on the same files (its stand `sketch_solve_table`, one line a fact),
//! `tests/data/sketch-solve`. A frame of a drag and a value tried leave free motions where the steps of the run left
//! them, and the released program does not repeat its own answer there: moved by 1e-11 of each coordinate, its trial
//! on the second sketch of the propeller moved by 2.3e-4 mm. The table holds that noise of each (`dragnoise`,
//! `trialnoise`, `framenoise`), and the points of such a frame may stand twice as far off. A reference dimension reads
//! what it measures after every solve: the solver's reading of its row. The frame points the upgrade of a schema 2 file
//! adds to a sketch that never made them (at the origin and one along each axis, held still) were no points of the
//! released sketch, and are not listed.
//!
//! Three rows of the released tables are written as this program answers them, on purpose: the rank that says whether a
//! trial Horizontal on a line takes a freedom reads the constraints by a central difference, where the released one
//! read them by a forward step and left h / 2L (2.5e-7 on a line of 2 mm) in a column the constraint does not move -
//! above the share a lone column is read against, so a Horizontal that conflicts with the sketch was counted as a
//! freedom taken. `propeller.qcad` sketch 1, lines 199, 201, 215, 217 (each held vertical, or its direction fixed with
//! only the two moves of the whole left; the Horizontal conflicts with 2, 4, 2 and 10 constraints) and sketch 2, lines
//! 233, 235, 238, 239 (the same layout) take no freedom; `QymBoxPc-Case.qcad` sketch 14, line 10890 (a vertical side
//! of a hexagon free to turn, the Horizontal row's slope by the turn 0 where it stands) takes none either.

#[path = "../../../qymcad-session/tests/common/opening.rs"]
mod opening;
#[expect(dead_code, reason = "the samples are shared whole with the probes of the session, compat and the window")]
#[path = "../../../qymcad-session/tests/common/samples.rs"]
mod private_samples;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use qymcad_doc::{
    ConstraintKind, DimMode, DimensionValue, EntityKind, Evaluation, Id, Producer, RoundSize, SketchPointRec,
    SketchRec, StoreEdit, ValueKey,
};
use qymcad_home::{Home, RunId, UnixSecs};
use qymcad_jobs::RunMode;
use qymcad_kernel_port::DiagnosticSink;
use qymcad_math::{Angle, Length, Point2};
use qymcad_occt::OcctFactory;
use qymcad_ops::{SketchReadings, Specs, drag_request, read_sketch_on, repeated_pins, sketch_problem, solve_sketch_on};
use qymcad_session::{FileOutcome, FileRequest, NoJournal, NoRunsSeen, Session, SessionStart};
use qymcad_settings::GeneralSettings;
use qymcad_solver::sketch::{
    ConstraintKey, DiagnosisMemo, Drag, Fixedness, KeyedConstraint, LineKeys, PartOutcome, PointKey, ReadValue, Role,
    SketchProblem, SketchRefusal, SketchResult, SketchSolution, SolverConstraint, checks_standing, conflicts_standing,
    freedom_taken, residuals_standing, solve,
};
use qymcad_threads::{ThreadBudget, ThreadCount, ThreadPool};

mod kept;
mod samples;

/// How far a coordinate, a radius or a value may stand off the released one. The released solver against itself, the
/// sketch moved by 1e-11 of its size, moves no point of these sketches by more than 1e-7 mm.
const NEAR: f64 = 1e-6;

/// The key of the Horizontal a check of the lines tries: no constraint of a sketch has it.
const TRIED: ConstraintKey = ConstraintKey { raw: u64::MAX };

/// A fresh, empty folder for one check.
fn folder(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("qymcad-ops-as-released").join(name);
    let _gone = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("a folder for the check");
    root
}

/// The document at `path` as the session opens it: its sketches and its values.
struct Opened {
    sketches: Vec<SketchRec>,
    evaluation: Arc<Evaluation>,
}

/// Opens `path` through the session's open door, its jobs run in place.
fn open(path: &Path, pool: &ThreadPool) -> Opened {
    let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let kernels = OcctFactory::start(&pool.budget(), &DiagnosticSink::silent()).expect("the kernel starts");
    let start = SessionStart {
        run: RunId::of_this_process(UnixSecs(1)),
        home: Home::under(folder(&name)),
        general: GeneralSettings::default(),
        kernels: Arc::new(kernels),
        threads: pool.budget(),
        mode: RunMode::Inline,
        view: opening::opening_view(),
        journal: Box::new(NoJournal),
        diagnostics: DiagnosticSink::silent(),
        producer: Producer { build: "qymcad-ops checks".to_owned() },
        now: Instant::now(),
        runs: Arc::new(NoRunsSeen),
    };
    let mut session = Session::new(start).expect("a session");
    match session.file(FileRequest::Open(path.to_path_buf())) {
        FileOutcome::Started(_) | FileOutcome::Done => {}
        other @ (FileOutcome::Queued | FileOutcome::Asking(_) | FileOutcome::NeedsPath | FileOutcome::Refused(_)) => {
            panic!("{} does not open: {other:?}", path.display())
        }
    }
    let now = Instant::now();
    for _ in 0..64 {
        let tick = session.tick(now);
        if tick.running.is_empty() && tick.landed == 0 {
            break;
        }
    }
    let view = session.read().doc();
    let evaluation = Arc::new(qymcad_doc::evaluate(view.doc(), &Specs));
    Opened { sketches: view.sketches().iter().map(as_released).collect(), evaluation }
}

/// A SKETCH AS THE RELEASED PROGRAM SOLVED IT: the released copies of a pattern were curves of their own, while this
/// build holds them by the images of their source and ties each round copy to the radius of its source when the file
/// is brought up. The released facts are facts of free copies, so the images are let go here and those ties taken
/// out; every other record stands as the file brought it.
fn as_released(sketch: &SketchRec) -> SketchRec {
    let mut sketch = sketch.clone();
    let mut laid = Vec::new();
    for pattern in sketch.patterns.iter() {
        for tie in &pattern.ties {
            let to_source = sketch.constraints.get(*tie).is_some_and(|c| {
                let ConstraintKind::EqualRadius { first_centre, second_centre } = c.kind else {
                    return false;
                };
                pattern.images.iter().any(|i| i.source == first_centre && i.image == second_centre)
            });
            if to_source {
                laid.push(*tie);
            }
        }
    }
    let mut constraints = StoreEdit::over(&mut sketch.constraints);
    for tie in laid {
        let _taken = constraints.remove(tie);
    }
    let ids: Vec<_> = sketch.patterns.ids().collect();
    let mut patterns = StoreEdit::over(&mut sketch.patterns);
    for id in ids {
        if let Some(pattern) = patterns.get_mut(id) {
            pattern.images.clear();
            pattern.ties.clear();
        }
    }
    sketch
}

fn num(v: f64) -> String {
    if v.is_finite() { format!("{v:.9}") } else { format!("{v}") }
}

fn ids(list: impl IntoIterator<Item = String>) -> String {
    list.into_iter().collect::<Vec<_>>().join(" ")
}

/// A sketch as the check works on it: the record, its points and radii written by each solve, the values its
/// reference dimensions read and the value tried, over the values of the document.
#[derive(Clone)]
struct Sheet {
    sketch: SketchRec,
    evaluation: Arc<Evaluation>,
    /// The values set over the document's: what a reference dimension read, the value tried.
    values: BTreeMap<u64, f64>,
    /// The points of the released sketch: every point but the frame points the upgrade added.
    listed: Vec<Id<SketchPointRec>>,
    /// The numbers the released sketch knew its points and curves by.
    names: Arc<Names>,
}

/// THE NUMBERS THE RELEASED SKETCH KNEW ITS ITEMS BY. The upgrade of a schema 2 file gives an item of a sketch whose
/// number an earlier sketch held (a copied part) a fresh id past every id it handed out while it made the sketches, in
/// the order of the old numbers (`qymcad-compat`, the items set apart); every other item keeps its number.
#[derive(Debug, Default)]
struct Names {
    points: BTreeMap<u64, u64>,
    entities: BTreeMap<u64, u64>,
}

impl Names {
    fn point(&self, raw: u64) -> u64 {
        self.points.get(&raw).copied().unwrap_or(raw)
    }

    fn entity(&self, raw: u64) -> u64 {
        self.entities.get(&raw).copied().unwrap_or(raw)
    }
}

/// The numbers the released table lists in one sketch: its points and its curves.
#[derive(Clone, Debug, Default)]
struct Known {
    points: BTreeSet<u64>,
    entities: BTreeSet<u64>,
}

/// The items of `held` (ascending) given fresh ids past `fresh_past`, each with the number the released sketch knew it
/// by: the numbers of `known` no item keeps, in their order.
fn moves(held: &[u64], known: &BTreeSet<u64>, fresh_past: u64) -> BTreeMap<u64, u64> {
    let missing = known.iter().filter(|k| !held.contains(k)).copied();
    held.iter().copied().filter(|d| *d > fresh_past).zip(missing).collect()
}

impl Sheet {
    /// The value of the dimension `constraint` (a length, a diameter or a radius as typed, an angle in degrees).
    fn value(&self, constraint: Id<qymcad_doc::ConstraintRec>) -> Option<f64> {
        if let Some(v) = self.values.get(&constraint.raw()) {
            return Some(*v);
        }
        let key = ValueKey::Dimension(DimensionValue { sketch: self.sketch.id, constraint });
        self.evaluation.number(&key).ok()
    }

    /// The problem of the sketch, with the values set over the document's written into the rows.
    fn problem(&self) -> SketchProblem {
        let mut problem = sketch_problem(&self.sketch, &self.evaluation);
        for row in &mut problem.constraints {
            let Some(rec) = self.sketch.constraints.iter().find(|c| c.id.raw() == row.key.raw) else { continue };
            let Some(value) = self.values.get(&rec.id.raw()) else { continue };
            set_value(&mut row.constraint, solver_value(&rec.kind, *value));
        }
        problem
    }

    /// The place among the constraints of the constraint keyed `key`.
    fn place(&self, key: ConstraintKey) -> Option<usize> {
        self.sketch.constraints.iter().position(|c| c.id.raw() == key.raw)
    }

    /// Writes the points and radii `solution` reached, and the values its reference dimensions read.
    fn write(&mut self, problem: &SketchProblem, solution: &SketchSolution) {
        let geometry = match solution.result() {
            SketchResult::Solved { geometry } | SketchResult::Unsolved { best: geometry, .. } => geometry,
        };
        let reached: BTreeMap<u64, Point2> =
            problem.points.iter().zip(&geometry.points).map(|(var, at)| (var.key.raw, *at)).collect();
        let point_ids: Vec<Id<SketchPointRec>> = self.sketch.points.ids().collect();
        let mut points = StoreEdit::over(&mut self.sketch.points);
        for id in point_ids {
            if let (Some(p), Some(at)) = (points.get_mut(id), reached.get(&id.raw())) {
                p.at = *at;
            }
        }
        let radii: BTreeMap<u64, Length> =
            problem.radii.iter().zip(&geometry.radii).map(|(var, r)| (var.centre.raw, *r)).collect();
        let circles: Vec<_> = self.sketch_circles();
        let mut entities = StoreEdit::over(&mut self.sketch.entities);
        for id in circles {
            if let Some(e) = entities.get_mut(id)
                && let EntityKind::Circle { centre, radius } = &mut e.kind
                && let Some(r) = radii.get(&centre.raw())
            {
                *radius = *r;
            }
        }
        let reference: Vec<_> =
            problem.constraints.iter().filter(|k| k.role == Role::Reference).map(|k| k.key).collect();
        for reading in &geometry.readings {
            if !reference.contains(&reading.key) {
                continue;
            }
            let Some(rec) = self.sketch.constraints.iter().find(|c| c.id.raw() == reading.key.raw) else { continue };
            let read = match reading.value {
                ReadValue::Length(l) => l.mm,
                ReadValue::Angle(a) => a.to_degrees(),
            };
            let shown = if let ConstraintKind::Diameter { size: RoundSize::Diameter, .. } = rec.kind {
                2.0 * read
            } else if let ConstraintKind::DistancePL { .. } = rec.kind {
                read.abs()
            } else {
                read
            };
            self.values.insert(rec.id.raw(), shown);
        }
    }

    /// The circles of the sketch, by id.
    fn sketch_circles(&self) -> Vec<Id<qymcad_doc::EntityRec>> {
        self.sketch.entities.iter().filter(|e| matches!(e.kind, EntityKind::Circle { .. })).map(|e| e.id).collect()
    }

    fn at(&self, id: Id<SketchPointRec>) -> Point2 {
        self.sketch.points.get(id).map_or(Point2::ORIGIN, |p| p.at)
    }
}

/// A line by the number the released sketch knew it by, and its ends.
struct NamedLine {
    id: u64,
    ends: qymcad_doc::LinePoints,
}

/// A point by its id, where it stood.
struct Seed {
    id: Id<SketchPointRec>,
    at: Point2,
}

/// A line of the released table and how far its numbers may stand off.
struct Released<'l> {
    line: &'l str,
    near: f64,
}

/// A circle by the number the released sketch knew it by, and its radius.
struct Radius {
    id: u64,
    radius: Length,
}

/// The value a row takes for the value `typed` of a dimension of kind `kind`.
fn solver_value(kind: &ConstraintKind, typed: f64) -> f64 {
    if let ConstraintKind::Diameter { size: RoundSize::Diameter, .. } = kind { typed / 2.0 } else { typed }
}

/// Sets the value of a row, its sign kept (a distance from a line carries its side).
fn set_value(row: &mut SolverConstraint, v: f64) {
    match row {
        SolverConstraint::Distance { value, .. }
        | SolverConstraint::EdgeDistance { value, .. }
        | SolverConstraint::Radius { value, .. }
        | SolverConstraint::CurveDistance { value, .. }
        | SolverConstraint::ArcLength { value, .. } => *value = Length::mm(v),
        SolverConstraint::DistanceToLine { value, .. } => *value = Length::mm(v.abs() * value.mm.signum()),
        SolverConstraint::Angle { value, .. } | SolverConstraint::AngleLines { value, .. } => {
            *value = Angle::degrees(v);
        }
        SolverConstraint::Coincident { .. }
        | SolverConstraint::Horizontal(_)
        | SolverConstraint::Vertical(_)
        | SolverConstraint::Orientation { .. }
        | SolverConstraint::Parallel { .. }
        | SolverConstraint::Perpendicular { .. }
        | SolverConstraint::EqualLength { .. }
        | SolverConstraint::Collinear { .. }
        | SolverConstraint::Midpoint { .. }
        | SolverConstraint::MidpointOnArc { .. }
        | SolverConstraint::TangentLine { .. }
        | SolverConstraint::TangentCircles { .. }
        | SolverConstraint::Symmetric { .. }
        | SolverConstraint::Image { .. }
        | SolverConstraint::PointOnLine { .. }
        | SolverConstraint::EqualRadius { .. }
        | SolverConstraint::PointOnCircle { .. }
        | SolverConstraint::Concentric { .. }
        | SolverConstraint::PointOnEllipse { .. }
        | SolverConstraint::PointOnCurve { .. }
        | SolverConstraint::TangentCurves { .. } => {}
    }
}

/// The residual of a solve as the released solve answered it: of every part it took up, an infinite one where a
/// point at no number was left out.
fn residual_of(solution: &SketchSolution) -> f64 {
    if solution.refusals().iter().any(|r| matches!(r, SketchRefusal::PointNotFinite { .. })) {
        return f64::INFINITY;
    }
    let squares = solution
        .parts()
        .iter()
        .filter(|p| p.outcome != PartOutcome::Untouched)
        .fold(0.0, |sum, p| sum + p.residual * p.residual);
    squares.sqrt()
}

fn checks(sheet: &Sheet, out: &mut Vec<String>) {
    let problem = sheet.problem();
    let held = checks_standing(&problem, &mut DiagnosisMemo::default());
    let argued = conflicts_standing(&problem, &mut DiagnosisMemo::default());
    // the pins of a point pinned more than once, as the released checks counted them (two rows of excess each)
    let pins = repeated_pins(&sheet.sketch);
    let free = sheet.listed.iter().filter(|id| held.free_points.contains(&PointKey { raw: id.raw() }));
    out.push(format!("dof {} {}", held.freedom.free, held.freedom.redundant + pins.excess()));
    out.push(format!("free {}", ids(free.map(|id| sheet.names.point(id.raw()).to_string()))));
    let repeated = pins.pins.iter().filter_map(|id| sheet.place(ConstraintKey { raw: id.raw() }));
    let mut redundant: Vec<usize> = held.redundant.iter().filter_map(|k| sheet.place(*k)).chain(repeated).collect();
    redundant.sort_unstable();
    redundant.dedup();
    out.push(format!("redundant {}", ids(redundant.iter().map(ToString::to_string))));
    let mut conflicts: Vec<usize> =
        argued.conflicts.iter().flat_map(|set| set.constraints.iter()).filter_map(|k| sheet.place(*k)).collect();
    conflicts.sort_unstable();
    conflicts.dedup();
    out.push(format!("conflicts {}", ids(conflicts.iter().map(ToString::to_string))));
    let mut residuals = vec![0.0; sheet.sketch.constraints.len()];
    for r in residuals_standing(&problem) {
        if let Some(slot) = sheet.place(r.key).and_then(|k| residuals.get_mut(k)) {
            *slot = r.residual;
        }
    }
    out.push(format!("residuals {}", ids(residuals.iter().map(|r| format!("{r:.3e}")))));
}

fn geometry(sheet: &Sheet, out: &mut Vec<String>) {
    for id in &sheet.listed {
        let at = sheet.at(*id);
        out.push(format!("p {} {} {}", sheet.names.point(id.raw()), num(at.x), num(at.y)));
    }
    let mut circles: Vec<_> = sheet
        .sketch
        .entities
        .iter()
        .filter_map(|e| {
            let EntityKind::Circle { radius, .. } = e.kind else { return None };
            Some(Radius { id: sheet.names.entity(e.id.raw()), radius })
        })
        .collect();
    circles.sort_by_key(|c| c.id);
    for c in circles {
        out.push(format!("r {} {}", c.id, num(c.radius.mm)));
    }
    for (ci, c) in sheet.sketch.constraints.iter().enumerate() {
        if c.dimension.is_some()
            && let Some(v) = sheet.value(c.id)
        {
            let shown = if let ConstraintKind::DistancePL { side, .. } = c.kind { side.sign() * v } else { v };
            out.push(format!("v {ci} {}", num(shown)));
        }
        if let ConstraintKind::TangentCurves { near: Some(n), .. } = &c.kind {
            out.push(format!("near {ci} {} {}", num(n.first), num(n.second)));
        }
    }
}

/// Whether a constraint is a dimension the released check of redundant dimensions asked about.
fn measures(kind: &ConstraintKind) -> bool {
    matches!(
        kind,
        ConstraintKind::Distance { .. }
            | ConstraintKind::Angle { .. }
            | ConstraintKind::DistancePL { .. }
            | ConstraintKind::AngleLines { .. }
            | ConstraintKind::ArcLength { .. }
            | ConstraintKind::Diameter { .. }
            | ConstraintKind::EdgeDistance { .. }
            | ConstraintKind::CurveDistance { .. }
    )
}

/// A frame of a drag of `point` to `to`: its residual, the sheet written.
fn dragged(sheet: &mut Sheet, threads: &ThreadBudget, led: Drag) -> f64 {
    let problem = sheet.problem();
    let solution = solve(&problem, &drag_request(threads, led));
    sheet.write(&problem, &solution);
    residual_of(&solution)
}

/// A whole solve: its residual, the sheet written.
fn solved(sheet: &mut Sheet, threads: &ThreadBudget) -> f64 {
    let problem = sheet.problem();
    let solution = solve_sketch_on(&problem, threads);
    sheet.write(&problem, &solution);
    residual_of(&solution)
}

/// The facts of one sketch, as the released table holds them.
fn facts(mut sheet: Sheet, si: usize, threads: &ThreadBudget) -> Vec<String> {
    let mut out = vec![format!("sketch {si}")];
    checks(&sheet, &mut out);
    let problem = sheet.problem();
    let dimred = sheet.sketch.constraints.iter().enumerate().filter(|(_, c)| measures(&c.kind)).filter(|(_, c)| {
        let mut asked = problem.clone();
        for row in asked.constraints.iter_mut().filter(|k| k.key.raw == c.id.raw()) {
            row.role = Role::Driving;
        }
        freedom_taken(&asked, ConstraintKey { raw: c.id.raw() }) == 0
    });
    out.push(format!("dimred {}", ids(dimred.map(|(ci, _)| ci.to_string()))));
    let mut lines: Vec<NamedLine> = sheet
        .sketch
        .entities
        .iter()
        .filter_map(|e| {
            let EntityKind::Line(ends) = e.kind else { return None };
            Some(NamedLine { id: sheet.names.entity(e.id.raw()), ends })
        })
        .collect();
    lines.sort_by_key(|l| l.id);
    let held = lines.into_iter().take(8).map(|line| {
        let mut asked = problem.clone();
        let row = SolverConstraint::Horizontal(LineKeys {
            from: PointKey { raw: line.ends.start.raw() },
            to: PointKey { raw: line.ends.end.raw() },
        });
        asked.constraints.push(KeyedConstraint { key: TRIED, constraint: row, role: Role::Driving });
        format!("{}:{}", line.id, u32::from(freedom_taken(&asked, TRIED) > 0))
    });
    out.push(format!("indep {}", ids(held)));
    let first_free = {
        let held = checks_standing(&problem, &mut DiagnosisMemo::default());
        sheet.listed.iter().copied().find(|id| held.free_points.contains(&PointKey { raw: id.raw() }))
    }
    .map(|id| Seed { id, at: sheet.at(id) });
    let residual = solved(&mut sheet, threads);
    out.push(format!("solved {residual:.3e}"));
    geometry(&sheet, &mut out);
    out.push("after".to_owned());
    checks(&sheet, &mut out);
    if let Some(Seed { id, at }) = first_free {
        let mut q = sheet.clone();
        let led = Drag { point: PointKey { raw: id.raw() }, to: Point2 { x: at.x + 3.0, y: at.y - 2.0 } };
        let r = dragged(&mut q, threads, led);
        out.push(format!("drag {} {r:.3e}", sheet.names.point(id.raw())));
        geometry(&q, &mut out);
    }
    let dim = sheet.sketch.constraints.iter().position(|c| {
        matches!(c.kind, ConstraintKind::Distance { .. })
            && c.dimension.as_ref().is_some_and(|d| d.mode == DimMode::Driving)
    });
    if let Some(ci) = dim
        && let Some(Tried { sheet: q, residual }) = tried(&sheet, ci, threads)
    {
        out.push(format!("trial {ci} {residual:.3e}"));
        geometry(&q, &mut out);
    }
    moved_frames(&sheet, threads, &mut out);
    out
}

/// A value tried on the dimension at `ci`, one more than it stands at, as the released box tried a value typed: the row
/// of the dimension set to it, nothing that reads the dimension evaluated again, and the sketch solved whole.
fn tried(sheet: &Sheet, ci: usize, threads: &ThreadBudget) -> Option<Tried> {
    let dimension = sheet.sketch.constraints.iter().nth(ci)?.id;
    let typed = sheet.value(dimension)? + 1.0;
    let mut q = sheet.clone();
    q.values.insert(dimension.raw(), typed);
    let residual = solved(&mut q, threads);
    Some(Tried { sheet: q, residual })
}

/// A value tried and the residual its solve answered.
struct Tried {
    sheet: Sheet,
    residual: f64,
}

/// The middle point of the sketch moved off its place by (2, -2) unsolved, then three frames of a drag of it: the
/// points after each frame. A point of the frame of the sketch is not moved: the frame lays it.
fn moved_frames(sheet: &Sheet, threads: &ThreadBudget, out: &mut Vec<String>) {
    if sheet.listed.is_empty() {
        return;
    }
    let mut q = sheet.clone();
    let id = q.listed[q.listed.len() / 2];
    // a point of the frame of the sketch is laid by the frame where it stands, as the released loops made again laid it
    let laid = q.sketch.frame.holds(id);
    for d in [0.3, 1.7].into_iter().filter(|_| !laid) {
        if let Some(p) = StoreEdit::over(&mut q.sketch.points).get_mut(id) {
            p.at = Point2 { x: p.at.x + d, y: p.at.y - d };
        }
    }
    let pt = q.at(id);
    for f in 1..=3 {
        let d = 0.05 * f64::from(f);
        let led = Drag { point: PointKey { raw: id.raw() }, to: Point2 { x: pt.x + d, y: pt.y + d } };
        dragged(&mut q, threads, led);
        out.push(format!("frame {f}"));
        geometry(&q, out);
    }
}

/// A residual of the released table and ours in its place.
struct Residuals {
    released: f64,
    ours: f64,
}

/// Whether two residuals say the same: both held (under 1e-6), or the same within a millionth of the larger.
fn same_residual(pair: &Residuals) -> bool {
    let Residuals { released: a, ours: b } = *pair;
    a <= 1e-6 && b <= 1e-6 || (a - b).abs() <= 1e-6 * a.abs().max(b.abs()) || a.is_infinite() && b.is_infinite()
}

/// A line of the released table and the line of ours in its place.
struct Pair<'l> {
    released: &'l str,
    ours: &'l str,
}

/// What parts a line of ours from the released line, or `None`; a coordinate, a radius or a value may stand `near` off.
fn apart(pair: &Pair<'_>, near: f64) -> Option<String> {
    let Pair { released, ours } = *pair;
    let r: Vec<&str> = released.split(' ').collect();
    let o: Vec<&str> = ours.split(' ').collect();
    let number = |s: &str| s.parse::<f64>().ok();
    let kind = r.first().copied().unwrap_or("");
    let same = match kind {
        "p" | "r" | "v" | "near" => {
            r.len() == o.len()
                && r[..2] == o[..2]
                && r[2..].iter().zip(&o[2..]).all(|(a, b)| {
                    matches!((number(a), number(b)), (Some(x), Some(y)) if (x - y).abs() <= near || x.is_nan() && y.is_nan())
                })
        }
        "residuals" => {
            r.len() == o.len()
                && r[1..].iter().zip(&o[1..]).all(|(a, b)| {
                    matches!((number(a), number(b)), (Some(x), Some(y)) if (x - y).abs() <= 1e-9 || same_residual(&Residuals { released: x, ours: y }))
                })
        }
        "solved" | "drag" | "trial" => {
            let last = |v: &[&str]| v.last().and_then(|s| number(s));
            r.len() == o.len()
                && r[..r.len() - 1] == o[..o.len() - 1]
                && matches!((last(&r), last(&o)), (Some(x), Some(y)) if same_residual(&Residuals { released: x, ours: y }))
        }
        _ => released == ours,
    };
    (!same).then(|| format!("released `{released}`, now `{ours}`"))
}

/// The numbers the released table lists for each sketch: its points, its circles and the lines a Horizontal was tried on.
fn known(table: &str) -> Vec<Known> {
    let mut out: Vec<Known> = Vec::new();
    for line in table.lines() {
        if line.starts_with("sketch ") {
            out.push(Known::default());
            continue;
        }
        let Some(last) = out.last_mut() else { continue };
        let first = |rest: &str| rest.split(' ').next().and_then(|s| s.parse::<u64>().ok());
        if let Some(id) = line.strip_prefix("p ").and_then(first) {
            last.points.insert(id);
        } else if let Some(id) = line.strip_prefix("r ").and_then(first) {
            last.entities.insert(id);
        } else if let Some(rest) = line.strip_prefix("indep ") {
            last.entities.extend(rest.split(' ').filter_map(|w| w.split(':').next()?.parse::<u64>().ok()));
        }
    }
    out
}

/// The facts of the document at `path` against the released table `table`: what parts them.
fn compared(path: &Path, table: &str, pool: &ThreadPool) -> Vec<String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
    let opened = open(path, pool);
    let threads = pool.budget();
    let known = known(table);
    let mut ours = vec![format!("doc {name}")];
    // every id the upgrade handed out while it made the sketches is at most the greatest id of a constraint, all of
    // which it handed out; the items it set apart came after
    let fresh_past = opened.sketches.iter().flat_map(|s| s.constraints.ids().map(Id::raw)).max().unwrap_or(u64::MAX);
    for (si, sketch) in opened.sketches.iter().enumerate() {
        let released = known.get(si).cloned().unwrap_or_default();
        let point_ids: Vec<u64> = sketch.points.ids().map(Id::raw).collect();
        let entity_ids: Vec<u64> = sketch.entities.ids().map(Id::raw).collect();
        let names = Names {
            points: moves(&point_ids, &released.points, fresh_past),
            entities: moves(&entity_ids, &released.entities, fresh_past),
        };
        // the frame points the upgrade added, never made by the released sketch, are not listed
        let mut points: Vec<Id<SketchPointRec>> = sketch
            .points
            .iter()
            .map(|p| p.id)
            .filter(|id| {
                !sketch.frame.holds(*id) || released.points.contains(&id.raw()) || names.points.contains_key(&id.raw())
            })
            .collect();
        points.sort_by_key(|id| names.point(id.raw()));
        let sheet = Sheet {
            sketch: sketch.clone(),
            evaluation: Arc::clone(&opened.evaluation),
            values: BTreeMap::new(),
            listed: points,
            names: Arc::new(names),
        };
        ours.extend(facts(sheet, si, &threads));
    }
    if let Ok(folder) = std::env::var("QYMCAD_SKETCH_FACTS") {
        let _written = std::fs::write(format!("{folder}/{name}.txt"), ours.join("\n") + "\n");
    }
    let all: Vec<&str> = table.lines().collect();
    let noise = |l: &str| l.starts_with("dragnoise ") || l.starts_with("trialnoise ") || l.starts_with("framenoise ");
    // how far each line may stand off: twice the noise of the frame it belongs to, at least `NEAR`
    let mut near = Vec::with_capacity(all.len());
    let mut now = NEAR;
    for (k, line) in all.iter().enumerate() {
        if line.starts_with("drag ") || line.starts_with("trial ") || line.starts_with("frame ") {
            let said = all[k + 1..]
                .iter()
                .take_while(|l| !l.starts_with("sketch "))
                .find(|l| noise(l))
                .and_then(|l| l.split(' ').nth(1)?.parse::<f64>().ok());
            now = said.map_or(NEAR, |n| (2.0 * n).max(NEAR));
        } else if line.starts_with("sketch ") || *line == "after" {
            now = NEAR;
        }
        near.push(now);
    }
    let released: Vec<Released<'_>> =
        all.iter().zip(near).filter(|(l, _)| !noise(l)).map(|(line, near)| Released { line, near }).collect();
    let mut out = Vec::new();
    let mut sketch = String::new();
    for (k, Released { line: r, near }) in released.iter().enumerate() {
        if r.starts_with("sketch ") {
            (*r).clone_into(&mut sketch);
        }
        let o = ours.get(k).map_or("", String::as_str);
        if let Some(why) = apart(&Pair { released: r, ours: o }, *near) {
            out.push(format!("{name} {sketch}, line {}: {why}", k + 1));
        }
    }
    if ours.len() != released.len() {
        out.push(format!("{name}: {} lines, the released table {}", ours.len(), released.len()));
    }
    if let Ok(folder) = std::env::var("QYMCAD_SKETCH_FACTS") {
        let _written = std::fs::write(format!("{folder}/{name}.apart"), out.join("\n") + "\n");
    }
    out
}

/// The failures said, the first of each document and how many more.
fn said(failures: &[String]) -> String {
    let mut out = Vec::new();
    let mut last = "";
    let mut more = 0;
    for f in failures {
        let doc = f.split(' ').next().unwrap_or("");
        if doc == last {
            more += 1;
            continue;
        }
        if more > 0 {
            out.push(format!("  ... and {more} more"));
        }
        out.push(f.clone());
        last = doc;
        more = 0;
    }
    if more > 0 {
        out.push(format!("  ... and {more} more"));
    }
    out.join("\n")
}

#[test]
fn the_sketches_of_the_examples_solve_as_released() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let pool = ThreadPool::start(ThreadCount::new(2)).expect("a pool");
    let mut failures = Vec::new();
    for name in ["cooler", "Filter-v2", "propeller", "QymBoxPc-Case"] {
        let table =
            std::fs::read_to_string(root.join(format!("tests/data/sketch-solve/{name}.txt"))).expect("the table");
        let path = root.join(format!("../qymcad-compat/tests/fixtures/{name}.qcad"));
        failures.extend(compared(&path, &table, &pool));
    }
    assert!(failures.is_empty(), "{} facts part from the released program:\n{}", failures.len(), said(&failures));
}
