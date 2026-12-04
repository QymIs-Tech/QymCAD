//! The session rule of a rebuild that did not finish: a stop asked by the person takes back the one edit it was
//! deriving, when the revision under that edit was derived, and only then.

use qymcad_rebuild::StopOutcome;

use qymcad_math::Vec3;

use crate::bench::{Bench, Jobs};

/// What happens before the stop.
#[derive(Clone, Copy, Debug)]
enum Before {
    /// One edit over a derived revision.
    OneEdit,
    /// Two edits before any rebuild: the revision under the last was never derived.
    TwoEdits,
    /// No edit: everything is built again.
    Everything,
}

/// A row: what was done, and whether the stop takes the last step back.
struct Row {
    before: Before,
    taken_back: bool,
}

/// Over every way a rebuild is begun: the stop asked while it waits for a worker takes back exactly the one edit over
/// a derived revision, gives it to redo and says so; otherwise the document stays and nothing goes to redo.
#[test]
fn a_rebuild_stopped_by_the_person_takes_back_only_an_edit_over_a_derived_revision() {
    let rows = [
        Row { before: Before::OneEdit, taken_back: true },
        Row { before: Before::TwoEdits, taken_back: false },
        Row { before: Before::Everything, taken_back: false },
    ];
    for row in rows {
        let mut bench = Bench::with_jobs(&format!("stop-{:?}", row.before), Jobs::OnWorkers);
        let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 5.0 });
        let derived = bench.session.read().head().key;
        match row.before {
            Before::OneEdit => bench.height(block, 6.0),
            Before::TwoEdits => {
                bench.height(block, 6.0);
                bench.height(block, 7.0);
            }
            Before::Everything => bench.session.rebuild_everything(),
        }
        let edited = bench.session.read().head().key;
        let undo_before = bench.session.read().names().undo.len();
        {
            let _hold = bench.hold_workers();
            let _started = bench.session.tick(std::time::Instant::now());
            assert!(matches!(bench.session.stop_rebuild(), StopOutcome::Asked { .. }), "{:?}", row.before);
        }
        bench.settle();
        let read = bench.session.read();
        let said = bench.said().join("; ");
        if row.taken_back {
            assert_eq!(read.head().key, derived, "{:?}: the edit is taken back; said {said}", row.before);
            assert_eq!(read.names().redo.len(), 1, "{:?}: redo brings it back", row.before);
            assert!(said.contains("io-rebuild-cancelled-undone"), "{:?}: said {said}", row.before);
        } else {
            assert_eq!(read.head().key, edited, "{:?}: nothing is taken back; said {said}", row.before);
            assert_eq!(read.names().undo.len(), undo_before, "{:?}", row.before);
            assert!(read.names().redo.is_empty(), "{:?}", row.before);
        }
    }
}

/// A NODE A STOP LEFT UNBUILT IS BUILT BY THE NEXT PASS, ITS RECIPE UNCHANGED: a block made 6 and then 7 high before any
/// rebuild, the rebuild stopped while it waits for a worker - nothing is taken back, the block stands unbuilt, and the
/// report says the run was stopped having built nothing. A
/// parameter added afterwards, which the block does not read, runs the next pass: the block stands built, 7 high.
#[test]
fn a_node_a_stop_left_unbuilt_is_built_by_the_next_pass() {
    let mut bench = Bench::with_jobs("stop-retried", Jobs::OnWorkers);
    let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 5.0 });
    bench.height(block, 6.0);
    bench.height(block, 7.0);
    {
        let _hold = bench.hold_workers();
        let _started = bench.session.tick(std::time::Instant::now());
        assert!(matches!(bench.session.stop_rebuild(), StopOutcome::Asked { .. }));
    }
    bench.settle();
    let stopped = bench.state(block);
    let report = bench.session.read().derived().report().clone();
    assert!(
        report.ended == qymcad_rebuild::RebuildEnd::Stopped && report.built == 0,
        "the stopped rebuild reports {report:?}, not a stop that built nothing"
    );
    bench.param("unread", 1.0);
    bench.settle();
    let built = matches!(bench.state(block), Some(qymcad_rebuild::NodeOutcome::Built));
    let height = bench.size_of(block).z;
    assert!(
        built && (height - 7.0).abs() < 1e-6,
        "stopped it stood {stopped:?}; after the next pass {:?}, {height} high, not built 7 high",
        bench.state(block)
    );
}

/// THE PERSON'S STOP TAKES ITS EDIT BACK AT THE PRESS, NOT WHEN THE RUN LANDS, ASKED ONCE: over every way a rebuild is
/// begun, the stop asked while the rebuild waits for a worker - the run not landed - takes back the one edit over a
/// derived revision there and then, and a second and a third press ask nothing more and say nothing more; the window
/// reads the stop asked of the run. Reported behaviour: Cancel of a rebuild could be pressed again and again, and the
/// window stood for minutes, the edit taken back only when the kernel let the run go.
#[test]
fn the_persons_stop_takes_its_edit_back_at_the_press_and_is_asked_once() {
    let rows = [
        Row { before: Before::OneEdit, taken_back: true },
        Row { before: Before::TwoEdits, taken_back: false },
        Row { before: Before::Everything, taken_back: false },
    ];
    let mut wrong = Vec::new();
    for row in rows {
        let mut bench = Bench::with_jobs(&format!("stop-at-press-{:?}", row.before), Jobs::OnWorkers);
        let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 5.0 });
        let derived = bench.session.read().head().key;
        match row.before {
            Before::OneEdit => bench.height(block, 6.0),
            Before::TwoEdits => {
                bench.height(block, 6.0);
                bench.height(block, 7.0);
            }
            Before::Everything => bench.session.rebuild_everything(),
        }
        let edited = bench.session.read().head().key;
        let _hold = bench.hold_workers();
        let _started = bench.session.tick(std::time::Instant::now());
        let first = bench.session.stop_rebuild();
        let again = [bench.session.stop_rebuild(), bench.session.stop_rebuild()];
        let head = bench.session.read().head().key;
        let shown = bench.session.read().running();
        let rebuilds: Vec<_> = shown.iter().filter(|job| job.kind == qymcad_jobs::JobKind::Rebuild).collect();
        let stop_seen = !rebuilds.is_empty() && rebuilds.iter().all(|job| job.stop == qymcad_jobs::StopState::Asked);
        let said = bench.said().join("; ");
        if !matches!(first, StopOutcome::Asked { .. }) {
            wrong.push(format!("{:?}: the first press asked {first:?}", row.before));
        }
        if again.iter().any(|outcome| *outcome != StopOutcome::AskedBefore) {
            wrong.push(format!("{:?}: a press again asked {again:?}", row.before));
        }
        let expected = if row.taken_back { derived } else { edited };
        if head != expected {
            wrong
                .push(format!("{:?}: before the run landed the head is not the one expected; said {said}", row.before));
        }
        if said.matches("io-rebuild-cancel").count() > 1 {
            wrong.push(format!("{:?}: said more than once: {said}", row.before));
        }
        if !stop_seen {
            wrong.push(format!("{:?}: the running view of the rebuild does not say its stop", row.before));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
