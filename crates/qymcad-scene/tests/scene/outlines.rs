//! THE OUTLINE OF A CLOSED CONTOUR IS FOUND BY THE WELD ITS SKETCH CLOSED IT BY: a square of 10 drawn as four lines, the
//! last coming back to (0.0002, 0) beside the corner at the origin. The sketch closes the contour by the weld of its
//! regions (`tol::SKETCH_WELD`); the scene finds its outline among the regions of the same curves, welded alike, and
//! draws its fill. Welded by the finer weld of a planar arrangement, the four lines made no region and the contour the
//! sketch called closed had no outline in the view.

use qymcad_doc::{ContourClosure, ContourRec};
use qymcad_math::Point2;
use qymcad_ops::{LineBy, Shape, Spot};
use qymcad_scene::{DocCurves, SketchCurves};

use crate::kit::Bench;

#[test]
fn a_contour_closed_across_a_gap_of_two_tenths_of_a_micron_has_its_outline_in_the_view() {
    let mut bench = Bench::new("scene-outline-gap");
    let sketch = bench.sketch();
    let corners = [
        Point2 { x: 0.0, y: 0.0 },
        Point2 { x: 10.0, y: 0.0 },
        Point2 { x: 10.0, y: 10.0 },
        Point2 { x: 0.0, y: 10.0 },
        Point2 { x: 0.0002, y: 0.0 },
    ];
    for side in corners.windows(2) {
        let _line = bench.draw(sketch, Shape::Line(LineBy { from: Spot::At(side[0]), to: Spot::At(side[1]) }));
    }
    bench.settle();
    let held = bench.sketch_held(sketch);
    let closed: Vec<&ContourRec> = held.contours.iter().filter(|c| c.closure == ContourClosure::Closed).collect();
    assert_eq!(closed.len(), 1, "GUARD: the sketch closes the square across the gap");
    let read = bench.session.read();
    let outlines = DocCurves::new(read.derived()).outlines(&held, &closed);
    assert!(outlines.iter().all(Option::is_some), "the closed contour has no outline in the view: {outlines:?}");
}
