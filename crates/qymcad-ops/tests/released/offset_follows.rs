//! AN OFFSET FOLLOWS ITS SOURCE: a rectangle 30 x 20 with its sizes offset 3 either way adds no freedom and follows
//! its width to 40; rounded R4 at a corner, its copy's arc is concentric with the source's and follows too; a closed
//! rectangle of lines offset 2 outwards keeps four sharp corners; one offset inwards is a second contour; an ellipse,
//! an arc of one, an open and a closed spline offset 3 stand 3 off their source once a point of it is dragged, and 5
//! off once the offset is set to 5; the copies of a closed spline with a notch stay its offset as a node of it is
//! dragged, and as a node of another is led in frames while its offset parts into pieces; a rounding where a spline
//! crosses a copy is laid, within 2 s in the tier of time of a release build ([`qymcad_math::work::measures_time`]).

use std::time::{Duration, Instant};

use qymcad_curve2::Curve;
use qymcad_doc::{
    ConstraintKind, CurveSide, DimensionValue, DistanceAxis, EntityKind, EntityRec, EntityUse, Id, SketchPointRec,
    SketchRec, SplineEnds, ValueInput, ValueKey,
};
use qymcad_math::{Length, Point2, tol};
use qymcad_ops::{
    CornerSet, CornerTool, DragPoints, EllipseArcBy, EllipseBy, HeldSize, OpRequest, RectBy, Shape, SketchOp, SplineBy,
    Spot, offset_side,
};

use crate::bench::{Bench, curves};
use crate::kit::{Leg, SAME, corner_cut, freedom, kinds, lines, lit, offset_left, point_at, rect};
use crate::ties::dimension;

/// The request offsetting `entities` of `sketch` by `distance` to `side`.
fn offset(sketch: Id<SketchRec>, entities: Vec<Id<EntityRec>>, distance: f64, side: CurveSide) -> OpRequest {
    let mut op = offset_left(sketch, entities, distance);
    op.side = side;
    OpRequest::Sketch(SketchOp::Offset(op))
}

/// A rectangle 30 x 20 from the origin with its width and height dimensioned: the sketch, its sides and its width.
struct Sized {
    bench: Bench,
    sketch: Id<SketchRec>,
    sides: Vec<Id<EntityRec>>,
    width: ValueKey,
}

fn sized(name: &str) -> Sized {
    let mut bench = Bench::new(name);
    let sketch = bench.sketch();
    let made = bench.draw(
        sketch,
        Shape::Rect(RectBy::Corners { first: Spot::At(Point2::ORIGIN), opposite: Point2 { x: 30.0, y: 20.0 } }),
    );
    let sides = curves(&made);
    let c = rect(&bench.sketch_held(sketch)).expect("the rectangle").corners;
    let across = ConstraintKind::Distance { first: c.first, second: c.second, axis: DistanceAxis::Aligned };
    let laid = bench.run(&dimension(sketch, across, 30.0, HeldSize::Refused));
    let up = ConstraintKind::Distance { first: c.second, second: c.third, axis: DistanceAxis::Aligned };
    bench.run(&dimension(sketch, up, 20.0, HeldSize::Refused));
    let constraint = laid
        .iter()
        .find_map(|id| if let qymcad_doc::AnyId::Constraint(k) = id { Some(*k) } else { None })
        .expect("the width");
    Sized { bench, sketch, sides, width: ValueKey::Dimension(DimensionValue { sketch, constraint }) }
}

/// How wide the copy stands: the span in x of the points of the geometry lines not in `source`.
fn copy_width(sketch: &SketchRec, source: &[Id<EntityRec>]) -> f64 {
    let xs: Vec<f64> = sketch
        .entities
        .iter()
        .filter(|e| !source.contains(&e.id) && e.usage == EntityUse::Geometry)
        .filter_map(|e| if let EntityKind::Line(l) = e.kind { Some([l.start, l.end]) } else { None })
        .flatten()
        .filter_map(|p| sketch.points.get(p).map(|q| q.at.x))
        .collect();
    xs.iter().copied().fold(f64::MIN, f64::max) - xs.iter().copied().fold(f64::MAX, f64::min)
}

