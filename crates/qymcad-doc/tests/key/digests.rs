//! THE DIGESTS OF THE SKETCHES CARRIED FROM REVISION TO REVISION are those summed whole, whatever was written since they
//! were caught up with: a write, an undo to an earlier copy, a redo, a sketch taken out and put back.

use qymcad_doc::{Edit, FeatureKind, History, Id, SketchDigests, SketchPointRec, SketchRec, StoreEdit, UndoOutcome};
use qymcad_math::Point2;

use super::fixture::{Plain, node, sketch, start, step};

/// One step of the walk.
enum Act {
    Write(fn(&mut Edit<'_>, Ids)),
    Undo,
    Redo,
}

/// The two sketches written in turn, and a point given to the first.
#[derive(Clone, Copy)]
struct Ids {
    first: Id<SketchRec>,
    second: Id<SketchRec>,
    point: Id<SketchPointRec>,
}

/// Moves the anchor of a sketch along X by a millimetre.
fn nudged(edit: &mut Edit<'_>, id: Id<SketchRec>) {
    let mut sketches = edit.sketches();
    let held = sketches.get_mut(id).expect("the sketch");
    let anchor = held.frame.anchor;
    StoreEdit::over(&mut held.points).get_mut(anchor).expect("its anchor").at.x += 1.0;
}

/// Does `act`, which has something to do.
fn done(history: &mut History, act: &Act, ids: Ids) {
    match act {
        Act::Write(write) => {
            let ran = history.run::<()>(step("write"), &Plain, &mut |edit| {
                write(edit, ids);
                Ok(())
            });
            ran.expect("the write commits");
        }
        Act::Undo => assert!(matches!(history.undo(), UndoOutcome::Undone { .. }), "something to undo"),
        Act::Redo => assert!(matches!(history.redo(), UndoOutcome::Redone { .. }), "something to redo"),
    }
}

#[test]
fn the_digests_carried_over_any_walk_are_those_summed_whole() {
    let mut history = start();
    let mut made = None;
    let ran = history.run::<()>(step("two sketches"), &Plain, &mut |edit| {
        let root = edit.view().root();
        let part = edit.view().components().children(root).next().expect("a part").id;
        let ids = Ids { first: sketch(edit), second: sketch(edit), point: edit.new_id() };
        node(edit, FeatureKind::Sketch(ids.first), part);
        node(edit, FeatureKind::Sketch(ids.second), part);
        made = Some(ids);
        Ok(())
    });
    ran.expect("the sketches commit");
    let ids = made.expect("two sketches");
    let walk = [
        Act::Write(|edit, ids| nudged(edit, ids.first)),
        Act::Write(|edit, ids| nudged(edit, ids.second)),
        Act::Undo,
        Act::Undo,
        Act::Redo,
        Act::Write(|edit, ids| {
            let mut sketches = edit.sketches();
            let held = sketches.get_mut(ids.first).expect("the sketch");
            let point = SketchPointRec::drawn(ids.point, Point2 { x: 5.0, y: 6.0 });
            StoreEdit::over(&mut held.points).insert(point).expect("a fresh id");
        }),
        Act::Write(|edit, ids| {
            let made = |n: &&qymcad_doc::Node| matches!(n.kind, FeatureKind::Sketch(id) if id == ids.second);
            let of_second = edit.view().timeline().nodes().iter().find(made).expect("its node").id;
            drop(edit.timeline().remove(of_second));
            drop(edit.sketches().remove(ids.second));
        }),
        Act::Write(|edit, ids| nudged(edit, ids.first)),
        Act::Undo,
        Act::Undo,
        Act::Write(|edit, ids| nudged(edit, ids.second)),
    ];
    let mut every = SketchDigests::default();
    // caught up with at every third step: the sums asked stand several revisions back
    let mut seldom = SketchDigests::default();
    let mut told = Vec::new();
    for (at, act) in walk.iter().enumerate() {
        done(&mut history, act, ids);
        let doc = history.head().doc.clone();
        for record in doc.view().sketches().iter() {
            let whole = SketchDigests::default().of(record);
            assert_eq!(every.of(record), whole, "step {at}: asked before it is caught up with");
            assert_eq!(seldom.of(record), whole, "step {at}: caught up with some steps before");
            told.push(whole.points);
        }
        every.catch_up(doc.view());
        if at % 3 == 0 {
            seldom.catch_up(doc.view());
        }
        for record in doc.view().sketches().iter() {
            assert_eq!(every.of(record), SketchDigests::default().of(record), "step {at}: caught up with");
        }
    }
    told.sort_unstable();
    told.dedup();
    assert!(told.len() >= 4, "GUARD: the walk made only {} different stores of points", told.len());
}
