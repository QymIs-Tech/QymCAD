//! The preview of a command that makes a node, and the check of the same request, are answered by one trial of the
//! kernel: the check tries the node at the place the request lays it, the preview shows the body of that node, and
//! both read the one answer.

use std::time::Instant;

use qymcad_doc::{
    AnyId, BodyRef, Combine, Extent, FeatureKind, FilletFeature, HoleFeature, HolePlace, HoleShape, HoleShift, Id,
    NameId, NodePlace, Picked, PrismFeature, ShellFeature, ShellSide, SketchRec, Target, TopoRef, Value,
};
use qymcad_jobs::{JobKind, StopState};
use qymcad_ops::{FeatureOp, NewFeature, OpDoor, OpRequest, Preview, RegionRuns, RunsAsk, SketchRead, sketch_runs};
use qymcad_rebuild::BodyKey;
use qymcad_session::{DEBOUNCE, FileOutcome, FileRequest};
use qymcad_settings::{GeneralSettings, MeshDensity};

use qymcad_math::work::{WorkKind, counted};
use qymcad_math::{Point2, Vec3};

use crate::bench::{Bench, Circle, Jobs, work_of};

/// How many ticks a preview is waited for at most.
const TICKS: u32 = 64;

/// A command that makes a node on the block.
#[derive(Clone, Copy, Debug)]
enum Command {
    Fillet,
    Shell,
    Hole,
}

const COMMANDS: [Command; 3] = [Command::Fillet, Command::Shell, Command::Hole];

/// The node `command` makes on the body `key`: on its first edge, or with its largest face.
fn spec(bench: &Bench, key: BodyKey, command: Command) -> FeatureKind {
    let read = bench.session.read();
    let derived = read.derived();
    let body = derived.body(key).expect("the block is built");
    let pick = |name: NameId| Picked { name, seen: derived.seen_place(key, name) };
    let source = BodyRef { node: key.node, slot: key.slot };
    let edge = body.lines.first().map(|l| l.name).expect("the block has edges");
    let face = body
        .built
        .faces()
        .iter()
        .max_by(|a, b| a.face.area().total_cmp(&b.face.area()))
        .map(|f| f.name)
        .expect("the block has faces");
    match command {
        Command::Fillet => FeatureKind::Fillet(FilletFeature {
            legs: qymcad_doc::FilletLegs::Equal,
            counted_from: Vec::new(),
            edge_spans: Vec::new(),
            partial: qymcad_doc::FilletPartial::Whole,
            source,
            edges: TopoRef::picks(vec![pick(edge)]),
            radius: Value::literal(1.0),
            at_vertices: Vec::new(),
            edge_radii: Vec::new(),
            along: Vec::new(),
            transition: qymcad_doc::FilletTransition::Smooth,
            reach: qymcad_doc::EdgeReach::TangentChain,
            corner: qymcad_doc::FilletCorner::Ball,
            by: qymcad_doc::FilletBy::Radius,
            section: qymcad_doc::FilletSection::Circular,
            tangency: Value::literal(1.0),
            overflow: qymcad_doc::BlendOverflow::KeepEdge,
        }),
        Command::Shell => FeatureKind::Shell(ShellFeature {
            reach: qymcad_doc::EdgeReach::PickedOnly,
            source,
            open: TopoRef::picks(vec![pick(face)]),
            thickness: Value::literal(1.0),
            side: ShellSide::Inward,
        }),
        Command::Hole => FeatureKind::Hole(HoleFeature {
            source,
            place: HolePlace::Face {
                face: TopoRef::one(pick(face)),
                shift: HoleShift { u: Value::literal(0.0), v: Value::literal(0.0) },
            },
            diameter: Value::literal(2.0),
            depth: Value::literal(3.0),
            shape: HoleShape::Simple,
        }),
    }
}

