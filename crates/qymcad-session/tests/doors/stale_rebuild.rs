//! A STALE BACKGROUND RESULT NEVER OVERWRITES NEWER EDITS: a rebuild that ran for a revision the person has since
//! moved past is not taken as the head's, the rebuild follows the head again, and once everything lands the bodies are
//! those of the last edit; a rebuild of a document left untouched is taken; a part moved while a rebuild runs keeps
//! both the move and the bodies.

use std::time::Instant;

use qymcad_math::{Placement, Vec3};
use qymcad_ops::{AssemblyOp, OpRequest, PlaceComponent};
use qymcad_session::GestureStep;

use crate::bench::{Bench, Jobs};

/// The block of every row: a square of 20 extruded 5.
const BLOCK: Vec3 = Vec3 { x: 20.0, y: 20.0, z: 5.0 };

/// What is done while the rebuild of a first edit waits for a worker.
#[derive(Clone, Copy, Debug)]
enum During {
    /// Nothing: the document is left untouched.
    Nothing,
    /// A second height laid.
    AnotherHeight,
    /// Three heights laid one over another.
    ThreeHeights,
}

/// A row: what is done while the rebuild waits, and the height the body must stand at once everything landed.
struct Row {
    during: During,
    height: f64,
}

/// AN EDIT MADE WHILE A REBUILD RUNS IS NEVER LOST: the height set to 6 and its rebuild started while every worker is
/// held, then other heights laid; once the workers are free and everything lands, the derived data is of the head and
/// the body stands at the last height laid; left untouched, the rebuild of the 6 is taken.
#[test]
fn an_edit_made_while_a_rebuild_runs_is_never_lost() {
    let rows = [
        Row { during: During::Nothing, height: 6.0 },
        Row { during: During::AnotherHeight, height: 7.0 },
        Row { during: During::ThreeHeights, height: 9.0 },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut bench = Bench::with_jobs(&format!("ported-stale-{:?}", row.during), Jobs::OnWorkers);
        let node = bench.block(BLOCK);
        bench.height(node, 6.0);
        {
            let _hold = bench.hold_workers();
            let _started = bench.session.tick(Instant::now());
            match row.during {
                During::Nothing => {}
                During::AnotherHeight => bench.height(node, 7.0),
                During::ThreeHeights => {
                    for height in [7.0, 8.0, 9.0] {
                        bench.height(node, height);
                        let _ticked = bench.session.tick(Instant::now());
                    }
                }
            }
        }
        bench.settle();
        let read = bench.session.read();
        if read.derived().for_key() != Some(read.head().key) {
            faults.push(format!("{:?}: the derived data is not of the head", row.during));
        }
        let size = bench.size_of(node);
        if (size.z - row.height).abs() > 1e-6 {
            faults.push(format!("{:?}: the body stands {} high, {} expected", row.during, size.z, row.height));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A PART MOVED WHILE A REBUILD RUNS KEEPS BOTH: a second part stands beside the first; the height of the first is
/// set and its rebuild held on the workers while the second part is dragged 37 along X by a gesture of five frames;
/// once everything lands the second part stands where the drag left it and the first body has its new height.
#[test]
fn a_part_moved_while_a_rebuild_runs_keeps_both_the_move_and_the_bodies() {
    let mut bench = Bench::with_jobs("ported-stale-drag", Jobs::OnWorkers);
    let node = bench.block(BLOCK);
    let root = bench.session.read().doc().root();
    let second = bench
        .run(&OpRequest::Assembly(AssemblyOp::NewPart(qymcad_ops::NewComponent {
            parent: root,
            placement: Placement::shift(Vec3 { x: 60.0, y: 0.0, z: 0.0 }),
        })))
        .iter()
        .find_map(|id| if let qymcad_doc::AnyId::Component(c) = id { Some(*c) } else { None })
        .expect("a second part");
    bench.settle();
    bench.height(node, 8.0);
    let place = |x: f64| {
        OpRequest::Assembly(AssemblyOp::Place(PlaceComponent {
            component: second,
            placement: Placement::shift(Vec3 { x, y: 0.0, z: 0.0 }),
        }))
    };
    {
        let _hold = bench.hold_workers();
        let _started = bench.session.tick(Instant::now());
        for frame in 1..=5 {
            let x = 60.0 + 37.0 * f64::from(frame) / 5.0;
            let step = if frame == 1 { GestureStep::Begin(place(x)) } else { GestureStep::Update(place(x)) };
            let _shown = bench.session.gesture(step);
        }
        let _finished = bench.session.gesture(GestureStep::Finish);
    }
    bench.settle();
    let read = bench.session.read();
    let stands = read.doc().component(second).map(|c| c.placement.shift.x);
    assert!(stands.is_some_and(|x| (x - 97.0).abs() < 1e-9), "the second part stands at {stands:?}, 97 expected");
    assert!((bench.size_of(node).z - 8.0).abs() < 1e-6, "the first body has its new height: {:?}", bench.size_of(node));
}
