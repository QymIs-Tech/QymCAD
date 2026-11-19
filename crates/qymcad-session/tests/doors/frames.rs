//! The frames of a drag of a sketch point on the private sample `spline_geometry_extrude`: the point the speed bench
//! drags (the middle one of the points a person can drag in the largest sketch), and every frame lands.
//! The sample cannot be given out; where it is not, the check says so and passes over.

use qymcad_doc::{Id, SketchPointRec, SketchRec};
use qymcad_math::Point2;
use qymcad_ops::{DragPoints, OpRequest, SketchOp};
use qymcad_session::{GestureStep, OpOutcome};

use crate::bench::Bench;

/// The largest sketch and the point in the middle of the points a person can drag in it, where it stands.
struct Grip {
    sketch: Id<SketchRec>,
    point: Id<SketchPointRec>,
    at: Point2,
}

fn grip(bench: &Bench) -> Grip {
    let read = bench.session.read();
    let sketch = read.doc().sketches().iter().max_by_key(|s| s.entities.len()).expect("a sketch");
    let held = qymcad_ops::held_points(sketch);
    let points: Vec<_> = sketch.points.iter().filter(|p| !held.contains(&p.id)).collect();
    let middle = points[points.len() / 2];
    Grip { sketch: sketch.id, point: middle.id, at: middle.at }
}

/// Every frame of the drag the speed bench makes lands; the release makes a step.
#[test]
fn every_frame_of_the_drag_of_a_point_laid_anew_lands() {
    let mut bench = Bench::new("frames-laid-anew");
    if !bench.sample_opened("spline_geometry_extrude.qcad") {
        println!("PASSED OVER: the private sample spline_geometry_extrude is not in this tree");
        return;
    }
    let grip = grip(&bench);
    for k in 1..=5u32 {
        let d = 0.05 * f64::from(k);
        let request = OpRequest::Sketch(SketchOp::DragPoints(DragPoints {
            sketch: grip.sketch,
            grip: vec![grip.point],
            to: Point2 { x: grip.at.x + d, y: grip.at.y + d },
        }));
        let step = if k == 1 { GestureStep::Begin(request) } else { GestureStep::Update(request) };
        let framed = bench.session.gesture(step);
        assert!(matches!(framed, OpOutcome::Pending), "frame {k}: {framed:?}");
    }
    assert!(matches!(bench.session.gesture(GestureStep::Finish), OpOutcome::Done { .. }));
}
