//! THE LAY OF A PROJECTION BELONGS TO THE STEP WHOSE REBUILD FOUND IT, whenever that rebuild lands: a block whose side
//! is projected into a sketch made higher, and the sketch entered, the step undone and redone, a second step made or
//! the file saved before the rebuild lands. The projection stands where the side stands, no step is added, and a file
//! opened and only laid is not changed.

use qymcad_doc::{EntityUse, Id, Node, UndoOutcome};
use qymcad_session::{Dirty, FileOutcome, FileRequest, OpOutcome, SketchScopeChange, SketchScoped};

use crate::a_projection_follows_its_rebuilt_body::{Outline, of_height, outline_projected, top_of_projection};
use crate::bench::Bench;

/// What is done before the rebuild lands.
#[derive(Clone, Copy, Debug)]
enum Hasty {
    /// The block made this high.
    Height(f64),
    /// The last step undone.
    Undo,
    /// The step undone done again.
    Redo,
}

/// Does `step` through the session alone, no rebuild landed.
fn hasty(bench: &mut Bench, block: Id<Node>, step: Hasty) {
    let done = match step {
        Hasty::Height(height) => matches!(bench.session.run(&of_height(block, height)), OpOutcome::Done { .. }),
        Hasty::Undo => matches!(bench.session.undo(), UndoOutcome::Undone { .. }),
        Hasty::Redo => matches!(bench.session.redo(), UndoOutcome::Redone { .. }),
    };
    assert!(done, "{step:?}");
}

/// What is done before the rebuild lands, and how high the side stands then.
struct Row {
    steps: Vec<Hasty>,
    stands: f64,
}

#[test]
fn a_projection_stands_at_its_body_whatever_was_undone_or_redone_before_the_rebuild_landed() {
    let rows = [
        Row { steps: vec![Hasty::Height(8.0)], stands: 8.0 },
        Row { steps: vec![Hasty::Height(8.0), Hasty::Undo], stands: 5.0 },
        Row { steps: vec![Hasty::Height(8.0), Hasty::Undo, Hasty::Redo], stands: 8.0 },
        Row { steps: vec![Hasty::Height(8.0), Hasty::Height(12.0), Hasty::Undo], stands: 8.0 },
        Row { steps: vec![Hasty::Height(8.0), Hasty::Height(12.0), Hasty::Undo, Hasty::Redo], stands: 12.0 },
    ];
    let mut faults = Vec::new();
    for Row { steps, stands } in rows {
        let Outline { mut bench, block, sketch } = outline_projected("lay-hasty", EntityUse::Geometry);
        for step in &steps {
            hasty(&mut bench, block, *step);
        }
        bench.settle();
        let top = top_of_projection(&bench, sketch);
        if top.is_none_or(|top| (top - stands).abs() > 1e-6) {
            faults.push(format!("{steps:?}: the projection stands {top:?} high, not {stands}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A SKETCH ENTERED BEFORE THE LAY LANDS AND LEFT UNTOUCHED MAKES NO STEP: one undo takes the height back.
#[test]
fn a_sketch_entered_before_its_lay_landed_and_left_untouched_makes_no_step() {
    let Outline { mut bench, block, sketch } = outline_projected("lay-entered", EntityUse::Geometry);
    hasty(&mut bench, block, Hasty::Height(8.0));
    assert_eq!(bench.session.sketch_scope(SketchScopeChange::Enter(sketch)), SketchScoped::Entered);
    bench.settle();
    let left = bench.session.sketch_scope(SketchScopeChange::Leave);
    assert!(matches!(left, SketchScoped::LeftUnchanged), "{left:?}");
    bench.undo_steps(1);
    bench.settle();
    let top = top_of_projection(&bench, sketch);
    assert!(top.is_some_and(|top| (top - 5.0).abs() < 1e-6), "undone once, the projection stands {top:?} high");
}

/// A FILE SAVED BEFORE THE LAY LANDED OPENS LAID AND CLEAN: what a rebuild writes in is no change of the person's.
#[test]
fn a_file_saved_before_its_lay_landed_opens_laid_and_clean() {
    let Outline { mut bench, block, sketch } = outline_projected("lay-saved", EntityUse::Geometry);
    hasty(&mut bench, block, Hasty::Height(8.0));
    let path = bench.folder().join("lay.qcad");
    assert!(matches!(bench.session.file(FileRequest::SaveAs(path.clone())), FileOutcome::Started(_)));
    bench.settle();
    assert_eq!(bench.session.read().dirty(), Dirty::Clean, "saved, then laid");
    let next = bench.opened_next_run(path);
    let top = top_of_projection(&next, sketch);
    assert!(top.is_some_and(|top| (top - 8.0).abs() < 1e-6), "opened, the projection stands {top:?} high");
    assert_eq!(next.session.read().dirty(), Dirty::Clean, "opened");
}

/// A STOPPED REBUILD OF THE LAY TAKES BACK NOTHING where the revision under the step was never derived: two heights
/// typed before a rebuild landed, and the rebuild after the lay stopped.
#[test]
fn a_rebuild_of_a_lay_stopped_takes_back_no_step_made_on_a_revision_never_derived() {
    let Outline { mut bench, block, sketch } = outline_projected("lay-stopped", EntityUse::Geometry);
    hasty(&mut bench, block, Hasty::Height(8.0));
    hasty(&mut bench, block, Hasty::Height(12.0));
    let laid = |bench: &Bench| top_of_projection(bench, sketch).is_some_and(|top| (top - 12.0).abs() < 1e-6);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while !laid(&bench) {
        assert!(std::time::Instant::now() < until, "the lay never landed");
        let _tick = bench.session.tick(std::time::Instant::now());
    }
    let _stopped = bench.session.stop_rebuild();
    bench.settle();
    assert!(laid(&bench), "the height typed last was taken back with its rebuild");
}