#[test]
fn an_offset_rectangle_follows_its_source_either_way() {
    let mut faults = Vec::new();
    for side in [CurveSide::Left, CurveSide::Right] {
        let Sized { mut bench, sketch, sides, width } = sized(&format!("ported-offset-follows-rect-{side:?}"));
        let before = freedom(&bench, sketch).free;
        bench.run(&offset(sketch, sides.clone(), 3.0, side));
        if freedom(&bench, sketch).free != before {
            faults.push(format!(
                "{side:?}: the copy brings freedoms of its own: {before} -> {}",
                freedom(&bench, sketch).free
            ));
        }
        let was = copy_width(&bench.sketch_held(sketch), &sides);
        if (was - 36.0).abs() > SAME && (was - 24.0).abs() > SAME {
            faults.push(format!("{side:?}: the copy is {was} wide, not 36 or 24"));
        }
        let _wider = bench.set(width, ValueInput::Literal(40.0));
        bench.settle();
        let now = copy_width(&bench.sketch_held(sketch), &sides);
        if (now - was - 10.0).abs() > SAME {
            faults.push(format!("{side:?}: the source made 10 wider, the copy went from {was} to {now}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The arcs of `sketch`: centre and radius.
struct Round {
    centre: Point2,
    radius: f64,
}

fn arcs_of(sketch: &SketchRec) -> Vec<Round> {
    sketch
        .entities
        .iter()
        .filter(|e| matches!(e.kind, EntityKind::Arc(_)))
        .filter_map(|e| {
            if let Some(Curve::Round(arc)) = sketch.curve(e) {
                Some(Round { centre: arc.centre, radius: arc.radius })
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn an_offset_rounded_rectangle_follows_its_source_either_way() {
    let mut faults = Vec::new();
    for side in [CurveSide::Left, CurveSide::Right] {
        let Sized { mut bench, sketch, width, .. } = sized(&format!("ported-offset-follows-rounded-{side:?}"));
        let corner = rect(&bench.sketch_held(sketch)).expect("the rectangle").corners.fourth;
        bench.run(&corner_cut(sketch, CornerSet::Vertex(corner), CornerTool::Fillet { radius: lit(4.0) }));
        let held = bench.sketch_held(sketch);
        let chain: Vec<Id<EntityRec>> =
            held.entities.iter().filter(|e| e.usage == EntityUse::Geometry).map(|e| e.id).collect();
        bench.run(&offset(sketch, chain.clone(), 3.0, side));
        let s = bench.sketch_held(sketch);
        let rounds = arcs_of(&s);
        let concentric = rounds.len() == 2
            && rounds[0].centre.distance(rounds[1].centre) < SAME
            && ((rounds[0].radius - rounds[1].radius).abs() - 3.0).abs() < SAME;
        if !concentric {
            faults.push(format!("{side:?}: the arcs of the source and the copy are not concentric 3 apart"));
        }
        let was = copy_width(&s, &chain);
        let _wider = bench.set(width, ValueInput::Literal(40.0));
        bench.settle();
        let now = copy_width(&bench.sketch_held(sketch), &chain);
        if (now - was - 10.0).abs() > SAME {
            faults.push(format!("{side:?}: the source made 10 wider, the copy went from {was} to {now}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A bench, the sketch drawn in it and the curves drawn.
struct Ring {
    bench: Bench,
    sketch: Id<SketchRec>,
    drawn: Vec<Id<EntityRec>>,
}

/// A closed rectangle of four lines 20 x 10 from the origin, drawn counter-clockwise.
fn ring_of_lines(name: &str) -> Ring {
    let mut bench = Bench::new(name);
    let sketch = bench.sketch();
    let c = [
        Point2 { x: 0.0, y: 0.0 },
        Point2 { x: 20.0, y: 0.0 },
        Point2 { x: 20.0, y: 10.0 },
        Point2 { x: 0.0, y: 10.0 },
    ];
    let drawn = lines(&mut bench, sketch, &[0, 1, 2, 3].map(|i| Leg { from: c[i], to: c[(i + 1) % 4] }));
    Ring { bench, sketch, drawn }
}

#[test]
fn a_rectangle_of_lines_offset_outwards_keeps_its_corners_and_inwards_is_a_second_contour() {
    let mut faults = Vec::new();
    let Ring { mut bench, sketch, drawn } = ring_of_lines("ported-offset-follows-outwards");
    let before = freedom(&bench, sketch).free;
    // counter-clockwise, the left of its way is the inside: outwards is its right
    bench.run(&offset(sketch, drawn, 2.0, CurveSide::Right));
    let s = bench.sketch_held(sketch);
    let corners = [
        Point2 { x: -2.0, y: -2.0 },
        Point2 { x: 22.0, y: -2.0 },
        Point2 { x: 22.0, y: 12.0 },
        Point2 { x: -2.0, y: 12.0 },
    ];
    let missing: Vec<&Point2> = corners.iter().filter(|p| point_at(&s, **p).is_none()).collect();
    if !missing.is_empty() || kinds(&s).arcs != 0 || freedom(&bench, sketch).free != before {
        faults.push(format!(
            "outwards 2: no corner at {missing:?}, {} arcs, freedoms {} against {before}",
            kinds(&s).arcs,
            freedom(&bench, sketch).free
        ));
    }
    let Ring { mut bench, sketch, drawn } = ring_of_lines("ported-offset-follows-inwards");
    bench.run(&offset(sketch, drawn, 2.0, CurveSide::Left));
    let closed = bench
        .sketch_held(sketch)
        .contours
        .iter()
        .filter(|c| matches!(c.closure, qymcad_doc::ContourClosure::Closed))
        .count();
    if closed < 2 {
        faults.push(format!("inwards 2: {closed} closed contours, not the source and the copy"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// How far from `distance` the curves of `sketch` other than `source` and the lines stand off it, the worst of their
/// places laid out finely; `None` where there is no copy.
fn worst_off(sketch: &SketchRec, source: Id<EntityRec>, distance: f64) -> Option<f64> {
    let curve = sketch.entities.get(source).and_then(|e| sketch.curve(e))?;
    sketch
        .entities
        .iter()
        .filter(|e| e.id != source && !matches!(e.kind, EntityKind::Line(_)))
        .filter_map(|e| sketch.curve(e))
        .flat_map(|c| c.polyline(Length::mm(1e-3)))
        .map(|q| (curve.nearest(q).point.distance(q) - distance).abs())
        .reduce(f64::max)
}

/// The dimension of the offset of `sketch`.
fn offset_dimension(sketch: &SketchRec, of: Id<SketchRec>) -> Option<ValueKey> {
    sketch
        .offsets
        .iter()
        .find_map(|o| o.dimension)
        .map(|constraint| ValueKey::Dimension(DimensionValue { sketch: of, constraint }))
}

/// A source of the matrix of offsets of any curve.
#[derive(Clone, Copy, Debug)]
enum Source {
    Ellipse,
    ArcOfEllipse,
    OpenSpline,
    ClosedSpline,
}

#[test]
fn an_offset_of_any_curve_follows_its_source_and_its_distance() {
    let mut faults = Vec::new();
    let ellipse = EllipseBy {
        centre: Spot::At(Point2::ORIGIN),
        major: Point2 { x: 12.0, y: 0.0 },
        through: Point2 { x: 0.0, y: 6.0 },
    };
    for source in [Source::Ellipse, Source::ArcOfEllipse, Source::OpenSpline, Source::ClosedSpline] {
        let mut bench = Bench::new(&format!("ported-offset-follows-{source:?}"));
        let sketch = bench.sketch();
        let shape = match source {
            Source::Ellipse => Shape::Ellipse(ellipse),
            Source::ArcOfEllipse => Shape::EllipseArc(EllipseArcBy {
                ellipse,
                start: Point2 { x: 12.0 * 0.3f64.cos(), y: 6.0 * 0.3f64.sin() },
                end: Point2 { x: 12.0 * 2.6f64.cos(), y: 6.0 * 2.6f64.sin() },
            }),
            Source::OpenSpline => Shape::Spline(SplineBy {
                nodes: [[0.0, 0.0], [10.0, 4.0], [20.0, 2.0], [30.0, 6.0]]
                    .map(|[x, y]| Spot::At(Point2 { x, y }))
                    .to_vec(),
                ends: SplineEnds::Open,
            }),
            Source::ClosedSpline => Shape::Spline(SplineBy {
                nodes: [[0.0, 0.0], [20.0, -2.0], [24.0, 14.0], [2.0, 16.0]]
                    .map(|[x, y]| Spot::At(Point2 { x, y }))
                    .to_vec(),
                ends: SplineEnds::Closed,
            }),
        };
        let curve = curves(&bench.draw(sketch, shape))[0];
        bench.run(&offset(sketch, vec![curve], 3.0, CurveSide::Left));
        let held = bench.sketch_held(sketch);
        let drag = match held.entities.get(curve).map(|e| e.kind.clone()) {
            Some(EntityKind::Ellipse { frame, .. }) => {
                let at = held.point_at(frame.major).expect("the end of the major axis");
                DragPoints { sketch, grip: vec![frame.major], to: Point2 { x: at.x + 4.0, y: at.y } }
            }
            Some(EntityKind::Spline { nodes, .. }) => {
                let node = nodes[1].point;
                let at = held.point_at(node).expect("the second node");
                DragPoints { sketch, grip: vec![node], to: Point2 { x: at.x, y: at.y + 3.0 } }
            }
            other => panic!("{source:?}: {other:?}"),
        };
        bench.run(&OpRequest::Sketch(SketchOp::DragPoints(drag)));
        match worst_off(&bench.sketch_held(sketch), curve, 3.0) {
            Some(off) if off <= tol::OFFSET.mm => {}
            off => faults.push(format!("{source:?}: the source edited, the offset stands {off:?} off 3")),
        }
        let Some(key) = offset_dimension(&bench.sketch_held(sketch), sketch) else {
            faults.push(format!("{source:?}: the offset has no dimension"));
            continue;
        };
        let _five = bench.set(key, ValueInput::Literal(5.0));
        bench.settle();
        match worst_off(&bench.sketch_held(sketch), curve, 5.0) {
            Some(off) if off <= tol::OFFSET.mm => {}
            off => faults.push(format!("{source:?}: its dimension set to 5, the offset stands {off:?} off 5")),
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The blob of a report: seven nodes, a notch between the second and the fourth.
const BLOB: [Point2; 7] = [
    Point2 { x: -22.0, y: 6.0 },
    Point2 { x: -14.0, y: 14.0 },
    Point2 { x: -3.0, y: 7.0 },
    Point2 { x: 7.0, y: 25.0 },
    Point2 { x: 21.0, y: 9.0 },
    Point2 { x: 10.0, y: -9.0 },
    Point2 { x: -17.0, y: -14.0 },
];

/// The closed spline of a second report, twelve nodes some 110 mm across.
const BIRD: [Point2; 12] = [
    Point2 { x: 75.8, y: -17.8 },
    Point2 { x: 57.0, y: -22.8 },
    Point2 { x: 23.6, y: -29.1 },
    Point2 { x: 15.0, y: -52.7 },
    Point2 { x: 46.1, y: -59.2 },
    Point2 { x: 43.4, y: -77.3 },
    Point2 { x: 68.0, y: -91.5 },
    Point2 { x: 93.9, y: -88.9 },
    Point2 { x: 88.8, y: -60.5 },
    Point2 { x: 123.7, y: -51.4 },
    Point2 { x: 106.9, y: -24.2 },
    Point2 { x: 82.3, y: -34.6 },
];

/// A closed spline drawn and offset: the bench, the sketch and the spline.
struct Offset {
    bench: Bench,
    sketch: Id<SketchRec>,
    spline: Id<EntityRec>,
}

/// A closed spline through `nodes` offset 2 or 3 to the side `toward` stands on.
fn closed_offset(name: &str, nodes: &[Point2], toward: Point2, distance: f64) -> Offset {
    let mut bench = Bench::new(name);
    let sketch = bench.sketch();
    let shape =
        Shape::Spline(SplineBy { nodes: nodes.iter().copied().map(Spot::At).collect(), ends: SplineEnds::Closed });
    let spline = curves(&bench.draw(sketch, shape))[0];
    let mut op = offset_left(sketch, vec![spline], distance);
    op.side =
        bench.doc(|doc| offset_side(doc, &bench.sketch_held(sketch), &op, toward)).expect("a side toward the place");
    bench.run(&OpRequest::Sketch(SketchOp::Offset(op)));
    Offset { bench, sketch, spline }
}

/// The `k`-th node of the spline `curve` of `sketch`.
fn node_of(sketch: &SketchRec, curve: Id<EntityRec>, k: usize) -> Id<SketchPointRec> {
    match sketch.entities.get(curve).map(|e| &e.kind) {
        Some(EntityKind::Spline { nodes, .. }) => nodes[k].point,
        other => panic!("a spline: {other:?}"),
    }
}

#[test]
fn the_copies_of_a_dragged_source_stay_its_offset() {
    let mut faults = Vec::new();
    for toward in [Point2 { x: 0.0, y: 0.0 }, Point2 { x: 0.0, y: 40.0 }] {
        let Offset { mut bench, sketch, spline: blob } =
            closed_offset(&format!("ported-offset-follows-blob-{}", toward.y), &BLOB, toward, 2.0);
        let before = worst_off(&bench.sketch_held(sketch), blob, 2.0);
        let node = node_of(&bench.sketch_held(sketch), blob, 3);
        let at = bench.sketch_held(sketch).point_at(node).expect("the node");
        bench.run(&OpRequest::Sketch(SketchOp::DragPoints(DragPoints {
            sketch,
            grip: vec![node],
            to: Point2 { x: at.x, y: at.y - 2.0 },
        })));
        let after = worst_off(&bench.sketch_held(sketch), blob, 2.0);
        // a spline through points of the true offset keeps near it: 0.09 next to a corner a loop was cut away at
        if before.is_none_or(|w| w > 0.15) || after.is_none_or(|w| w > 0.15) {
            faults.push(format!(
                "toward {toward:?}: the copies stand {before:?} off the distance as laid, {after:?} after the drag"
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn the_copies_hold_while_a_drag_changes_the_pieces_of_the_offset() {
    let mut faults = Vec::new();
    for k in 2..=5 {
        for way in [
            Point2 { x: 0.0, y: 1.0 },
            Point2 { x: 1.0, y: 0.0 },
            Point2 { x: 0.0, y: -1.0 },
            Point2 { x: -1.0, y: 0.0 },
        ] {
            let name = format!("ported-offset-follows-bird-{k}-{}-{}", way.x, way.y);
            // inwards: toward a place inside the spline
            let Offset { mut bench, sketch, spline: bird } =
                closed_offset(&name, &BIRD, Point2 { x: 70.0, y: -55.0 }, 3.0);
            let held = bench.sketch_held(sketch);
            let node = node_of(&held, bird, k);
            let from = held.point_at(node).expect("the node");
            for frame in 1..=20 {
                let t = f64::from(frame) * 0.3;
                let to = Point2 { x: from.x + way.x * t, y: from.y + way.y * t };
                bench.run(&OpRequest::Sketch(SketchOp::DragPoints(DragPoints { sketch, grip: vec![node], to })));
                let s = bench.sketch_held(sketch);
                let off = worst_off(&s, bird, 3.0);
                let kept = offset_dimension(&s, sketch).is_some();
                if off.is_none_or(|w| w > 0.15) || !kept {
                    faults.push(format!(
                        "node {k} led {way:?}, frame {frame}: the copies stand {off:?} off 3, kept {kept}"
                    ));
                    break;
                }
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_rounding_where_a_spline_crosses_a_copy_is_laid_in_a_moment() {
    let Offset { mut bench, sketch, spline: blob } =
        closed_offset("ported-offset-follows-fillet", &BLOB, Point2 { x: -50.0, y: 0.0 }, 3.0);
    let nodes = [Point2 { x: -40.0, y: 0.0 }, Point2 { x: -30.0, y: 2.0 }, Point2 { x: -15.0, y: -1.0 }];
    let across = curves(
        &bench.draw(sketch, Shape::Spline(SplineBy { nodes: nodes.map(Spot::At).to_vec(), ends: SplineEnds::Open })),
    )[0];
    let held = bench.sketch_held(sketch);
    let copy = held
        .entities
        .iter()
        .find(|e| e.id != blob && e.id != across && matches!(e.kind, EntityKind::Spline { .. }))
        .map(|e| e.id)
        .expect("the copy");
    let corner = CornerSet::Pair { first: across, second: copy, near: Point2 { x: -28.0, y: 2.0 } };
    let began = Instant::now();
    let made = bench.outcome(&corner_cut(sketch, corner, CornerTool::Fillet { radius: lit(2.0) }));
    let took = began.elapsed();
    assert!(
        matches!(made, qymcad_session::OpOutcome::Done { .. }),
        "the rounding at the crossing of a spline and a copy was not laid: {made:?}"
    );
    assert!(
        !qymcad_math::work::measures_time() || took < Duration::from_secs(2),
        "the rounding at the crossing of a spline and a copy took {took:?}, more than 2 s"
    );
}
