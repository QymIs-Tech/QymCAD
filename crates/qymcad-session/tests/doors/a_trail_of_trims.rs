//! A TRIM LED ALONG A TRAIL ENDS AS ITS REQUEST SAYS, however its gesture ends: let go, it is the trim of the whole
//! trail; cancelled, nothing; broken into by another edit, the trail led so far; changed to another trail or another
//! request, that request alone.

use qymcad_doc::{Id, SketchRec};
use qymcad_math::Point2;
use qymcad_ops::{ItemTransform, LineBy, OpRequest, Shape, SketchOp, Spot, TransformItems, TrimPath};
use qymcad_session::{GestureStep, OpOutcome};

use crate::bench::{Bench, curves};

/// Two rails and uprights every 10 between them, and the first upright.
struct Rails {
    bench: Bench,
    sketch: Id<SketchRec>,
    first: Id<qymcad_doc::EntityRec>,
}

fn rails(name: &str) -> Rails {
    let mut bench = Bench::new(name);
    let sketch = bench.sketch();
    for y in [0.0, 20.0] {
        let (from, to) = (Point2 { x: -5.0, y }, Point2 { x: 55.0, y });
        let _rail = bench.draw(sketch, Shape::Line(LineBy { from: Spot::At(from), to: Spot::At(to) }));
    }
    let uprights: Vec<_> = (0..5_u32)
        .map(|k| {
            let x = 10.0 * f64::from(k);
            let (from, to) = (Point2 { x, y: -10.0 }, Point2 { x, y: 30.0 });
            curves(&bench.draw(sketch, Shape::Line(LineBy { from: Spot::At(from), to: Spot::At(to) })))[0]
        })
        .collect();
    Rails { bench, sketch, first: uprights[0] }
}

/// The places of a trail at the height `y`, `to` of them.
fn trail(sketch: Id<SketchRec>, y: f64, to: u32) -> OpRequest {
    let path = (0..to).map(|k| Point2 { x: 5.0f64.mul_add(f64::from(k), -4.0), y }).collect();
    OpRequest::Sketch(SketchOp::PowerTrim(TrimPath { sketch, path }))
}

/// Leads the trail at `y` a place at a time to `to` places.
fn lead(rails: &mut Rails, y: f64, to: u32) {
    let _begun = rails.bench.session.gesture(GestureStep::Begin(trail(rails.sketch, y, 1)));
    for places in 2..=to {
        let frame = rails.bench.session.gesture(GestureStep::Update(trail(rails.sketch, y, places)));
        assert!(matches!(frame, OpOutcome::Pending), "{places}: {frame:?}");
    }
}

/// Where the points of the curves stand, sorted: what two drawings are compared by.
fn drawn(rails: &Rails) -> Vec<String> {
    let held = rails.bench.sketch_held(rails.sketch);
    let place = |id| held.point_at(id).map(|at| format!("{:.6} {:.6}", at.x + 0.0, at.y + 0.0)).unwrap_or_default();
    let mut found: Vec<String> = held
        .entities
        .iter()
        .map(|curve| curve.kind.points().into_iter().map(place).collect::<Vec<_>>().join(" - "))
        .collect();
    found.sort();
    found
}

/// The drawing after `requests` run one after another, each at once.
fn at_once(name: &str, requests: impl Fn(&Rails) -> Vec<OpRequest>) -> Vec<String> {
    let mut rails = rails(name);
    for request in requests(&rails) {
        let _done = rails.bench.run(&request);
    }
    drawn(&rails)
}

#[test]
fn a_trail_of_trims_ends_as_its_last_request_says_however_its_gesture_ends() {
    let mut faults = Vec::new();
    let mut held = |name: &str, found: Vec<String>, wanted: Vec<String>| {
        if found != wanted {
            faults.push(format!("{name}: {found:#?}, not {wanted:#?}"));
        }
    };

    let mut let_go = rails("trail-let-go");
    lead(&mut let_go, 10.0, 8);
    let done = let_go.bench.session.gesture(GestureStep::Finish);
    assert!(matches!(done, OpOutcome::Done { .. }), "{done:?}");
    held("let go", drawn(&let_go), at_once("trail-whole", |rails| vec![trail(rails.sketch, 10.0, 8)]));
    let_go.bench.undo_steps(1);
    held("undone once", drawn(&let_go), at_once("trail-none", |_| Vec::new()));

    let mut cancelled = rails("trail-cancelled");
    lead(&mut cancelled, 10.0, 8);
    let _dropped = cancelled.bench.session.gesture(GestureStep::Cancel);
    held("cancelled", drawn(&cancelled), at_once("trail-none", |_| Vec::new()));

    let mut broken = rails("trail-broken");
    lead(&mut broken, 10.0, 6);
    let line = |sketch| {
        let (from, to) = (Point2 { x: 0.0, y: 50.0 }, Point2 { x: 9.0, y: 50.0 });
        let shape = Shape::Line(LineBy { from: Spot::At(from), to: Spot::At(to) });
        OpRequest::Sketch(SketchOp::Draw(qymcad_ops::DrawShape {
            sketch,
            shape,
            usage: qymcad_doc::EntityUse::Geometry,
            ties: qymcad_ops::Ties::None,
        }))
    };
    let _drawn = broken.bench.run(&line(broken.sketch));
    let wanted = at_once("trail-then-line", |rails| vec![trail(rails.sketch, 10.0, 6), line(rails.sketch)]);
    held("broken into", drawn(&broken), wanted);

    let mut elsewhere = rails("trail-elsewhere");
    lead(&mut elsewhere, 10.0, 6);
    let _other = elsewhere.bench.session.gesture(GestureStep::Update(trail(elsewhere.sketch, 25.0, 6)));
    let _done = elsewhere.bench.session.gesture(GestureStep::Finish);
    held("another trail", drawn(&elsewhere), at_once("trail-high", |rails| vec![trail(rails.sketch, 25.0, 6)]));

    let moved = |rails: &Rails| {
        OpRequest::Sketch(SketchOp::Transform(TransformItems {
            sketch: rails.sketch,
            entities: vec![rails.first],
            texts: Vec::new(),
            points: Vec::new(),
            how: ItemTransform::Move { by: qymcad_math::Vec2 { x: 0.0, y: 3.0 } },
        }))
    };
    let mut changed = rails("trail-changed");
    lead(&mut changed, 10.0, 6);
    let request = moved(&changed);
    let _other = changed.bench.session.gesture(GestureStep::Update(request));
    let _done = changed.bench.session.gesture(GestureStep::Finish);
    held("another request", drawn(&changed), at_once("trail-move", |rails| vec![moved(rails)]));
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