/// For every kind of command that makes a node: its preview shows a body after exactly one trial of the kernel, the
/// one its check reads as well.
#[test]
fn the_check_and_the_preview_of_a_new_node_read_one_trial() {
    let mut wrong = Vec::new();
    for command in COMMANDS {
        let mut bench = Bench::new(&format!("trial-{command:?}"));
        let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
        let part = bench.part();
        let request = OpRequest::Feature(FeatureOp::Create(Box::new(NewFeature {
            spec: spec(&bench, BodyKey::own(block), command),
            part,
            place: NodePlace::AtBar,
        })));
        let mut trials = 0;
        let mut later = Instant::now();
        let mut answer = bench.session.preview(&request);
        for _ in 0..TICKS {
            if !matches!(answer, Preview::Pending) {
                break;
            }
            later += DEBOUNCE + DEBOUNCE;
            trials += bench.session.tick(later).landed;
            answer = bench.session.preview(&request);
        }
        if !matches!(answer, Preview::Body(_)) {
            wrong.push(format!("{command:?}: the preview shows {answer:?}"));
        }
        if trials != 1 {
            wrong.push(format!("{command:?}: {trials} trials ran, one answers the check and the preview"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A PREVIEW ON A DOCUMENT OPENED FROM ITS WHOLE CACHE SHOWS A BODY: at every mesh density, a block saved and opened by
/// the next run at the same density comes back from the cache with no run of the rebuild; the preview of every kind of
/// command on the block then shows a body, as on the block built in this run. Reported behaviour: an extrusion on the
/// plate of an example opened from its cache was not shown and Enter built nothing, until the file was opened again.
#[test]
fn a_preview_on_a_document_opened_from_its_whole_cache_shows_a_body() {
    let mut wrong = Vec::new();
    for density in [MeshDensity::Draft, MeshDensity::Normal, MeshDensity::Fine] {
        let mut bench = Bench::new(&format!("trial-cache-{density:?}"));
        let general = GeneralSettings { mesh_density: density, ..bench.session.read().general().clone() };
        bench.session.settings_changed(general.clone());
        let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
        let saved = bench.folder().join("cached.qcad");
        assert!(matches!(bench.session.file(FileRequest::SaveAs(saved.clone())), FileOutcome::Started(_)));
        bench.settle();
        let mut opened = bench.next_run();
        opened.session.settings_changed(general);
        assert!(matches!(opened.session.file(FileRequest::Open(saved)), FileOutcome::Started(_)), "{density:?}");
        opened.settle();
        let part = opened.part();
        for command in COMMANDS {
            let request = OpRequest::Feature(FeatureOp::Create(Box::new(NewFeature {
                spec: spec(&opened, BodyKey::own(block), command),
                part,
                place: NodePlace::AtBar,
            })));
            let mut later = Instant::now();
            let mut answer = opened.session.preview(&request);
            for _ in 0..TICKS {
                if !matches!(answer, Preview::Pending) {
                    break;
                }
                later += DEBOUNCE + DEBOUNCE;
                let _landed = opened.session.tick(later);
                answer = opened.session.preview(&request);
            }
            if !matches!(answer, Preview::Body(_)) {
                wrong.push(format!("{density:?} {command:?}: the preview shows {answer:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// How many times a refused preview is asked again once answered: the answers after the first come from the check,
/// which reads the remembered trial.
const ASKED_AGAIN: u32 = 4;

/// A ROUNDING THE KERNEL REFUSES SHOWS ITS GHOST EVERY TIME ITS PREVIEW IS ASKED: R25 on an edge between faces 20 wide
/// is refused by its trial with the ghost of the rounding asked; the preview asked again, answered from the check that
/// reads the remembered trial, carries the same ghost.
///
/// Reported behaviour: a rounding of R12 refused shows no ghost - the answer read from the memory of the trial says the
/// refusal alone.
#[test]
fn a_rounding_the_kernel_refuses_carries_its_ghost_however_often_its_preview_is_asked() {
    let mut bench = Bench::new("trial-ghost-again");
    let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let part = bench.part();
    let FeatureKind::Fillet(fillet) = spec(&bench, BodyKey::own(block), Command::Fillet) else {
        panic!("the command of a fillet makes no fillet");
    };
    // every edge of the block R6, past half its least side (10): no such body (one edge alone R25 rolls on the far
    // edges of the block and builds)
    let every = {
        let read = bench.session.read();
        let derived = read.derived();
        let body = derived.body(BodyKey::own(block)).expect("the block is built");
        let key = BodyKey::own(block);
        let picks = body.lines.iter().map(|l| Picked { name: l.name, seen: derived.seen_place(key, l.name) }).collect();
        TopoRef::picks(picks)
    };
    let spec = FeatureKind::Fillet(FilletFeature {
        legs: qymcad_doc::FilletLegs::Equal,
        radius: Value::literal(6.0),
        edges: every,
        ..fillet
    });
    let request = OpRequest::Feature(FeatureOp::Create(Box::new(NewFeature { spec, part, place: NodePlace::AtBar })));
    let mut later = Instant::now();
    let mut answer = bench.session.preview(&request);
    for _ in 0..TICKS {
        if !matches!(answer, Preview::Pending) {
            break;
        }
        later += DEBOUNCE + DEBOUNCE;
        let _ticked = bench.session.tick(later);
        answer = bench.session.preview(&request);
    }
    let mut seen = vec![answer];
    for _ in 0..ASKED_AGAIN {
        seen.push(bench.session.preview(&request));
    }
    let without: Vec<&Preview> =
        seen.iter().filter(|asked| !matches!(asked, Preview::Refused(refused) if refused.ghost.is_some())).collect();
    assert!(without.is_empty(), "{} of {} answers with no ghost: {without:#?}", without.len(), seen.len());
}

/// `spec` with its size - the radius of a rounding, the wall of a shell, the diameter of a hole - typed as `size`.
fn sized(mut spec: FeatureKind, size: f64) -> FeatureKind {
    if let FeatureKind::Fillet(fillet) = &mut spec {
        fillet.radius = Value::literal(size);
    }
    if let FeatureKind::Shell(shell) = &mut spec {
        shell.thickness = Value::literal(size);
    }
    if let FeatureKind::Hole(hole) = &mut spec {
        hole.diameter = Value::literal(size);
    }
    spec
}

/// The sizes a person types over, one after another, the last kept.
const TYPED_OVER: [f64; 3] = [1.0, 1.5, 2.0];

/// THE TRIALS OF A VALUE TYPED OVER ARE STOPPED, for every command that makes a node: its size typed 1, 1.5 and 2 one
/// after another while the workers are busy elsewhere, the preview of each asked and its trial started past the pause:
/// the trials of 1 and 1.5 are stopped when the next starts and land no answer, the preview of 2 shows a body.
/// Reported behaviour: 2, 3 and 4 typed into the radius of a rounding of a grid, the trial of 2 ran its 15 s, holding
/// the kernel, and the preview of 4 came after it and the trial of 3.
#[test]
fn the_trials_of_a_value_typed_over_are_stopped_and_answer_nothing() {
    let mut wrong = Vec::new();
    for command in COMMANDS {
        let mut bench = Bench::with_jobs(&format!("trial-typed-over-{command:?}"), Jobs::OnWorkers);
        let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
        let part = bench.part();
        let typed = |size: f64| {
            OpRequest::Feature(FeatureOp::Create(Box::new(NewFeature {
                spec: sized(spec(&bench, BodyKey::own(block), command), size),
                part,
                place: NodePlace::AtBar,
            })))
        };
        let requests: Vec<OpRequest> = TYPED_OVER.iter().map(|size| typed(*size)).collect();
        let mut later = Instant::now();
        {
            let _hold = bench.hold_workers();
            for request in &requests {
                let _asked = bench.session.preview(request);
                later += DEBOUNCE + DEBOUNCE;
                let _started = bench.session.tick(later);
            }
        }
        bench.settle();
        let (last, over) = requests.split_last().expect("values typed");
        for (request, size) in over.iter().zip(TYPED_OVER) {
            let answer = bench.session.preview(request);
            if !matches!(answer, Preview::Pending) {
                wrong.push(format!("{command:?}: the trial of {size} typed over answered: {answer:?}"));
            }
        }
        let mut answer = bench.session.preview(last);
        for _ in 0..TICKS {
            if !matches!(answer, Preview::Pending) {
                break;
            }
            later += DEBOUNCE + DEBOUNCE;
            let _landed = bench.session.tick(later);
            bench.settle();
            answer = bench.session.preview(last);
        }
        if !matches!(answer, Preview::Body(_)) {
            wrong.push(format!("{command:?}: the value kept shows {answer:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// THE TRIALS OF A TOOL PUT DOWN ARE STOPPED AND ANSWER NOTHING, for every command that makes a node: its preview asked
/// on the block, its trial started while the workers are busy elsewhere, the tool put down (`let_trials_go`) - the
/// workers let go, the trial lands no answer, and the preview asked again at the same revisions waits for a trial of
/// its own. Reported behaviour: a long rounding left with Esc kept trying and held the kernel; every preview after it
/// found the kernel busy and stood "working out" until the rounding ended on its own.
#[test]
fn the_trials_of_a_tool_put_down_are_stopped_and_answer_nothing() {
    let mut wrong = Vec::new();
    for command in COMMANDS {
        let mut bench = Bench::with_jobs(&format!("trial-let-go-{command:?}"), Jobs::OnWorkers);
        let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
        let part = bench.part();
        let request = OpRequest::Feature(FeatureOp::Create(Box::new(NewFeature {
            spec: spec(&bench, BodyKey::own(block), command),
            part,
            place: NodePlace::AtBar,
        })));
        {
            let _hold = bench.hold_workers();
            let asked = bench.session.preview(&request);
            let _started = bench.session.tick(Instant::now() + DEBOUNCE + DEBOUNCE);
            bench.session.let_trials_go();
            if !matches!(asked, Preview::Pending) {
                wrong.push(format!("{command:?}: GUARD: the first preview answered {asked:?} before any trial"));
            }
        }
        bench.settle();
        let again = bench.session.preview(&request);
        if !matches!(again, Preview::Pending) {
            wrong.push(format!("{command:?}: the trial let go answered: the preview shows {again:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// THE TRIAL OF THE REQUEST APPLIED IS LET FINISH, for every command that makes a node: its preview asked and its trial
/// started while the workers are busy elsewhere, the request applied and the tool put down, a frame after that no
/// trial is asked to stop. Reported behaviour: stopped, the rebuild built the whole body again from nothing. The request
/// taken back, its trial is asked to stop: it would hold the kernel before the rebuild of what is shown.
#[test]
fn the_trial_of_the_request_applied_is_let_finish_until_the_request_is_taken_back() {
    let mut wrong = Vec::new();
    for command in COMMANDS {
        let mut bench = Bench::with_jobs(&format!("trial-applied-{command:?}"), Jobs::OnWorkers);
        let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
        let part = bench.part();
        let request = OpRequest::Feature(FeatureOp::Create(Box::new(NewFeature {
            spec: spec(&bench, BodyKey::own(block), command),
            part,
            place: NodePlace::AtBar,
        })));
        {
            let _hold = bench.hold_workers();
            let _asked = bench.session.preview(&request);
            let mut now = Instant::now() + DEBOUNCE + DEBOUNCE;
            let _started = bench.session.tick(now);
            let _applied = bench.session.run(&request);
            bench.session.let_trials_go();
            now += DEBOUNCE;
            let _frame = bench.session.tick(now);
            let trials: Vec<StopState> = bench
                .session
                .read()
                .running_all()
                .into_iter()
                .filter(|job| job.kind == JobKind::Trial)
                .map(|job| job.stop)
                .collect();
            if trials != [StopState::NotAsked] {
                wrong.push(format!("{command:?}: the trials after the request was applied: {trials:?}"));
            }
            let _undone = bench.session.undo();
            let kept = bench
                .session
                .read()
                .running_all()
                .into_iter()
                .filter(|job| job.kind == JobKind::Trial && job.stop == StopState::NotAsked)
                .count();
            if kept > 0 {
                wrong.push(format!("{command:?}: {kept} trials still run for the request taken back"));
            }
        }
        bench.settle();
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// AN ASK AFTER A QUIET DESK IS TRIED AT THE NEXT TICK, AND A NUMBER TYPED AFTER IT ONCE, for every command that makes a
/// node: the size 1 asked alone lands at once; 1.5 and 2 asked 50 ms apart right after it wait for the pause after the
/// last of them and make one trial, of 2. Reported behaviour: every region of a drawing clicked for an extrusion showed
/// its body a quarter of a second late.
#[test]
fn a_lone_ask_is_tried_at_once_and_a_number_typed_after_it_once() {
    let mut wrong = Vec::new();
    for command in COMMANDS {
        let mut bench = Bench::new(&format!("trial-lone-{command:?}"));
        let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
        let part = bench.part();
        let [first, second, last] = TYPED_OVER.map(|size| {
            OpRequest::Feature(FeatureOp::Create(Box::new(NewFeature {
                spec: sized(spec(&bench, BodyKey::own(block), command), size),
                part,
                place: NodePlace::AtBar,
            })))
        });
        // the block's own asks are long over
        let start = Instant::now() + DEBOUNCE + DEBOUNCE;
        let _quiet = bench.session.tick(start);
        let mut landed = Vec::new();
        let key = DEBOUNCE / 5;
        for (request, at) in [(&first, start), (&second, start + key), (&last, start + 2 * key)] {
            let _frame = bench.session.tick(at);
            let _asked = bench.session.preview(request);
            landed.push(bench.session.tick(at).landed);
        }
        let _looked = bench.session.preview(&last);
        landed.push(bench.session.tick(start + 2 * key + DEBOUNCE).landed);
        if landed != [1, 0, 0, 1] {
            wrong.push(format!("{command:?}: the trials landed {landed:?}, not [1, 0, 0, 1]"));
        }
        let answer = bench.session.preview(&last);
        if !matches!(answer, Preview::Body(_)) {
            wrong.push(format!("{command:?}: the value kept shows {answer:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// How many circles the drawing extruded by the checks below holds.
const CIRCLES: u32 = 64;

/// A sketch of [`CIRCLES`] circles, each bounding a region.
fn circles_drawn(bench: &mut Bench) -> Id<SketchRec> {
    let sketch = bench.sketch();
    for k in 0..CIRCLES {
        let centre = Point2 { x: 10.0 * f64::from(k % 8), y: 10.0 * f64::from(k / 8) };
        bench.circle(sketch, Circle { centre, radius: 3.0 });
    }
    let regions = bench.sketch_held(sketch).contours.len();
    assert_eq!(regions, usize::try_from(CIRCLES).expect("fits"), "GUARD: every circle bounds a region");
    sketch
}

/// The request of a prism over every one of [`CIRCLES`] circles of a sketch, 5 up.
fn prism_of_circles(bench: &mut Bench) -> OpRequest {
    let sketch = circles_drawn(bench);
    let profiles: Vec<_> = bench.sketch_held(sketch).contours.ids().collect();
    bench.create(FeatureKind::Prism(PrismFeature {
        faces: Vec::new(),
        profiles,
        extent: Extent::Length { value: Value::literal(5.0) },
        combine: Combine::Add(Target::PartBody),
    }))
}

/// A PREVIEW ASKED AGAIN EVERY FRAME IS CHECKED ONCE while its trial has not answered, and shows its body once it has.
#[test]
fn a_preview_waiting_for_its_trial_is_checked_once() {
    let mut bench = Bench::new("preview-checked-once");
    let request = prism_of_circles(&mut bench);
    let mut last = None;
    let work = work_of(|| {
        for _ in 0..10 {
            last = Some(bench.session.preview(&request));
        }
    });
    assert!(matches!(last, Some(Preview::Pending)), "GUARD: the trial has not run: {last:?}");
    assert_eq!(work.of(WorkKind::RequestChecked), 1, "ten frames of one preview");
    let _landed = bench.session.tick(Instant::now() + DEBOUNCE + DEBOUNCE);
    let answer = bench.session.preview(&request);
    assert!(matches!(answer, Preview::Body(_)), "the trial landed: {answer:?}");
}

/// THE TRIAL OF AN EXTRUSION READS EACH REGION OF THE DRAWING A FEW TIMES, not once for each contour taken. Reported
/// behaviour: the preview of an extrusion of an imported drawing of thousands of splines did not come for seconds.
#[test]
fn the_trial_of_an_extrusion_of_many_contours_reads_each_region_a_few_times() {
    let mut bench = Bench::new("preview-regions-sought");
    let request = prism_of_circles(&mut bench);
    assert!(matches!(bench.session.preview(&request), Preview::Pending), "GUARD: a trial is asked");
    let trial = counted(|| bench.session.tick(Instant::now() + DEBOUNCE + DEBOUNCE));
    assert_eq!(trial.answer.landed, 1, "GUARD: the trial ran in the tick");
    let sought = trial.work.of(WorkKind::RegionSought);
    assert!(sought > 0, "GUARD: the regions sought are counted");
    assert!(sought <= 4 * u64::from(CIRCLES), "{sought} regions read for {CIRCLES} contours of one sketch");
}

/// A SKETCH READ WHOLE AS RUNS READS EACH REGION A FEW TIMES, not once for each contour: what an operation of the
/// Machining reads of a drawing picked by its row.
#[test]
fn the_runs_of_a_whole_sketch_read_each_region_a_few_times() {
    let mut bench = Bench::new("runs-regions-sought");
    let sketch = circles_drawn(&mut bench);
    bench.settle();
    let read = bench.session.read();
    let (facts, evaluation) = (read.facts(), &read.head().evaluation);
    let ask = RunsAsk { picks: &[AnyId::Sketch(sketch)], region: RegionRuns::Outline };
    let runs = counted(|| sketch_runs(SketchRead { doc: read.doc(), facts: &facts, evaluation }, ask));
    let laid = runs.answer.map(|runs| runs.runs.len());
    assert_eq!(laid, Ok(usize::try_from(CIRCLES).expect("fits")), "every circle is a run");
    let sought = runs.work.of(WorkKind::RegionSought);
    assert!(sought > 0, "GUARD: the regions sought are counted");
    assert!(sought <= 4 * u64::from(CIRCLES), "{sought} regions read for {CIRCLES} runs of one sketch");
}
