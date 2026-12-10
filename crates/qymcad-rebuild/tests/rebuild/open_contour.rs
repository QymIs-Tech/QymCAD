//! A contour a line moved off its neighbour's end opens is left out of the extrusion that took it: the extrusion builds
//! from the contours its sketch still closes, as it does from a contour whose curves were deleted.

use qymcad_doc::{Combine, Extent, Value};
use qymcad_math::{Point2, Vec2};
use qymcad_ops::{DragPoints, LineBy, OpRequest, Shape, SketchOp, Spot};
use qymcad_rebuild::NodeOutcome;

use crate::bench::{Bench, Rect, points};

/// A CONTOUR OPENED BY A LINE MOVED IS LEFT OUT OF THE EXTRUSION THAT TOOK IT: a square 5 x 5 drawn as a rectangle
/// and a square 5 x 5 beside it drawn as four lines, each of its own ends, extruded 3 together (150 mm^3); the end of
/// the last line of the second square dragged off its corner, clear of the first side: the extrusion is still built,
/// of the first square alone, 75 mm^3. Reported behaviour: after the sketch changed and a contour opened, the
/// extrusion said its contours did not close and nothing was built.
#[test]
fn a_contour_opened_by_a_line_moved_is_left_out_of_the_extrusion_that_took_it() {
    let mut bench = Bench::new("open-contour-by-a-moved-line");
    let sketch = bench.sketch();
    bench.rect(sketch, Rect { centre: Point2 { x: 2.5, y: 2.5 }, half: Vec2 { x: 2.5, y: 2.5 } });
    let corners = [
        Point2 { x: 10.0, y: 0.0 },
        Point2 { x: 15.0, y: 0.0 },
        Point2 { x: 15.0, y: 5.0 },
        Point2 { x: 10.0, y: 5.0 },
    ];
    let mut last_end = None;
    for at in 0..corners.len() {
        let from = corners[at];
        let to = corners[(at + 1) % corners.len()];
        let made = bench.draw(sketch, Shape::Line(LineBy { from: Spot::At(from), to: Spot::At(to) }));
        last_end = points(&made).last().copied();
    }
    let prism = bench.prism(sketch, Extent::Length { value: Value::literal(3.0) }, Combine::NewBody);
    bench.settle();
    let part = bench.part();
    let both = bench.part_volume(part);
    assert!((both - 150.0).abs() < 1e-6, "GUARD: both squares extruded hold 150, not {both}");
    let end = last_end.expect("GUARD: the last line has ends");
    // off the line of the first side too: dragged straight down the last line still crosses the corner and closes
    let drag = DragPoints { sketch, grip: vec![end], to: Point2 { x: 7.0, y: -3.0 } };
    let _dragged = bench.run(&OpRequest::Sketch(SketchOp::DragPoints(drag)));
    bench.settle();
    let state = bench.state(prism);
    let one = bench.part_volume(part);
    assert!(
        state == Some(NodeOutcome::Built) && (one - 75.0).abs() < 1e-6,
        "the extrusion {state:?}, {one} mm^3, not built of the first square's 75"
    );
}
