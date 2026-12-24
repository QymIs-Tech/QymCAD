//! THE COUNT OF SURFACES OF A TOOL PUT DOWN IS LET GO: the block brought in from an STL, the faces of each kind asked
//! as the bar of the recognition asks them, the tool put down while the count runs - the count is asked to stop at
//! once, its place says nothing, and the same count asked again is counted anew to the six planes of the block.
//!
//! Reported behaviour: the recognition of a heavy mesh left with Esc went on counting to its end, and the rebuild and
//! the next tool stood behind it.

use std::time::{Duration, Instant};

use qymcad_doc::{FeatureKind, MeshRecognisedFeature, Value};
use qymcad_jobs::{JobKind, StopState};
use qymcad_math::{Angle, Length, Relative};
use qymcad_meshfit::RecogniseSettings;
use qymcad_ops::{DerivedFacts, KindFacts, KindsAsk, MeshPart};
use qymcad_session::ImportFrom;

use crate::bench::{Bench, Jobs};
use crate::import::block_stl;
use crate::import_sources::land;

/// How long the count of a block of twelve triangles is waited for.
const PATIENCE: Duration = Duration::from_secs(60);

/// Whether a stop was asked of each count still running.
fn counts_running(bench: &Bench) -> Vec<StopState> {
    let running = bench.session.read().running_all();
    running.into_iter().filter(|job| job.kind == JobKind::Recognise).map(|job| job.stop).collect()
}

#[test]
fn the_count_of_a_tool_put_down_is_stopped_and_counted_anew_when_asked_again() {
    let mut bench = Bench::with_jobs("count-let-go", Jobs::OnWorkers);
    let file = block_stl(&bench.folder());
    let part = *land(&mut bench, ImportFrom::File(file)).first().expect("the block lands as a part");
    bench.enter(part);
    bench.settle();
    let mesh = bench.doc(|doc| doc.timeline().in_order().last().map(|node| node.id)).expect("the node of the mesh");
    let ask = KindsAsk { body: Bench::body_ref(mesh), settings: RecogniseSettings::default(), of: MeshPart::Whole };
    {
        let _hold = bench.hold_workers();
        assert_eq!(bench.session.read().facts().surface_kinds(ask), KindFacts::Counting, "GUARD: the count is asked");
        let _started = bench.session.tick(Instant::now());
        assert_eq!(counts_running(&bench), [StopState::NotAsked], "GUARD: the count runs");
        bench.session.let_trials_go();
        let left = counts_running(&bench);
        assert!(!left.contains(&StopState::NotAsked), "the tool is put down and its count goes on: {left:?}");
    }
    let until = Instant::now() + PATIENCE;
    while !counts_running(&bench).is_empty() {
        assert!(Instant::now() < until, "the count let go did not end in {PATIENCE:?}");
        let _landed = bench.session.tick(Instant::now());
        std::thread::sleep(Duration::from_millis(5));
    }
    let mut again = bench.session.read().facts().surface_kinds(ask);
    assert_eq!(again, KindFacts::Counting, "the count let go answered");
    while again == KindFacts::Counting {
        assert!(Instant::now() < until, "the count asked again did not land in {PATIENCE:?}");
        let _landed = bench.session.tick(Instant::now());
        std::thread::sleep(Duration::from_millis(5));
        again = bench.session.read().facts().surface_kinds(ask);
    }
    let KindFacts::Counted(counts) = again else { panic!("the count asked again came to {again:?}") };
    assert_eq!(counts.plane, 6, "the block is six planes, counted {counts:?}");
}

