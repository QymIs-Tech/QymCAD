//! The nesting of the contours of a sketch of many pieces, each standing inside another: a grid of frames, each with an
//! island inside that touches nothing. Every island's contour names its own frame's contour as its parent, after the
//! grid is laid and after every frame of a drag of one island, and a frame of that drag costs a time in proportion to
//! the pieces, not to their square.

use std::time::{Duration, Instant};

use qymcad_doc::{ContourRec, Id, SketchRec};
use qymcad_math::Point2;
use qymcad_ops::{
    DragPoints, LinearLayout, OpRequest, PatternLayout, PatternRowBy, RectBy, Shape, SketchOp, SketchPattern, Spot,
};
use qymcad_session::{GestureStep, OpOutcome};

use crate::bench::{Bench, at, curves, points};

/// Frames along each side of the grid.
const SIDE: u32 = 32;

/// The pitch of the grid, mm.
const PITCH: f64 = 20.0;

/// The longest a frame of the drag may take, held in the tier of time of a release build
/// ([`qymcad_math::work::measures_time`]). Measured on that build with the grid of 32 x 32
/// (4 096 lines, 2 048 regions): 2.6 s a frame; 15.5 s while every region was asked about every other's holes and every
/// rectangle about every constraint.
const FRAME: Duration = Duration::from_secs(8);

/// A square of `side` from its corner `at`.
#[derive(Clone, Copy)]
struct Square {
    at: Point2,
    side: f64,
}

fn square(square: &Square) -> Shape {
    let Square { at, side } = *square;
    Shape::Rect(RectBy::Corners { first: Spot::At(at), opposite: Point2 { x: at.x + side, y: at.y + side } })
}

/// For each contour, whether it is an island (the smaller of the two kinds) and the contour it names as its parent.
struct Nest {
    islands: u32,
    islands_in_frames: u32,
}

fn nest(bench: &Bench, sketch: Id<SketchRec>) -> Nest {
    bench.doc(|doc| {
        let sketch = doc.sketch(sketch).expect("the sketch");
        let frames: Vec<Id<ContourRec>> =
            sketch.contours.iter().filter(|c| c.parent.is_none() && c.boundary.len() == 4).map(|c| c.id).collect();
        let islands: Vec<&ContourRec> = sketch.contours.iter().filter(|c| c.parent.is_some()).collect();
        Nest {
            islands: u32::try_from(islands.len()).unwrap_or(u32::MAX),
            islands_in_frames: u32::try_from(
                islands.iter().filter(|c| c.parent.is_some_and(|p| frames.contains(&p))).count(),
            )
            .unwrap_or(u32::MAX),
        }
    })
}

#[test]
fn every_island_of_a_grid_names_its_frame_through_a_drag_whose_frames_cost_in_proportion() {
    let mut bench = Bench::new("nesting");
    let sketch = bench.sketch();
    let frame = bench.draw(sketch, square(&Square { at: Point2 { x: 0.0, y: 0.0 }, side: 10.0 }));
    let island = bench.draw(sketch, square(&Square { at: Point2 { x: 3.0, y: 3.0 }, side: 4.0 }));
    let mut source = curves(&frame);
    source.extend(curves(&island));
    let row = |from: qymcad_doc::RowFrom| PatternRowBy {
        count: qymcad_doc::ValueInput::Literal(f64::from(SIDE)),
        spacing: qymcad_doc::ValueInput::Literal(PITCH),
        direction: qymcad_ops::RowDirectionBy {
            from,
            angle: qymcad_doc::ValueInput::Literal(0.0),
            way: qymcad_doc::RowWay::Along,
        },
    };
    let layout = LinearLayout { first: row(qymcad_doc::RowFrom::AxisX), second: Some(row(qymcad_doc::RowFrom::AxisY)) };
    let _made = bench.run(&OpRequest::Sketch(SketchOp::Pattern(SketchPattern {
        sketch,
        pattern: None,
        source,
        points: Vec::new(),
        layout: PatternLayout::Linear(Box::new(layout)),
    })));
    let pieces = SIDE * SIDE;
    let laid = nest(&bench, sketch);
    assert_eq!(laid.islands, pieces, "every island is inside a frame");
    assert_eq!(laid.islands_in_frames, pieces, "every island names its frame");
    // the drag of a corner of the first island, 0.05 mm a frame, as a hand drags it
    let corner = points(&island).first().copied().expect("a corner of the island");
    let from = at(&bench, sketch, corner);
    let mut slowest = Duration::ZERO;
    for k in 1..=5u32 {
        let d = 0.05 * f64::from(k);
        let request = OpRequest::Sketch(SketchOp::DragPoints(DragPoints {
            sketch,
            grip: vec![corner],
            to: Point2 { x: from.x + d, y: from.y + d },
        }));
        let step = if k == 1 { GestureStep::Begin(request) } else { GestureStep::Update(request) };
        let began = Instant::now();
        let outcome = bench.session.gesture(step);
        slowest = slowest.max(began.elapsed());
        assert!(matches!(outcome, OpOutcome::Pending), "frame {k}: {outcome:?}");
        let dragged = nest(&bench, sketch);
        assert_eq!(dragged.islands_in_frames, pieces, "frame {k}: every island names its frame");
    }
    assert!(matches!(bench.session.gesture(GestureStep::Finish), OpOutcome::Done { .. }));
    assert!(
        !qymcad_math::work::measures_time() || slowest <= FRAME,
        "the slowest frame of the drag took {slowest:?}, more than {FRAME:?}"
    );
}
