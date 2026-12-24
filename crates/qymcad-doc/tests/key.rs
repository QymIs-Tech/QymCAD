//! The dirty key contract: it moves for a write to every authored part of a document, every part to its own key; it
//! holds for clones, for an equal document built again, and across undo and redo; the key a commit computes from the
//! parts it reused equals the key computed from scratch, and what it costs (`cost`); the digests of the sketches
//! carried from revision to revision (`digests`).

#[path = "key/cost.rs"]
mod cost;
#[path = "key/digests.rs"]
mod digests;
mod fixture;

use std::collections::BTreeMap;

use fixture::{KindWrite, Plain, start, step, writes};
use qymcad_doc::{Committed, DocKey, Document, Id, IdAlloc, SketchPointRec, StoreEdit, StoreKind, UndoOutcome};
use qymcad_math::Point2;

#[test]
fn the_key_moves_for_every_authored_part_each_to_its_own_key() {
    let base = start().head().key;
    let mut keys: BTreeMap<DocKey, StoreKind> = BTreeMap::new();
    let mut faults = Vec::new();
    for KindWrite { kind, write } in writes() {
        let mut history = start();
        let ran = history.run::<()>(step("write"), &Plain, &mut |edit| {
            write(edit);
            Ok(())
        });
        if let Err(refused) = ran {
            faults.push(format!("{kind:?}: refused: {refused:?}"));
            continue;
        }
        let key = history.head().doc.authored_key();
        if key == base {
            faults.push(format!("{kind:?}: the key from scratch did not move"));
        }
        if key != history.head().key {
            faults.push(format!("{kind:?}: the committed key differs from the key from scratch"));
        }
        if let Some(other) = keys.insert(key, kind) {
            faults.push(format!("{kind:?}: the same key as a write to {other:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
    assert_eq!(keys.len(), StoreKind::ALL.len());
}

#[test]
fn the_key_holds_for_clones_and_for_the_same_document_built_again() {
    let history = start();
    let head = history.head();
    let cloned = Document::clone(&head.doc);
    assert_eq!(cloned.authored_key(), head.key);
    assert_eq!(head.doc.authored_key(), head.key);
    assert_eq!(start().head().key, head.key, "the key holds no address, revision or time");
}

#[test]
fn the_key_follows_undo_and_redo_and_ignores_revision_numbers() {
    let mut history = start();
    let before = history.head().key;
    let rows = writes();
    let write = rows.iter().find(|row| row.kind == StoreKind::Meta).expect("a write of the properties").write;
    let ran = history
        .run::<()>(step("meta"), &Plain, &mut |edit| {
            write(edit);
            Ok(())
        })
        .expect("runs");
    let Committed::Step { state, .. } = ran.committed else {
        panic!("a write of the title makes a step");
    };
    let after = state.key;

    assert!(matches!(history.undo(), UndoOutcome::Undone { .. }));
    assert_eq!(history.head().key, before);
    assert_ne!(history.head().rev, state.rev, "undo makes a new revision of the old content");
    assert!(matches!(history.redo(), UndoOutcome::Redone { .. }));
    assert_eq!(history.head().key, after);
    assert_eq!(history.head().doc.authored_key(), after);
}

/// Two points of a sketch with ids one apart, standing mirrored about the y axis, moved together along it: the move of
/// a stick drawn across a sketch and dragged by both ends. Reported behaviour: the stick from (-15, 15) to (15, 15)
/// dragged 4 mm down was taken for no change - the key of the moved document was the key of the document before, and
/// the step was dropped. The entries of a map were summed as they were hashed, and the hashes of two entries that differ
/// in the last bit of the id and the sign of x cancelled in the sum for any common change of y.
#[test]
fn the_key_moves_for_two_mirrored_points_moved_together() {
    let mut faults = Vec::new();
    for from in [1_000_028, 1_000_029, 4_096, 77] {
        moved_together(from, &mut faults);
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The two points placed with the ids `from` and the one after it, then moved together; what did not move the key is
/// put in `faults`.
fn moved_together(from: u64, faults: &mut Vec<String>) {
    let mut history = start();
    let mut placed = Vec::new();
    let ran = history.run::<()>(step("place"), &Plain, &mut |edit| {
        let sketch = edit.view().sketches().ids().next().expect("a sketch");
        let mut ids = IdAlloc::past(from, None);
        let first: Id<SketchPointRec> = ids.fresh();
        let second: Id<SketchPointRec> = ids.fresh();
        let mut sketches = edit.sketches();
        let held = sketches.get_mut(sketch).expect("the sketch");
        let mut points = StoreEdit::over(&mut held.points);
        points.insert(SketchPointRec::drawn(first, Point2 { x: -15.0, y: 15.0 })).expect("a point");
        points.insert(SketchPointRec::drawn(second, Point2 { x: 15.0, y: 15.0 })).expect("a point");
        placed = vec![first, second];
        Ok(())
    });
    assert!(matches!(ran.map(|r| r.committed), Ok(Committed::Step { .. })));
    for down in [1.0, 4.0, 7.5, 30.0] {
        let before = history.head().key;
        let ran = history.run::<()>(step("move"), &Plain, &mut |edit| {
            let sketch = edit.view().sketches().ids().next().expect("a sketch");
            let mut sketches = edit.sketches();
            let held = sketches.get_mut(sketch).expect("the sketch");
            let mut points = StoreEdit::over(&mut held.points);
            for id in &placed {
                let point = points.get_mut(*id).expect("the point");
                point.at.y -= down;
            }
            Ok(())
        });
        match ran.map(|r| r.committed) {
            Ok(Committed::Step { state, .. }) if state.key != before => {}
            other => faults.push(format!("ids from {from}, moved {down} mm down: {other:?}")),
        }
    }
}

/// The key of a document whose section `machining` holds the main bytes `()` and the side file `part.brep` of `bytes`.
fn key_with_side(bytes: &[u8]) -> DocKey {
    let mut history = start();
    let side = qymcad_doc::SidePut {
        name: qymcad_doc::SideName::new("part.brep").expect("a name"),
        file: qymcad_doc::SideFile::new(std::sync::Arc::from(bytes.to_vec())),
    };
    let change =
        qymcad_doc::SectionChange { main: std::sync::Arc::from(b"()".to_vec()), put: vec![side], drop: Vec::new() };
    let ran = history.run::<()>(step("write"), &Plain, &mut |edit| {
        edit.sections().change(qymcad_value::code!("machining"), &change);
        Ok(())
    });
    assert!(ran.is_ok(), "the section is written");
    assert_eq!(history.head().key, history.head().doc.authored_key(), "the committed key is the key from scratch");
    history.head().key
}

#[test]
fn the_key_follows_the_bytes_of_a_side_file_of_a_section() {
    let shapes: [&[u8]; 4] = [b"", b"A", b"B", b"a body of many bytes"];
    let mut seen: BTreeMap<DocKey, usize> = BTreeMap::new();
    for (place, bytes) in shapes.iter().enumerate() {
        let key = key_with_side(bytes);
        assert_eq!(key, key_with_side(bytes), "the same side file gave another key");
        assert_eq!(seen.insert(key, place), None, "two side files of other bytes gave one key");
    }
}
