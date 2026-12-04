//! A MESH BEING RECOGNISED, AND THE PART OR THE MESH DELETED BEFORE IT IS DONE: the block brought in from an STL, its
//! recognition laid while every worker is held, so the rebuild that recognises it waits; the part, or the node of the
//! mesh alone, deleted then; the workers let go, the program comes to rest with nothing running, the part gone with
//! nothing of it derived, or the recognition red saying what it lost.
//!
//! The rebuild stopped instead takes the recognition back, red nowhere.
//!
//! Reported behaviour: a body recognised from an STL and, without waiting for it, the part or the STL deleted - the
//! spinner turned for ever while nothing happened.

use std::time::Instant;

use qymcad_doc::{AnyId, FeatureKind, Id, ItemRef, MeshRecognisedFeature, Node, Value};
use qymcad_ops::{Cascade, delete_request};
use qymcad_rebuild::NodeOutcome;
use qymcad_session::{ImportFrom, OpOutcome};

use crate::bench::{Bench, Jobs};
use crate::import::block_stl;
use crate::import_sources::land;

/// What a check does while the recognition waits.
#[derive(Clone, Copy, Debug)]
enum Deleted {
    /// Deletes the part the mesh came into.
    Part,
    /// Deletes the node of the mesh, alone.
    Mesh,
    /// Deletes nothing and stops the rebuild, as the Cancel of its card does.
    Stopped,
}

/// Whether the document holds the part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    /// It is still in the document.
    Held,
    /// It is deleted.
    Gone,
}

/// What the program shows once it comes to rest.
struct AtRest {
    /// How many jobs still run after the program settled.
    running: usize,
    /// Whether the document holds the part.
    part: Part,
    /// The outcome of the recognition as derived, if any.
    recognition: Option<NodeOutcome>,
    /// What the program said.
    said: String,
}

/// The block brought in, its recognition laid with the workers held, `deleted` deleted, and the program let come to
/// rest.
fn deleted_while_recognised(deleted: Deleted) -> AtRest {
    let mut bench = Bench::with_jobs(&format!("ported-recognise-deleted-{deleted:?}"), Jobs::OnWorkers);
    let file = block_stl(&bench.folder());
    let part = *land(&mut bench, ImportFrom::File(file)).first().expect("the block lands as a part");
    bench.enter(part);
    let mesh: Id<Node> =
        bench.doc(|doc| doc.timeline().in_order().last().map(|node| node.id)).expect("the node of the mesh brought in");
    let recognised = {
        let _hold = bench.hold_workers();
        let laid = bench.outcome(&bench.create(FeatureKind::MeshRecognised(MeshRecognisedFeature {
            source: Bench::body_ref(mesh),
            tolerance: Value::literal(1.0),
            sharp: Value::literal(30.0),
            simplify: Value::literal(0.0),
        })));
        let recognised = match laid {
            OpOutcome::Done { made, .. } => qymcad_doc::first_node(&made),
            other @ (OpOutcome::Unchanged | OpOutcome::Pending | OpOutcome::Refused(_) | OpOutcome::Busy) => {
                panic!("the recognition was not laid: {other:?}")
            }
        };
        let waiting = bench.session.tick(Instant::now());
        let rebuild_waits = waiting.running.iter().any(|job| job.kind == qymcad_jobs::JobKind::Rebuild);
        assert!(rebuild_waits, "GUARD: the rebuild that recognises the mesh waits for a worker");
        bench.in_root();
        let item = match deleted {
            Deleted::Part => Some(ItemRef::Record(AnyId::Component(part))),
            Deleted::Mesh => Some(ItemRef::Record(AnyId::Node(mesh))),
            Deleted::Stopped => None,
        };
        if let Some(item) = item {
            let request = delete_request(bench.session.read().doc(), &[item], Cascade::Alone).expect("a delete");
            let gone = bench.outcome(&request);
            assert!(matches!(gone, OpOutcome::Done { .. }), "{deleted:?} deleted while recognised: {gone:?}");
        } else {
            assert!(
                matches!(bench.session.stop_rebuild(), qymcad_rebuild::StopOutcome::Asked { .. }),
                "the stop is not asked"
            );
        }
        recognised.expect("the node of the recognition")
    };
    bench.settle();
    let running = bench.session.tick(Instant::now()).running.len();
    let part = if bench.doc(|doc| doc.holds(AnyId::Component(part))) { Part::Held } else { Part::Gone };
    AtRest { running, part, recognition: bench.state(recognised), said: bench.said().join("; ") }
}

#[test]
fn the_part_deleted_while_its_mesh_is_recognised_leaves_nothing_running() {
    let rest = deleted_while_recognised(Deleted::Part);
    assert_eq!(rest.running, 0, "the part is deleted and jobs still run");
    assert_eq!(rest.part, Part::Gone, "GUARD: the part is deleted");
    assert_eq!(rest.recognition, None, "the recognition of the part deleted is still derived: {:?}", rest.recognition);
}

#[test]
fn the_mesh_deleted_while_it_is_recognised_leaves_nothing_running_and_the_recognition_red() {
    let rest = deleted_while_recognised(Deleted::Mesh);
    assert_eq!(rest.running, 0, "the mesh is deleted and jobs still run");
    assert_eq!(rest.part, Part::Held, "GUARD: the part stays when its mesh alone is deleted");
    assert!(
        matches!(rest.recognition, Some(NodeOutcome::Failed { .. } | NodeOutcome::Unbuilt { .. })),
        "the recognition of the mesh deleted came to {:?}, not red",
        rest.recognition
    );
}

/// A RECOGNITION STOPPED BEFORE IT IS DONE IS TAKEN BACK, NOT LEFT RED: the block's recognition laid while the
/// workers are held, the rebuild stopped as the Cancel of its card does; at rest nothing runs, the part stays, the
/// recognition is taken back, not standing red, and the person is told the rebuild was cancelled and the step taken
/// back.
#[test]
fn a_recognition_stopped_before_it_is_done_is_taken_back_not_left_red() {
    let rest = deleted_while_recognised(Deleted::Stopped);
    let mut faults = Vec::new();
    if rest.running != 0 || rest.part != Part::Held {
        faults.push(format!("{} jobs run, the part {:?}", rest.running, rest.part));
    }
    if matches!(rest.recognition, Some(NodeOutcome::Failed { .. })) {
        faults.push(format!("the recognition stopped stands red: {:?}", rest.recognition));
    }
    if !rest.said.contains("io-rebuild-cancelled") {
        faults.push(format!("the cancel is not said: {}", rest.said));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
