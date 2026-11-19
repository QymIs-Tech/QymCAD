//! NOTHING CHANGES THE DOCUMENT OUTSIDE THE EDIT DOOR: the selection, the view, the active context, the clipboard,
//! the ticks and a rebuild of everything leave the head and the history as they were, and the rebuild that follows
//! derives the head committed, never a revision in the middle of an operation; the delete of a datum plane is one
//! edit through that door, one step, taken back whole by one undo.

use std::time::Instant;

use qymcad_doc::{AnyId, DocKey, HistoryNames, ItemRef};
use qymcad_ops::{ClipRequest, ContextPath};
use qymcad_select::{NoRows, Picked, SelectionChange, SelectionOp};
use qymcad_session::{ClipOutcome, ContextChange, Navigated};
use qymcad_view::{CameraChange, OrbitCentre, ScreenVec};

use qymcad_math::Vec3;

use crate::bench::Bench;

/// What the edit door alone may change: the head's authored key and the steps undo and redo reach.
#[derive(Clone, Debug, PartialEq)]
struct Authored {
    key: DocKey,
    names: HistoryNames,
}

/// What the edit door alone may change, read now.
fn authored(bench: &Bench) -> Authored {
    let read = bench.session.read();
    Authored { key: read.head().key, names: read.names() }
}

/// One door that is no edit, and what it is called in a report.
struct NoEdit {
    what: &'static str,
    door: fn(&mut Bench),
}

/// The node of the block: the last node of the timeline.
fn last_node(bench: &Bench) -> qymcad_doc::Id<qymcad_doc::Node> {
    bench.session.read().doc().timeline().in_order().last().map(|n| n.id).expect("a node")
}

/// EVERY DOOR THAT IS NO EDIT LEAVES THE DOCUMENT AND ITS HISTORY: a fresh session ticked, a node selected and the
/// selection cleared, the view turned, the context moved to the root and back into the part, a node copied to the
/// clipboard and the clipboard cleared, twenty ticks, a rebuild of everything; after each the head and the history are
/// as they were, and the derived data settled is of the head.
#[test]
fn every_door_that_is_no_edit_leaves_the_document_and_its_history() {
    let mut bench = Bench::new("ported-no-edit-doors");
    let mut fresh = authored(&bench);
    for _ in 0..5 {
        let _tick = bench.session.tick(Instant::now());
    }
    assert_eq!(authored(&bench), fresh, "a fresh session ticked changed its document");
    let _node = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let doors = [
        NoEdit {
            what: "a node selected",
            door: |bench| {
                let node = last_node(bench);
                let picked = Picked::whole(ItemRef::Record(AnyId::Node(node)));
                bench.session.select(SelectionChange::of(SelectionOp::Replace, vec![picked]), &NoRows);
            },
        },
        NoEdit {
            what: "the selection cleared",
            door: |bench| bench.session.select(SelectionChange::of(SelectionOp::Clear, Vec::new()), &NoRows),
        },
        NoEdit {
            what: "the view turned",
            door: |bench| {
                let turn = CameraChange::Orbit { by: ScreenVec { x: 30.0, y: 10.0 }, about: OrbitCentre::ViewCentre };
                let _applied = bench.session.view(turn);
            },
        },
        NoEdit {
            what: "the context moved to the root and back",
            door: |bench| {
                let part = bench.part();
                assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::root())), Navigated::Moved);
                assert_eq!(bench.session.navigate(ContextChange::Enter(part)), Navigated::Moved);
            },
        },
        NoEdit {
            what: "a node copied and the clipboard cleared",
            door: |bench| {
                let node = last_node(bench);
                assert_eq!(bench.session.clip(ClipRequest::Node(node)), ClipOutcome::Held);
                assert_eq!(bench.session.clip(ClipRequest::Clear), ClipOutcome::Cleared);
            },
        },
        NoEdit {
            what: "twenty ticks",
            door: |bench| {
                for _ in 0..20 {
                    let _tick = bench.session.tick(Instant::now());
                }
            },
        },
        NoEdit { what: "a rebuild of everything", door: |bench| bench.session.rebuild_everything() },
    ];
    fresh = authored(&bench);
    let mut faults = Vec::new();
    for row in doors {
        (row.door)(&mut bench);
        bench.settle();
        if authored(&bench) != fresh {
            faults.push(format!("{}: the document or its history changed", row.what));
        }
        let read = bench.session.read();
        if read.derived().for_key() != Some(read.head().key) {
            faults.push(format!("{}: the derived data settled is not of the head", row.what));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// THE DELETE OF A DATUM PLANE IS ONE EDIT: a plane 10 above XY made, its node deleted alone through the edit door
/// changes the head and adds one step of undo; one undo gives the head back as it stood before the delete.
#[test]
fn the_delete_of_a_datum_plane_is_one_edit_and_one_undo_takes_it_back() {
    use qymcad_doc::{BasePlane, OffsetBase};
    use qymcad_ops::{Cascade, DeleteNode, OpRequest, TimelineOp};

    let mut bench = Bench::new("datum-delete-one-edit");
    let made =
        bench.run(&crate::bench::datum(&bench, crate::bench::plane_from(OffsetBase::World(BasePlane::Xy), 10.0)));
    bench.settle();
    let node = qymcad_doc::first_node(&made).expect("the plane's node");
    let before = authored(&bench);
    bench.run(&OpRequest::Timeline(TimelineOp::Delete(DeleteNode { node, dependents: Cascade::Alone })));
    bench.settle();
    let deleted = authored(&bench);
    let _undone = bench.session.undo();
    bench.settle();
    let back = authored(&bench);
    assert_ne!(deleted.key, before.key, "the delete of the plane changed nothing");
    assert_eq!(deleted.names.undo.len(), before.names.undo.len() + 1, "the delete of the plane is not one step");
    assert_eq!(back.key, before.key, "one undo did not give the head back as it stood before the delete");
}
