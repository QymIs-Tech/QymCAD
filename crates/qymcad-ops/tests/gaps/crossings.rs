//! Where trim finds two curves of a sketch crossing: by the sketch's stitch, as the released sketch found them. A line
//! passing near a circle is not crossed by it, nor a line by a shorter one lying on it.

use qymcad_curve2::{Curve, Segment2};
use qymcad_doc::{EntityRec, Id, SketchRec};
use qymcad_math::Point2;
use qymcad_ops::{CircleBy, LineBy, OpRequest, Shape, SketchOp, Spot, TrimAt};

use crate::bench::{Bench, curves};

/// A line of the sketch from `from` to `to`; its id.
fn line(bench: &mut Bench, sketch: Id<SketchRec>, ends: [Point2; 2]) -> Id<EntityRec> {
    curves(&bench.draw(sketch, Shape::Line(LineBy { from: Spot::At(ends[0]), to: Spot::At(ends[1]) })))[0]
}

/// A circle of the sketch about the origin; its id.
fn circle(bench: &mut Bench, sketch: Id<SketchRec>, radius: f64) -> Id<EntityRec> {
    let rim = Point2 { x: radius, y: 0.0 };
    curves(&bench.draw(sketch, Shape::Circle(CircleBy::Centre { centre: Spot::At(Point2::ORIGIN), rim })))[0]
}

/// The lines of the sketch, by their ends.
fn lines(bench: &Bench, sketch: Id<SketchRec>) -> Vec<Segment2> {
    bench.doc(|doc| {
        let held = doc.sketch(sketch).expect("the sketch");
        held.entities
            .iter()
            .filter_map(|e| match held.curve(e) {
                Some(Curve::Line(segment)) => Some(segment),
                Some(Curve::Round(_) | Curve::Oval(_) | Curve::Spline(_)) | None => None,
            })
            .collect()
    })
}

/// A TRIM OF A LINE PASSING 0.09 MM OFF A CIRCLE OF RADIUS 100 TAKES THE WHOLE LINE: nothing crosses it. Red before:
/// the touch distance of the circle (0.1 mm) gave a crossing at (0, 100.045), and the trim left the line from -150 to
/// it.
#[test]
fn a_trim_of_a_line_passing_near_a_circle_takes_the_whole_line() {
    let mut bench = Bench::new("trim-near-circle");
    let sketch = bench.sketch();
    let _round = circle(&mut bench, sketch, 100.0);
    let near = line(&mut bench, sketch, [Point2 { x: -150.0, y: 100.09 }, Point2 { x: 150.0, y: 100.09 }]);
    let _made = bench.run(&OpRequest::Sketch(SketchOp::Trim(TrimAt {
        sketch,
        entity: near,
        near: Point2 { x: 100.0, y: 100.09 },
    })));
    let left = lines(&bench, sketch);
    assert!(left.is_empty(), "the trim left {left:?}");
}

/// A TRIM OF A LONG LINE IS NOT BOUNDED BY THE ENDS OF A SHORTER LINE LYING ON IT: the line of 100 along X with a line
/// from 40 to 60 on it and an upright across it at x = 80, trimmed near x = 10, loses its piece up to the upright. Red
/// before: the ends of the short line bounded the trim, and the piece up to x = 40 went.
#[test]
fn a_trim_of_a_long_line_passes_a_shorter_line_lying_on_it() {
    let mut bench = Bench::new("trim-collinear");
    let sketch = bench.sketch();
    let long = line(&mut bench, sketch, [Point2 { x: 0.0, y: 0.0 }, Point2 { x: 100.0, y: 0.0 }]);
    let _short = line(&mut bench, sketch, [Point2 { x: 40.0, y: 0.0 }, Point2 { x: 60.0, y: 0.0 }]);
    let _upright = line(&mut bench, sketch, [Point2 { x: 80.0, y: -10.0 }, Point2 { x: 80.0, y: 10.0 }]);
    let _made = bench.run(&OpRequest::Sketch(SketchOp::Trim(TrimAt {
        sketch,
        entity: long,
        near: Point2 { x: 10.0, y: 0.0 },
    })));
    let along: Vec<Segment2> = lines(&bench, sketch).into_iter().filter(|s| s.from.y == 0.0 && s.to.y == 0.0).collect();
    let starts_at = |x: f64| along.iter().any(|s| (s.from.x.min(s.to.x) - x).abs() < 1e-6);
    assert!(
        along.len() == 2 && starts_at(40.0) && starts_at(80.0) && !starts_at(0.0),
        "the lines along X after the trim: {along:?}"
    );
}
