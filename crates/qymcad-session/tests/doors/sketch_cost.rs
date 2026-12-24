//! A RECTANGLE DRAWN IN A BIG SKETCH COSTS ABOUT WHAT IT COSTS IN A SMALL ONE: the step of one more rectangle - the
//! edit, the solve of the sketch, the rebuild it asks for - in a sketch of 400 rectangles does no more than ten times
//! the work of the same step in a sketch of 4, a hundred times smaller, of every kind counted
//! ([`qymcad_math::work`]). The released program held a typed width on a sketch of 2500 rectangles to the cost of one
//! rectangle; work growing with the sketch would be a hundred times. The check reads the same on any machine. A frame
//! of a line led by its end across a drawing works what the line meets.

use qymcad_curve2::{Curve, Segment2};
use qymcad_doc::EntityUse;
use qymcad_math::work::{WorkDone, WorkKind};
use qymcad_math::{Length, Point2, Vec2};
use qymcad_ops::{DragPoints, DrawShape, LineBy, OpRequest, Shape, SketchOp, Spot, Ties};
use qymcad_session::{GestureStep, OpOutcome};

use crate::bench::{Among, Bench, Rect, work_of};

/// How many times the work of the step in the big sketch may be the work of the step in the small.
const AT_MOST: u64 = 10;

/// How many rectangles are drawn after the sketch is laid; the work of the last is kept.
const TRIES: u32 = 3;

/// The work of the last of [`TRIES`] rectangles drawn into a sketch already holding `held` rectangles.
fn one_more(held: u32) -> WorkDone {
    let mut bench = Bench::new(&format!("sketch-cost-{held}"));
    let sketch = bench.sketch();
    let at = |k: u32| Point2 { x: 12.0 * f64::from(k % 40), y: 12.0 * f64::from(k / 40) };
    let half = Vec2 { x: 4.0, y: 3.0 };
    for k in 0..held {
        bench.rect(sketch, Rect { centre: at(k), half });
    }
    bench.settle();
    let mut last = WorkDone::default();
    for k in 0..TRIES {
        last = work_of(|| {
            bench.rect(sketch, Rect { centre: at(held + k), half });
            bench.settle();
        });
    }
    last
}

#[test]
fn a_rectangle_drawn_in_a_big_sketch_costs_about_what_it_costs_in_a_small_one() {
    let few = one_more(4);
    let many = one_more(400);
    let grown = Among { many, few }.grown(AT_MOST);
    assert!(grown.is_empty(), "a rectangle in a sketch of 400 against a sketch of 4: {}", grown.join("; "));
}

/// How many rectangles stand in a row of the drawing a line is led across, and how many rows there are.
const SIDE: u32 = 16;
/// The gap between the middles of two neighbouring rectangles, mm.
const STEP: f64 = 12.0;

/// EVERY FRAME OF A LINE LED BY ITS END ACROSS A DRAWING WORKS WHAT THE LINE MEETS, the first one too: its box covers
/// the 256 rectangles of the drawing, and a frame cuts the line and the rectangles it ran over before and runs over
/// now, and tries no more pairs of boxes than the drawing has curves. Reported behaviour: a line dragged by its end
/// over an imported drawing of 3 236 curves took over 60 ms a frame, every curve of the drawing told, tried and cut.
#[test]
fn a_frame_of_a_line_led_across_a_drawing_works_what_the_line_meets() {
    let mut bench = Bench::new("line-led-across");
    let sketch = bench.sketch();
    let middles: Vec<Point2> =
        (0..SIDE * SIDE).map(|k| Point2 { x: STEP * f64::from(k % SIDE), y: STEP * f64::from(k / SIDE) }).collect();
    for centre in &middles {
        bench.rect(sketch, Rect { centre: *centre, half: Vec2 { x: 4.0, y: 3.0 } });
    }
    let from = Point2 { x: -9.0, y: -8.0 };
    let far = STEP * f64::from(SIDE);
    let line = Shape::Line(LineBy { from: Spot::At(from), to: Spot::At(Point2 { x: far, y: far }) });
    let was = bench.sketch_held(sketch);
    let drawn = bench.outcome(&OpRequest::Sketch(SketchOp::Draw(DrawShape {
        sketch,
        shape: line,
        usage: EntityUse::Geometry,
        ties: Ties::None,
    })));
    assert!(matches!(drawn, OpOutcome::Done { .. }), "{drawn:?}");
    bench.settle();
    let held = bench.sketch_held(sketch);
    let end = held.points.iter().filter(|p| was.points.get(p.id).is_none()).max_by(|a, b| a.at.x.total_cmp(&b.at.x));
    let end = end.expect("the end of the line").id;
    let curves = u64::try_from(held.entities.len()).expect("a count");
    let mut before = Point2 { x: far, y: far };
    for k in 1..=6_u32 {
        let to = Point2 { x: far, y: far - 7.0 * f64::from(k) };
        let request = OpRequest::Sketch(SketchOp::DragPoints(DragPoints { sketch, grip: vec![end], to }));
        let step = if k == 1 { GestureStep::Begin(request) } else { GestureStep::Update(request) };
        let work = work_of(|| {
            let framed = bench.session.gesture(step);
            assert!(!matches!(framed, OpOutcome::Refused(_)), "frame {k}: {framed:?}");
        });
        // the farthest a corner of a rectangle stands from its middle
        let over = |to: Point2, middle: Point2| {
            Curve::Line(Segment2 { from, to }).nearest_within(middle, Length::mm(5.1)).is_some()
        };
        let met = middles.iter().filter(|middle| over(before, **middle) || over(to, **middle)).count();
        let most = 1 + 4 * u64::try_from(met).expect("a count");
        let (cut, tried) = (work.of(WorkKind::CurveArranged), work.of(WorkKind::PairTried));
        assert!(cut <= most, "frame {k}: {cut} curves cut, the line and the {met} rectangles it runs over are {most}");
        assert!(tried <= curves, "frame {k}: {tried} pairs of boxes tried among {curves} curves");
        before = to;
    }
}
