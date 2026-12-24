//! A CURVE OF A SKETCH IS LAID ONCE, however many readers ask for the curves of the sketch, and again as soon as its
//! record, a point of it or the curve laid over it changes.

use std::collections::BTreeMap;
use std::sync::Arc;

use qymcad_curve2::{Curve, Segment2};
use qymcad_doc::{EntityKind, EntityUse, LaidCurves, RememberedRegions, SketchRec, StoreEdit};
use qymcad_math::Point2;
use qymcad_math::work::{WorkKind, counted};

use super::crossed;

/// The curves of `sketch` read through `laid`, and how many of them were built.
fn read(sketch: &SketchRec, laid: LaidCurves<'_>) -> Read {
    let done = counted(|| sketch.geometry_curves(laid));
    Read { said: format!("{:?}", done.answer), built: done.work.of(WorkKind::CurveRead) }
}

/// Curves read and how many of them were built.
struct Read {
    said: String,
    built: u64,
}

/// THE LIST OF THE CURVES OF A SKETCH ASKED AGAIN, or of a copy of it, is the very list, and another after an edit: the
/// frames of a drag, the scene and the sheet read it several times each, and copied each time 3 236 curves.
#[test]
fn the_curves_of_a_sketch_that_stands_are_one_list() {
    let made = crossed();
    let sketch = made.sketch.clone();
    let first = sketch.geometry_curves(LaidCurves::Nothing);
    assert!(first.len() > 1, "GUARD: {} curves", first.len());
    assert!(Arc::ptr_eq(&first, &sketch.geometry_curves(LaidCurves::Nothing)), "asked again");
    assert!(Arc::ptr_eq(&first, &sketch.clone().geometry_curves(LaidCurves::Nothing)), "asked of a copy");
    let mut gone = sketch.clone();
    drop(StoreEdit::over(&mut gone.entities).remove(made.cut));
    let after = gone.geometry_curves(LaidCurves::Nothing);
    assert_eq!(after.len() + 1, first.len(), "a curve taken out");
    assert_eq!(sketch.geometry_curves(LaidCurves::Nothing), first, "the first asked again");
}

/// One change of the drawing and how many curves are built after it.
struct Row<'a> {
    what: &'static str,
    sketch: &'a SketchRec,
    laid: LaidCurves<'a>,
    built: u64,
}

/// A CURVE STANDS WHILE NOTHING IT IS LAID FROM CHANGED: asked again of the sketch or a copy of it none is built; a point
/// moved, a curve taken out, turned into a construction aid or laid over builds what it changed alone, and every answer
/// is that of a sketch remembering nothing.
#[test]
fn a_curve_of_a_sketch_is_laid_again_only_when_what_it_is_laid_from_changes() {
    let made = crossed();
    let sketch = made.sketch.clone();
    assert!(read(&sketch, LaidCurves::Nothing).built > 1, "GUARD: work is counted");
    let EntityKind::Line(cut) = sketch.entities.get(made.cut).expect("the cut").kind else {
        panic!("the cut is a line")
    };
    let mut moved = sketch.clone();
    if let Some(end) = StoreEdit::over(&mut moved.points).get_mut(cut.end) {
        end.at = Point2 { x: 12.0, y: 3.0 };
    }
    let mut aside = moved.clone();
    if let Some(line) = StoreEdit::over(&mut aside.entities).get_mut(made.cut) {
        line.usage = EntityUse::Construction;
    }
    let mut gone = aside.clone();
    drop(StoreEdit::over(&mut gone.entities).remove(made.cut));
    let line = Segment2 { from: Point2 { x: 2.0, y: -1.0 }, to: Point2 { x: 2.0, y: 11.0 } };
    let laid = BTreeMap::from([(made.apart, Curve::Line(line))]);
    let rows = [
        Row { what: "again", sketch: &sketch, laid: LaidCurves::Nothing, built: 0 },
        Row { what: "a point moved", sketch: &moved, laid: LaidCurves::Nothing, built: 1 },
        Row { what: "a construction aid", sketch: &aside, laid: LaidCurves::Nothing, built: 0 },
        Row { what: "taken out", sketch: &gone, laid: LaidCurves::Nothing, built: 0 },
        Row { what: "back to the first", sketch: &sketch, laid: LaidCurves::Nothing, built: 1 },
        Row { what: "one laid over", sketch: &sketch, laid: LaidCurves::Over(&laid), built: 1 },
        Row { what: "the one laid over still", sketch: &sketch, laid: LaidCurves::Over(&laid), built: 0 },
        Row { what: "none laid over", sketch: &sketch, laid: LaidCurves::Nothing, built: 1 },
    ];
    let mut faults = Vec::new();
    for Row { what, sketch, laid, built } in rows {
        let got = read(sketch, laid);
        let mut fresh = sketch.clone();
        fresh.remembered = RememberedRegions::default();
        if got.said != read(&fresh, laid).said {
            faults.push(format!("{what}: other curves than laid from nothing"));
        }
        if got.built != built {
            faults.push(format!("{what}: {} built, {built} changed", got.built));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
