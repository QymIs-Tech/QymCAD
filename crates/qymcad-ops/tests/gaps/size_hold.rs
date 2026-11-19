//! A rectangle changes its size from where it was drawn, held there only where the sketch's own constraints hold with
//! it to the precision a solve reaches: a hold that leaves a constraint short is let go.

use qymcad_doc::{ConstraintKind, EntityKind, FigureShape, LinePoints};
use qymcad_math::Point2;
use qymcad_ops::{AddConstraint, HeldTie, LineBy, OpRequest, RectBy, Shape, SketchOp, Spot};

use crate::bench::{Bench, at, curves};

/// A rectangle drawn from its corner at the origin, and a line held 0.0009 mm above its bottom side by its two ends
/// pinned; the bottom side then made collinear with the line. Held at its corner, the side stays 0.0009 short, which
/// the verdict of a solve passes; let go, the rectangle moves up onto the line.
#[test]
fn a_hold_that_leaves_a_constraint_short_is_let_go() {
    let mut bench = Bench::new("size-hold");
    let sketch = bench.sketch();
    let p = |x, y| Point2 { x, y };
    let _rect =
        bench.draw(sketch, Shape::Rect(RectBy::Corners { first: Spot::At(p(0.0, 0.0)), opposite: p(40.0, 20.0) }));
    let bottom = bench.doc(|doc| {
        let held = doc.sketch(sketch).expect("the sketch");
        let FigureShape::Rectangle(frame) = &held.figures.iter().next().expect("the rectangle").shape else {
            panic!("a rectangle was drawn")
        };
        [frame.sides.first, frame.sides.second, frame.sides.third, frame.sides.fourth]
            .into_iter()
            .find_map(|side| {
                let Some(EntityKind::Line(line)) = held.entities.get(side).map(|e| &e.kind) else { return None };
                let low = |end| held.points.get(end).is_some_and(|q| q.at.y.abs() < 1e-12);
                (low(line.start) && low(line.end)).then_some(*line)
            })
            .expect("the bottom side")
    });
    let made =
        bench.draw(sketch, Shape::Line(LineBy { from: Spot::At(p(-20.0, 0.0009)), to: Spot::At(p(-10.0, 0.0009)) }));
    let EntityKind::Line(line) = bench.doc(|doc| {
        doc.sketch(sketch).and_then(|s| s.entities.get(curves(&made)[0])).map(|e| e.kind.clone()).expect("the line")
    }) else {
        panic!("a line was drawn")
    };
    for point in [line.start, line.end] {
        let _pinned = bench.run(&OpRequest::Sketch(SketchOp::Constrain(AddConstraint {
            sketch,
            kind: ConstraintKind::Fixed { point },
            if_held: HeldTie::Refused,
        })));
    }
    let _collinear = bench.run(&OpRequest::Sketch(SketchOp::Constrain(AddConstraint {
        sketch,
        kind: ConstraintKind::Collinear { first: bottom, second: LinePoints { start: line.start, end: line.end } },
        if_held: HeldTie::Refused,
    })));
    for end in [bottom.start, bottom.end] {
        let y = at(&bench, sketch, end).y;
        assert!((y - 0.0009).abs() <= 1e-9, "an end of the bottom side stands at y = {y}, the line at 0.0009");
    }
}
