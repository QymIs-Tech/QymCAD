//! What the one drag of sketch points lays around the solver's soft pull of the point the pointer leads: a shape
//! dragged by its centre goes with it whole - an arc, and a rectangle drawn either way, frame by frame through the
//! gesture - the other points gripped go by as much and stay there, and a rectangle drawn by its corners grows from the
//! corner across from a corner dragged alone; a node of a closed spline dragged lays its region where the spline is
//! at every frame, the region the finish lays. Each check is red with its part of
//! the drag taken out.

use qymcad_doc::{EntityKind, FigureShape, Id, LaidCurves, RectFrame, SketchPointRec, SketchRec, SplineEnds, Turning};
use qymcad_math::{Point2, Vec2};
use qymcad_ops::{ArcBy, DragPoints, OpRequest, PlacePoints, PointPlace, RectBy, Shape, SketchOp, SplineBy, Spot};
use qymcad_session::GestureStep;

use crate::bench::{Bench, at, curves, points};

/// How far a point may stand off where it must be.
const NEAR: f64 = 1e-6;

/// A rectangle drawn in a sketch of its own: the sketch and the rectangle's frame.
struct Drawn {
    sketch: Id<SketchRec>,
    frame: RectFrame,
}

/// The rectangle from (0, 0) to (20, 10) drawn by its corners.
fn by_corners() -> RectBy {
    RectBy::Corners { first: Spot::At(Point2 { x: 0.0, y: 0.0 }), opposite: Point2 { x: 20.0, y: 10.0 } }
}

/// The same rectangle drawn from its centre.
fn from_centre() -> RectBy {
    RectBy::Centre { centre: Spot::At(Point2 { x: 10.0, y: 5.0 }), corner: Point2 { x: 20.0, y: 10.0 } }
}

/// The rectangle `by` drawn in a sketch of its own.
fn rectangle(bench: &mut Bench, by: RectBy) -> Drawn {
    let sketch = bench.sketch();
    let _made = bench.draw(sketch, Shape::Rect(by));
    let frame = bench.doc(|doc| {
        doc.sketch(sketch)
            .expect("the sketch")
            .figures
            .iter()
            .find_map(|f| if let FigureShape::Rectangle(frame) = &f.shape { Some(*frame) } else { None })
            .expect("a rectangle")
    });
    Drawn { sketch, frame }
}

/// The corners of a rectangle in their order round it.
fn corners(frame: &RectFrame) -> [Id<SketchPointRec>; 4] {
    let c = frame.corners;
    [c.first, c.second, c.third, c.fourth]
}

/// The corner of a rectangle standing at `place`.
fn corner_at(bench: &Bench, sketch: Id<SketchRec>, frame: &RectFrame, place: Point2) -> Id<SketchPointRec> {
    corners(frame).into_iter().find(|c| at(bench, sketch, *c).distance(place) < NEAR).expect("a corner there")
}

fn dragged(bench: &mut Bench, sketch: Id<SketchRec>, grip: Vec<Id<SketchPointRec>>, to: Point2) {
    let _moved = bench.run(&OpRequest::Sketch(SketchOp::DragPoints(DragPoints { sketch, grip, to })));
}

/// An arc about (0, 0) from (10, 0) to (0, 10) dragged by its centre to (5, 3): its ends go by as much, the arc keeps
/// its radius. Left where they stood, the ends held the centre back and the arc changed its radius.
#[test]
fn an_arc_dragged_by_its_centre_goes_with_it_whole() {
    let mut bench = Bench::new("drag-centre");
    let sketch = bench.sketch();
    let p = |x, y| Point2 { x, y };
    let made = bench.draw(
        sketch,
        Shape::Arc(ArcBy::Centre {
            centre: Spot::At(p(0.0, 0.0)),
            start: Spot::At(p(10.0, 0.0)),
            end: p(0.0, 10.0),
            turning: Turning::CounterClockwise,
        }),
    );
    let arc = curves(&made)[0];
    let ends = bench.doc(|doc| match doc.sketch(sketch).and_then(|s| s.entities.get(arc)).map(|e| e.kind.clone()) {
        Some(EntityKind::Arc(ends)) => ends,
        other => panic!("an arc: {other:?}"),
    });
    let by = Vec2 { x: 5.0, y: 3.0 };
    let was = [at(&bench, sketch, ends.start), at(&bench, sketch, ends.end)];
    dragged(&mut bench, sketch, vec![ends.centre], p(5.0, 3.0));
    let now = [at(&bench, sketch, ends.start), at(&bench, sketch, ends.end)];
    let off: Vec<f64> = now.iter().zip(&was).map(|(n, w)| n.distance(*w + by)).collect();
    assert!(off.iter().all(|d| *d < NEAR), "the ends off where the drag of the centre takes them: {off:?}");
}

/// A way a rectangle is drawn.
struct Way {
    name: &'static str,
    by: RectBy,
}

