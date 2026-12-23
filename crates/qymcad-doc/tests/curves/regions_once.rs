//! THE REGIONS OF A SKETCH ARE WORKED OUT ONCE, however many readers ask for them, and again as soon as a curve of it
//! changes.

use std::collections::BTreeMap;

use qymcad_curve2::arrange::{Pieces, regions_laid};
use qymcad_curve2::{Curve, Segment2};
use qymcad_doc::{EntityKind, LaidCurves, SketchRec, StoreEdit};
use qymcad_math::work::{WorkKind, counted};
use qymcad_math::{Point2, tol};

use super::crossed;

/// A drawing asked for its regions.
struct Row<'a> {
    what: &'static str,
    sketch: &'a SketchRec,
    laid: LaidCurves<'a>,
    pieces: Pieces,
}

/// The curves arranged while `ask` runs.
fn arranged_by(ask: impl FnOnce()) -> u64 {
    counted(ask).work.of(WorkKind::CurveArranged)
}

/// THE REGIONS OF A SKETCH ARE WORKED OUT ONCE: asked again by any reader - as they are, by an outline of a contour, of
/// a copy of the sketch - nothing is arranged; a point moved, a curve laid over and pieces of another kind are each
/// answered as an arrangement made from nothing answers them, and the sketch as it stood is remembered still.
#[test]
fn the_regions_of_a_sketch_are_worked_out_once_until_a_curve_of_it_changes() {
    let made = crossed();
    let sketch = made.sketch.clone();
    let fresh = |sketch: &SketchRec, laid: LaidCurves<'_>, pieces: Pieces| {
        format!("{:?}", regions_laid(&sketch.geometry_curves(laid), tol::SKETCH_WELD, pieces))
    };
    let said = |sketch: &SketchRec, laid: LaidCurves<'_>, pieces: Pieces| {
        format!("{:?}", sketch.arranged(laid, pieces).regions)
    };
    assert!(arranged_by(|| drop(sketch.arranged(LaidCurves::Nothing, Pieces::Joined))) > 0, "GUARD: work is counted");
    let copy = sketch.clone();
    let again = arranged_by(|| {
        let _same = sketch.arranged(LaidCurves::Nothing, Pieces::Joined);
        let _none_laid = copy.arranged(LaidCurves::Over(&BTreeMap::new()), Pieces::Joined);
        for contour in copy.contours.iter() {
            let _outline = copy.contour_outline(contour, LaidCurves::Nothing);
        }
    });
    assert_eq!(again, 0, "the regions were worked out again");
    // a curve moved in a copy: the copy is another drawing, the sketch is as it was
    let mut moved = sketch.clone();
    let EntityKind::Line(cut) = sketch.entities.get(made.cut).expect("the cut").kind else {
        panic!("the cut is a line")
    };
    if let Some(end) = StoreEdit::over(&mut moved.points).get_mut(cut.end) {
        end.at = Point2 { x: 12.0, y: 3.0 };
    }
    let mut laid = BTreeMap::new();
    let line = Segment2 { from: Point2 { x: 2.0, y: -1.0 }, to: Point2 { x: 2.0, y: 11.0 } };
    laid.insert(made.apart, Curve::Line(line));
    let mut seen = std::collections::BTreeSet::new();
    let row = |what, sketch, laid, pieces| Row { what, sketch, laid, pieces };
    let rows = [
        row("as drawn", &sketch, LaidCurves::Nothing, Pieces::Joined),
        row("a point moved", &moved, LaidCurves::Nothing, Pieces::Joined),
        row("a curve laid over", &sketch, LaidCurves::Over(&laid), Pieces::Joined),
        row("in pieces", &sketch, LaidCurves::Nothing, Pieces::AtMeetings),
        row("as drawn, after the others", &sketch, LaidCurves::Nothing, Pieces::Joined),
    ];
    for Row { what, sketch: drawing, laid, pieces } in rows {
        let answer = said(drawing, laid, pieces);
        assert_eq!(answer, fresh(drawing, laid, pieces), "{what}");
        let _new = seen.insert(answer);
    }
    assert!(seen.len() >= 3, "GUARD: the drawings asked have regions of their own: {}", seen.len());
    assert_eq!(arranged_by(|| drop(sketch.arranged(LaidCurves::Nothing, Pieces::Joined))), 0, "still remembered");
}
