//! THE PROGRAM ENDS WHILE WORK RUNS IN THE BACKGROUND: the session closed while a rebuild of everything of the shipped
//! propeller runs on the workers, and while the trial of a rounding of a block runs, ends within the time it is given,
//! with no job left running, the end asked by the person (on the example nothing changed) or by the system.

use std::time::{Duration, Instant};

use qymcad_doc::{FeatureKind, FilletFeature, TopoRef, Value};
use qymcad_jobs::JobKind;
use qymcad_math::Vec3;
use qymcad_ops::OpDoor;
use qymcad_session::{CloseIntent, CloseOutcome, DEBOUNCE};

use crate::bench::{Bench, Jobs};

/// How long the session is given to end.
const WITHIN: Duration = Duration::from_secs(10);

/// What runs when the session is closed.
#[derive(Clone, Copy, Debug)]
enum Running {
    /// A rebuild of everything of the propeller.
    Rebuild,
    /// The trial of a rounding R2 of a top edge of a block.
    Trial,
}

/// A bench on the workers with `running` started and seen running.
fn running(running: Running, intent: CloseIntent) -> Bench {
    let mut bench = Bench::with_jobs(&format!("ported-close-{running:?}-{intent:?}"), Jobs::OnWorkers);
    let kind = match running {
        Running::Rebuild => {
            bench.example_opened("propeller.qcad");
            bench.session.rebuild_everything();
            JobKind::Rebuild
        }
        Running::Trial => {
            let block = bench.block(Vec3 { x: 40.0, y: 30.0, z: 10.0 });
            let edge = bench.edges_at(block, 10.0).first().copied().expect("an edge on the top of the block");
            let rounding = bench.create(FeatureKind::Fillet(FilletFeature {
                legs: qymcad_doc::FilletLegs::Equal,
                counted_from: Vec::new(),
                edge_spans: Vec::new(),
                partial: qymcad_doc::FilletPartial::Whole,
                source: Bench::body_ref(block),
                edges: TopoRef::picks(vec![bench.pick(block, edge)]),
                radius: Value::literal(2.0),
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
            }));
            let _asked = bench.session.check(&rounding);
            JobKind::Trial
        }
    };
    let later = Instant::now() + DEBOUNCE + DEBOUNCE;
    let seen = bench.session.tick(later).running.iter().any(|job| job.kind == kind);
    assert!(seen, "GUARD: {running:?} runs when the session is closed");
    bench
}

/// A case: what runs, and how the end is asked. A quit of a document changed asks about the work first, so the
/// person's quit is taken on the example opened, which nothing changed.
struct Case {
    work: Running,
    intent: CloseIntent,
}

const CASES: [Case; 3] = [
    Case { work: Running::Rebuild, intent: CloseIntent::Quit },
    Case { work: Running::Rebuild, intent: CloseIntent::Signal },
    Case { work: Running::Trial, intent: CloseIntent::Signal },
];

#[test]
fn the_session_closed_while_work_runs_in_the_background_ends_within_its_time() {
    let mut faults = Vec::new();
    for case in CASES {
        let mut bench = running(case.work, case.intent);
        let began = Instant::now();
        let outcome = bench.session.close(case.intent, WITHIN);
        let took = began.elapsed();
        if outcome != CloseOutcome::Closed || took > WITHIN {
            faults.push(format!("{:?}, {:?}: {outcome:?} after {took:?}", case.work, case.intent));
        }
    }
    assert!(faults.is_empty(), "the session closed while work ran:\n{}", faults.join("\n"));
}