/// A RECTANGLE DRAGGED BY ITS CENTRE GOES WITH IT AS A WHOLE, drawn by its corners and from its centre: its centre led
/// by (12, 6) in ten frames of one gesture, as the window drags, moves every corner by (12, 6). Reported behaviour: a
/// rectangle could not be dragged by its centre.
#[test]
fn a_rectangle_dragged_by_its_centre_goes_with_it_whole_either_way_it_was_drawn() {
    let mut faults = Vec::new();
    let drawn_ways =
        [Way { name: "by its corners", by: by_corners() }, Way { name: "from its centre", by: from_centre() }];
    for way in drawn_ways {
        let mut bench = Bench::new("drag-rectangle-centre");
        let Drawn { sketch, frame } = rectangle(&mut bench, way.by);
        let was: Vec<Point2> = corners(&frame).iter().map(|c| at(&bench, sketch, *c)).collect();
        let middle = at(&bench, sketch, frame.centre);
        let by = Vec2 { x: 12.0, y: 6.0 };
        for step in 1..=10_u32 {
            let t = f64::from(step) / 10.0;
            let to = middle + by * t;
            let drag = OpRequest::Sketch(SketchOp::DragPoints(DragPoints { sketch, grip: vec![frame.centre], to }));
            let gesture = if step == 1 { GestureStep::Begin(drag) } else { GestureStep::Update(drag) };
            let _framed = bench.session.gesture(gesture);
        }
        let _done = bench.session.gesture(GestureStep::Finish);
        let now: Vec<Point2> = corners(&frame).iter().map(|c| at(&bench, sketch, *c)).collect();
        let off = now.iter().zip(&was).map(|(n, w)| n.distance(*w + by)).fold(0.0, f64::max);
        if off > NEAR {
            faults.push(format!("drawn {}: a corner stands {off:.2e} off where the centre took it", way.name));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// The corner at (20, 10) dragged alone to (26, 14): the corner across from it, at (0, 0), stays; the rectangle grows
/// to 26 by 14.
#[test]
fn a_corner_dragged_alone_grows_the_rectangle_from_the_corner_across() {
    let mut bench = Bench::new("drag-corner");
    let Drawn { sketch, frame } = rectangle(&mut bench, by_corners());
    let far = corner_at(&bench, sketch, &frame, Point2 { x: 20.0, y: 10.0 });
    let across = corner_at(&bench, sketch, &frame, Point2 { x: 0.0, y: 0.0 });
    let to = Point2 { x: 26.0, y: 14.0 };
    dragged(&mut bench, sketch, vec![far], to);
    let stays = at(&bench, sketch, across);
    let reached = at(&bench, sketch, far);
    assert!(stays.distance(Point2 { x: 0.0, y: 0.0 }) < NEAR, "the corner across moved to {stays:?}");
    assert!(reached.distance(to) < 1e-3, "the corner dragged stands at {reached:?}, the pointer at {to:?}");
}

/// Two points standing alone beside a rectangle, both gripped, the first led by (3, 2): the second goes by as much and
/// stands there, though nothing ties it to the first.
#[test]
fn the_other_points_gripped_go_by_as_much_and_stay() {
    let mut bench = Bench::new("drag-grip");
    let Drawn { sketch, .. } = rectangle(&mut bench, by_corners());
    let p = |x, y| Point2 { x, y };
    let first = points(&bench.draw(sketch, Shape::Point(Spot::At(p(30.0, 0.0)))))[0];
    let second = points(&bench.draw(sketch, Shape::Point(Spot::At(p(40.0, 5.0)))))[0];
    dragged(&mut bench, sketch, vec![first, second], p(33.0, 2.0));
    let led = at(&bench, sketch, first);
    let went = at(&bench, sketch, second);
    assert!(led.distance(p(33.0, 2.0)) < NEAR, "the point led stands at {led:?}");
    assert!(went.distance(p(43.0, 7.0)) < NEAR, "the second point gripped stands at {went:?}");
}

/// The largest area a contour of `sketch` closes, as the document shows it now, mm^2.
fn largest_area(bench: &Bench, sketch: Id<SketchRec>) -> f64 {
    let held = bench.sketch_held(sketch);
    held.contours
        .iter()
        .filter_map(|c| held.contour_outline(c, LaidCurves::Nothing))
        .map(|outline| outline.signed_area().abs())
        .fold(0.0, f64::max)
}

/// A DRAG OF A NODE OF A CLOSED SPLINE LAYS ITS REGION WHERE THE SPLINE IS: a closed spline through five nodes, its
/// third node led by (1, 1) five frames of one gesture; at the last frame the region it closes is larger than where the
/// drag began, and the finish lays the same region to 1e-6 mm^2.
#[test]
fn a_drag_of_a_node_of_a_closed_spline_lays_its_region_where_the_spline_is() {
    let mut bench = Bench::new("drag-spline-region");
    let sketch = bench.sketch();
    let nodes = [
        Point2 { x: 0.0, y: 0.0 },
        Point2 { x: 40.0, y: -5.0 },
        Point2 { x: 55.0, y: 30.0 },
        Point2 { x: 20.0, y: 45.0 },
        Point2 { x: -10.0, y: 25.0 },
    ];
    let spline = curves(
        &bench.draw(sketch, Shape::Spline(SplineBy { nodes: nodes.map(Spot::At).to_vec(), ends: SplineEnds::Closed })),
    )[0];
    let node = bench.doc(|doc| match doc.sketch(sketch).and_then(|s| s.entities.get(spline)).map(|e| e.kind.clone()) {
        Some(EntityKind::Spline { nodes, .. }) => nodes[2].point,
        other => panic!("a spline: {other:?}"),
    });
    let before = largest_area(&bench, sketch);
    let from = at(&bench, sketch, node);
    for k in 1..=5_u32 {
        let to = from + Vec2 { x: 1.0, y: 1.0 } * f64::from(k);
        let drag = OpRequest::Sketch(SketchOp::DragPoints(DragPoints { sketch, grip: vec![node], to }));
        let gesture = if k == 1 { GestureStep::Begin(drag) } else { GestureStep::Update(drag) };
        let _framed = bench.session.gesture(gesture);
    }
    let during = largest_area(&bench, sketch);
    let _done = bench.session.gesture(GestureStep::Finish);
    let after = largest_area(&bench, sketch);
    assert!(during > before + 1.0, "the region of the spline stood where the drag began: {before:.3} -> {during:.3}");
    assert!(
        (during - after).abs() < 1e-6,
        "the region of the frames is not the one the finish lays: {during:.3} / {after:.3}"
    );
}

/// POINTS PLACED WHERE TYPED STAND THERE AND THE ARC STAYS AN ARC: the arc about (0, 0) from (10, 0) to (0, 10), its
/// centre placed at (20, 5) and its ends at (30, 5) and (20, 15), stands there - the box of an arc places it so.
#[test]
fn points_placed_where_typed_stand_there_and_the_arc_stays_an_arc() {
    let mut bench = Bench::new("place-arc");
    let sketch = bench.sketch();
    let p = |x, y| Point2 { x, y };
    let made = bench.draw(
        sketch,
        Shape::Arc(ArcBy::Centre {
            centre: Spot::At(p(0.0, 0.0)),
            start: Spot::At(p(10.0, 0.0)),
            end: p(0.0, 10.0),
            turning: Turning::CounterClockwise,
        }),
    );
    let arc = curves(&made)[0];
    let ends = bench.doc(|doc| match doc.sketch(sketch).and_then(|s| s.entities.get(arc)).map(|e| e.kind.clone()) {
        Some(EntityKind::Arc(ends)) => ends,
        other => panic!("an arc: {other:?}"),
    });
    let places = vec![
        PointPlace { point: ends.centre, to: p(20.0, 5.0) },
        PointPlace { point: ends.start, to: p(30.0, 5.0) },
        PointPlace { point: ends.end, to: p(20.0, 15.0) },
    ];
    let outcome = bench.run(&OpRequest::Sketch(SketchOp::PlacePoints(PlacePoints { sketch, places: places.clone() })));
    let mut faults = Vec::new();
    for place in &places {
        let got = at(&bench, sketch, place.point);
        if got.distance(place.to) > NEAR {
            faults.push(format!("{:?} stands at {got:?}, placed at {:?} ({outcome:?})", place.point, place.to));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE ENDS OF AN ARC PLACED ON ONE ANOTHER ARE REFUSED: the arc about (0, 0) from (10, 0) to (0, 10), both its ends
/// placed at (10, 0), has no sweep, and the request is refused as a drawing of such an arc is; the arc stands as it was.
#[test]
fn the_ends_of_an_arc_placed_on_one_another_are_refused() {
    let mut bench = Bench::new("place-arc-flat");
    let sketch = bench.sketch();
    let p = |x, y| Point2 { x, y };
    let made = bench.draw(
        sketch,
        Shape::Arc(ArcBy::Centre {
            centre: Spot::At(p(0.0, 0.0)),
            start: Spot::At(p(10.0, 0.0)),
            end: p(0.0, 10.0),
            turning: Turning::CounterClockwise,
        }),
    );
    let arc = curves(&made)[0];
    let ends = bench.doc(|doc| match doc.sketch(sketch).and_then(|s| s.entities.get(arc)).map(|e| e.kind.clone()) {
        Some(EntityKind::Arc(ends)) => ends,
        other => panic!("an arc: {other:?}"),
    });
    let places =
        vec![PointPlace { point: ends.start, to: p(10.0, 0.0) }, PointPlace { point: ends.end, to: p(10.0, 0.0) }];
    let request = OpRequest::Sketch(SketchOp::PlacePoints(PlacePoints { sketch, places }));
    let refused = bench.session.run(&request);
    assert!(matches!(refused, qymcad_session::OpOutcome::Refused(_)), "the flat arc was not refused: {refused:?}");
    assert!(at(&bench, sketch, ends.end).distance(p(0.0, 10.0)) < NEAR, "the end of the arc moved");
}