/// THE COUNT AT THE SETTINGS BEFORE IS STOPPED once others are asked: the tolerance typed anew while the count of the
/// tolerance before runs leaves one count waited for, the last. Counted on, every key pressed in the field held a
/// thread for as long as a whole recognition takes.
#[test]
fn a_count_at_other_settings_stops_the_one_before() {
    let mut bench = Bench::with_jobs("count-other-settings", Jobs::OnWorkers);
    let file = block_stl(&bench.folder());
    let part = *land(&mut bench, ImportFrom::File(file)).first().expect("the block lands as a part");
    bench.enter(part);
    bench.settle();
    let mesh = bench.doc(|doc| doc.timeline().in_order().last().map(|node| node.id)).expect("the node of the mesh");
    let at = |factor: f64| KindsAsk {
        body: Bench::body_ref(mesh),
        settings: RecogniseSettings { tolerance_factor: Relative::of(factor), ..RecogniseSettings::default() },
        of: MeshPart::Whole,
    };
    let _hold = bench.hold_workers();
    for factor in [1.0, 2.0, 3.0] {
        assert_eq!(bench.session.read().facts().surface_kinds(at(factor)), KindFacts::Counting, "asked at {factor}");
        let _started = bench.session.tick(Instant::now());
    }
    let going = counts_running(&bench).into_iter().filter(|stop| *stop == StopState::NotAsked).count();
    assert_eq!(going, 1, "{going} counts go on after the last tolerance typed");
}

/// THE COUNT OF THE RECOGNITION ENTER MAKES GOES ON when the tool is put down after it, for the build of the node waits
/// for what it finds; the step undone, or its rebuild stopped, nobody waits and it is stopped. Counts of other settings
/// than the ones applied are let go with the tool.
///
/// Reported behaviour: Enter pressed while the surfaces of a heavy mesh were counted began the recognition again.
#[test]
fn the_count_of_the_recognition_applied_goes_on_until_the_step_is_taken_back() {
    /// What is done after Enter, and whether the count goes on.
    struct Row {
        named: &'static str,
        applied: f64,
        then: fn(&mut Bench),
        goes_on: bool,
    }
    let rows = [
        Row { named: "put-down", applied: 1.0, then: |_| {}, goes_on: true },
        Row { named: "undone", applied: 1.0, then: |bench| bench.undo_steps(1), goes_on: false },
        Row { named: "other", applied: 2.0, then: |_| {}, goes_on: false },
        Row {
            named: "rebuild-stopped",
            applied: 1.0,
            then: |bench| {
                let _started = bench.session.tick(Instant::now());
                let _stopped = bench.session.stop_rebuild();
            },
            goes_on: false,
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut bench = Bench::with_jobs(&format!("count-applied-{}", row.named), Jobs::OnWorkers);
        let file = block_stl(&bench.folder());
        let part = *land(&mut bench, ImportFrom::File(file)).first().expect("the block lands as a part");
        bench.enter(part);
        bench.settle();
        let mesh = bench.doc(|doc| doc.timeline().in_order().last().map(|node| node.id)).expect("the mesh");
        let settings = RecogniseSettings {
            tolerance_factor: Relative::of(1.0),
            sharp: Angle::degrees(30.0),
            within: Length::mm(0.0),
        };
        let ask = KindsAsk { body: Bench::body_ref(mesh), settings, of: MeshPart::Whole };
        let _hold = bench.hold_workers();
        assert_eq!(bench.session.read().facts().surface_kinds(ask), KindFacts::Counting, "GUARD: the count is asked");
        let _started = bench.session.tick(Instant::now());
        assert_eq!(counts_running(&bench), [StopState::NotAsked], "GUARD: the count runs");
        let request = bench.create(FeatureKind::MeshRecognised(MeshRecognisedFeature {
            source: Bench::body_ref(mesh),
            tolerance: Value::literal(row.applied),
            sharp: Value::literal(30.0),
            simplify: Value::literal(0.0),
        }));
        let _made = bench.run(&request);
        bench.session.let_trials_go();
        (row.then)(&mut bench);
        let goes_on = counts_running(&bench).contains(&StopState::NotAsked);
        if goes_on != row.goes_on {
            faults.push(format!("{}: the count goes on: {goes_on}", row.named));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
