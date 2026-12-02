//! An offset copy is held to its source on the side asked: a chain keeps its sharp joints, a line, an arc and a chain
//! with an arc are copied at the distance, the copy adds no freedom, and it follows the source when the source moves
//! or a size of it changes, back and again with an undo and a redo of the change; an ellipse is copied outside it as
//! one closed curve standing its distance off it all round, and the ring between them pushed up is a wall a curve; so
//! is the ring of a large spline and its copy inside it, its top edge rounded lightly.

use std::time::{Duration, Instant};

use qymcad_doc::{
    Combine, ConstraintKind, DimensionValue, EntityKind, EntityRec, Extent, FeatureKind, FilletFeature, Id, RoundSize,
    SketchRec, SplineEnds, TopoRef, Turning, Value, ValueInput, ValueKey,
};
use qymcad_math::Point2;
use qymcad_ops::{
    AddConstraint, ArcBy, CircleBy, DragPoints, EllipseBy, HeldSize, HeldTie, OpRequest, SetValue, Shape, SketchOp,
    SplineBy, Spot, ValueOp, offset_side,
};

use crate::bench::{Bench, curves};
use crate::kit::{
    Came, Leg, closed_areas, ends, freedom, kinds, lines, made_node, make, offset_left, part_exact_volume, part_holds,
    point_at, prism,
};
use crate::ties::dimension;

/// The places of `want` no point of `sketch` stands at.
fn missing(sketch: &SketchRec, want: &[Point2]) -> Vec<Point2> {
    want.iter().copied().filter(|p| point_at(sketch, *p).is_none()).collect()
}

/// East, north, east: (0, 0), (20, 0), (20, 15), (40, 15).
const STAIR: [Leg; 3] = [
    Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 20.0, y: 0.0 } },
    Leg { from: Point2 { x: 20.0, y: 0.0 }, to: Point2 { x: 20.0, y: 15.0 } },
    Leg { from: Point2 { x: 20.0, y: 15.0 }, to: Point2 { x: 40.0, y: 15.0 } },
];

#[test]
fn a_held_polyline_is_offset_to_its_left_with_sharp_joints_and_follows_its_corner() {
    let mut bench = Bench::new("ported-offset-stair");
    let sketch = bench.sketch();
    let all = lines(&mut bench, sketch, &STAIR);
    let s = bench.sketch_held(sketch);
    let point = |x, y| point_at(&s, Point2 { x, y }).expect("a corner of the stair");
    let o = point(0.0, 0.0);
    let c1 = point(20.0, 0.0);
    let c2 = point(20.0, 15.0);
    let e = point(40.0, 15.0);
    let ties = [
        ConstraintKind::Fixed { point: o },
        ConstraintKind::Horizontal { first: o, second: c1 },
        ConstraintKind::Vertical { first: c1, second: c2 },
        ConstraintKind::Horizontal { first: c2, second: e },
    ];
    for kind in ties {
        bench.run(&OpRequest::Sketch(SketchOp::Constrain(AddConstraint { sketch, kind, if_held: HeldTie::Refused })));
    }
    let before = freedom(&bench, sketch).free;
    bench.run(&OpRequest::Sketch(SketchOp::Offset(offset_left(sketch, all, 3.0))));
    let s = bench.sketch_held(sketch);
    let want = [
        Point2 { x: 0.0, y: 3.0 },
        Point2 { x: 17.0, y: 3.0 },
        Point2 { x: 17.0, y: 18.0 },
        Point2 { x: 40.0, y: 18.0 },
    ];
    assert!(missing(&s, &want).is_empty(), "the copy lacks {:?}", missing(&s, &want));
    assert_eq!(kinds(&s).arcs, 0, "a sharp joint of lines stays sharp");
    assert_eq!(freedom(&bench, sketch).free, before, "the copy adds a freedom of its own");
    bench.run(&OpRequest::Sketch(SketchOp::DragPoints(DragPoints {
        sketch,
        grip: vec![c2],
        to: Point2 { x: 20.0, y: 20.0 },
    })));
    let s = bench.sketch_held(sketch);
    let far = s.point_at(e).expect("the far end");
    let follows = [Point2 { x: 17.0, y: 23.0 }, Point2 { x: far.x, y: far.y + 3.0 }, Point2 { x: 17.0, y: 3.0 }];
    assert!(missing(&s, &follows).is_empty(), "the copy does not follow its corner: lacks {:?}", missing(&s, &follows));
}

/// One copy of the table: what is drawn (lines, then an arc starting where they end), the distance to its left,
/// where the copy stands.
struct Copied {
    name: &'static str,
    legs: &'static [Leg],
    arc: Option<ArcFrom>,
    distance: f64,
    stands: &'static [Point2],
}

/// An arc about `centre` from `start` to `end`, turning as it says.
#[derive(Clone, Copy)]
struct ArcFrom {
    centre: Point2,
    start: Point2,
    end: Point2,
    turning: Turning,
}

#[test]
fn a_line_an_arc_and_a_chain_with_an_arc_are_offset_at_the_distance_with_no_freedom_added() {
    let rows = [
        Copied {
            name: "a line offset 2",
            legs: &[Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 30.0, y: 0.0 } }],
            arc: None,
            distance: 2.0,
            stands: &[Point2 { x: 0.0, y: 2.0 }, Point2 { x: 30.0, y: 2.0 }],
        },
        Copied {
            name: "an arc of 10 counter-clockwise, its left inside",
            legs: &[],
            arc: Some(ArcFrom {
                centre: Point2 { x: 0.0, y: 0.0 },
                start: Point2 { x: 10.0, y: 0.0 },
                end: Point2 { x: 0.0, y: 10.0 },
                turning: Turning::CounterClockwise,
            }),
            distance: 2.0,
            stands: &[Point2 { x: 8.0, y: 0.0 }, Point2 { x: 0.0, y: 8.0 }],
        },
        Copied {
            name: "a line going on into a clockwise arc, its left outside",
            legs: &[Leg { from: Point2 { x: -20.0, y: 10.0 }, to: Point2 { x: 0.0, y: 10.0 } }],
            arc: Some(ArcFrom {
                centre: Point2 { x: 0.0, y: 0.0 },
                start: Point2 { x: 0.0, y: 10.0 },
                end: Point2 { x: 10.0, y: 0.0 },
                turning: Turning::Clockwise,
            }),
            distance: 2.0,
            stands: &[Point2 { x: -20.0, y: 12.0 }, Point2 { x: 0.0, y: 12.0 }, Point2 { x: 12.0, y: 0.0 }],
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut bench = Bench::new(&format!("ported-offset-{}", row.name));
        let sketch = bench.sketch();
        let mut all = lines(&mut bench, sketch, row.legs);
        if let Some(arc) = row.arc {
            // the arc starts where the line ends: on its point
            let start = point_at(&bench.sketch_held(sketch), arc.start).map_or(Spot::At(arc.start), Spot::On);
            let by = ArcBy::Centre { centre: Spot::At(arc.centre), start, end: arc.end, turning: arc.turning };
            all.extend(curves(&bench.draw(sketch, Shape::Arc(by))));
        }
        let before = freedom(&bench, sketch).free;
        bench.run(&OpRequest::Sketch(SketchOp::Offset(offset_left(sketch, all, row.distance))));
        let s = bench.sketch_held(sketch);
        let lacks = missing(&s, row.stands);
        let after = freedom(&bench, sketch).free;
        if !lacks.is_empty() || after != before {
            faults.push(format!("{}: the copy lacks {lacks:?}, freedom {after} against {before}", row.name));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The radii of the circles of `sketch`, smallest first.
fn radii(sketch: &SketchRec) -> Vec<f64> {
    let mut out: Vec<f64> = sketch
        .entities
        .iter()
        .filter_map(|e| match e.kind {
            EntityKind::Circle { radius, .. } => Some(radius.mm),
            EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => None,
        })
        .collect();
    out.sort_by(f64::total_cmp);
    out
}

#[test]
fn an_offset_circle_is_concentric_has_the_freedom_of_its_source_and_follows_its_diameter() {
    let mut bench = Bench::new("ported-offset-circle");
    let sketch = bench.sketch();
    let circle = curves(&bench.draw(
        sketch,
        Shape::Circle(CircleBy::Centre {
            centre: Spot::At(Point2 { x: 5.0, y: 5.0 }),
            rim: Point2 { x: 15.0, y: 5.0 },
        }),
    ))[0];
    let s = bench.sketch_held(sketch);
    let Some(EntityKind::Circle { centre, .. }) = s.entities.get(circle).map(|e| e.kind.clone()) else {
        panic!("a circle")
    };
    let made = bench.run(&dimension(
        sketch,
        ConstraintKind::Diameter { centre, size: RoundSize::Diameter },
        20.0,
        HeldSize::Refused,
    ));
    let diameter = made
        .iter()
        .find_map(|id| if let qymcad_doc::AnyId::Constraint(c) = id { Some(*c) } else { None })
        .expect("the diameter");
    // the copy laid outside the source: the side whose copy passes nearer a place outside it
    let mut op = offset_left(sketch, vec![circle], 3.0);
    let outside = Point2 { x: 5.0, y: 30.0 };
    op.side =
        bench.doc(|doc| offset_side(doc, &bench.sketch_held(sketch), &op, outside)).expect("a side toward outside");
    bench.run(&OpRequest::Sketch(SketchOp::Offset(op)));
    let r = radii(&bench.sketch_held(sketch));
    let laid = r.len() == 2 && (r[0] - 10.0).abs() < 1e-6 && (r[1] - 13.0).abs() < 1e-6;
    assert!(laid, "the circles stand at {r:?}: the copy is not 3 outside the source");
    assert_eq!(freedom(&bench, sketch).free, 2, "the source with its diameter and its copy keep the two of the centre");
    bench.run(&OpRequest::Value(ValueOp::SetValue(SetValue {
        key: ValueKey::Dimension(DimensionValue { sketch, constraint: diameter }),
        input: ValueInput::Literal(24.0),
    })));
    let r = radii(&bench.sketch_held(sketch));
    let follows = r.len() == 2 && (r[0] - 12.0).abs() < 1e-6 && (r[1] - 15.0).abs() < 1e-6;
    assert!(follows, "the source made R12, the circles stand at {r:?}, the copy not at 15");
    // the edit taken back and brought again: the copy goes back with its source and comes again with it
    let _undone = bench.session.undo();
    bench.settle();
    let back = radii(&bench.sketch_held(sketch));
    let _redone = bench.session.redo();
    bench.settle();
    let again = radii(&bench.sketch_held(sketch));
    let near = |got: &[f64], want: [f64; 2]| got.len() == 2 && got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-6);
    assert!(near(&back, [10.0, 13.0]), "undone, the circles stand at {back:?}, not 10 and 13");
    assert!(near(&again, [12.0, 15.0]), "redone, the circles stand at {again:?}, not 12 and 15");
}

/// The ellipse the offset copies: 12 by 6 about the origin.
const SEMI_MAJOR: f64 = 12.0;
const SEMI_MINOR: f64 = 6.0;

/// The ellipse of `SEMI_MAJOR` by `SEMI_MINOR` about the origin drawn on `sketch` and offset `distance` outside it: the
/// ellipse.
fn ellipse_offset_outside(bench: &mut Bench, sketch: Id<SketchRec>, distance: f64) -> Id<EntityRec> {
    let ellipse = curves(&bench.draw(
        sketch,
        Shape::Ellipse(EllipseBy {
            centre: Spot::At(Point2 { x: 0.0, y: 0.0 }),
            major: Point2 { x: SEMI_MAJOR, y: 0.0 },
            through: Point2 { x: 0.0, y: SEMI_MINOR },
        }),
    ))[0];
    let mut op = offset_left(sketch, vec![ellipse], distance);
    op.side = bench
        .doc(|doc| offset_side(doc, &bench.sketch_held(sketch), &op, Point2 { x: 0.0, y: 30.0 }))
        .expect("a side toward outside");
    bench.run(&OpRequest::Sketch(SketchOp::Offset(op)));
    ellipse
}

#[test]
fn an_ellipse_offset_outside_is_one_closed_curve_its_distance_off_it_all_round() {
    let mut bench = Bench::new("ported-offset-ellipse");
    let sketch = bench.sketch();
    let ellipse = ellipse_offset_outside(&mut bench, sketch, 2.0);
    let held = bench.sketch_held(sketch);
    let copies: Vec<_> = held.entities.iter().filter(|e| e.id != ellipse).filter_map(|e| held.curve(e)).collect();
    assert_eq!(copies.len(), 1, "the ellipse was copied as {} curves, not one", copies.len());
    let copy = &copies[0];
    assert!(copy.ends().is_none(), "the copy of the ellipse is open");
    let source = held.entities.get(ellipse).and_then(|e| held.curve(e)).expect("the ellipse stays");
    let rim = copy.polyline(qymcad_math::Length::mm(0.01));
    let far = rim.iter().map(|p| (source.nearest(*p).point.distance(*p) - 2.0).abs()).fold(0.0, f64::max);
    // a copy of 2 inside would stand 2 off it all round too (the ellipse bends no tighter than R3): outside is
    // read by the side of the rim every point stands on
    let inside = rim.iter().filter(|p| (p.x / SEMI_MAJOR).powi(2) + (p.y / SEMI_MINOR).powi(2) <= 1.0).count();
    assert!(far < 0.05, "the copy strays {far} mm from 2 mm off the ellipse");
    assert_eq!(inside, 0, "{inside} points of the copy stand inside the ellipse, not outside it");
}

/// A joint of a chain of a line and a spline: what it is, and the nodes of the spline going on from the end of the line
/// at (10, 0).
struct Joint {
    name: &'static str,
    spline: [Point2; 3],
}

/// The ends of every open curve of `sketch` that is none of `source`.
fn copy_ends(sketch: &SketchRec, source: &[Id<EntityRec>]) -> Vec<Point2> {
    sketch
        .entities
        .iter()
        .filter(|e| !source.contains(&e.id))
        .filter_map(|e| sketch.curve(e))
        .filter_map(|c| c.ends())
        .flat_map(|ends| [ends.start, ends.end])
        .collect()
}

/// How many of `ends` meet no other end: the two free ends of the chain, and any end left apart.
fn loose(ends: &[Point2]) -> usize {
    ends.iter()
        .enumerate()
        .filter(|(k, q)| !ends.iter().enumerate().any(|(j, r)| j != *k && q.distance(*r) < 1e-6))
        .count()
}

/// THE COPIES OF A CHAIN OF A LINE AND A SPLINE MEET: a line and a spline going on from its end, smooth, turning away
/// from the side of the copies and turning towards it, offset 2 together to the left: the copies meet everywhere but
/// at the two free ends of the chain; the last node of the spline dragged 2 up, they meet still; and the joint holds
/// with no constraint against another.
#[test]
fn the_copies_of_a_chain_of_a_line_and_a_spline_meet_and_still_meet_once_a_node_is_dragged() {
    let p = |x: f64, y: f64| Point2 { x, y };
    let joints = [
        Joint { name: "smooth", spline: [p(10.0, 0.0), p(20.0, 0.0), p(28.0, 6.0)] },
        Joint { name: "turning away from the copy", spline: [p(10.0, 0.0), p(16.0, -8.0), p(20.0, -18.0)] },
        Joint { name: "turning towards the copy", spline: [p(10.0, 0.0), p(16.0, 8.0), p(20.0, 18.0)] },
    ];
    let mut failures = Vec::new();
    for Joint { name, spline } in joints {
        let mut bench = Bench::new(&format!("ported-offset-chain-{name}"));
        let sketch = bench.sketch();
        let line =
            curves(&bench.draw(
                sketch,
                Shape::Line(qymcad_ops::LineBy { from: Spot::At(p(0.0, 0.0)), to: Spot::At(p(10.0, 0.0)) }),
            ))[0];
        // the spline drawn from the end of the line, as a pointer on that end starts it: one point the two share
        let joint = ends(&bench.sketch_held(sketch), line).end;
        let nodes =
            spline.iter().enumerate().map(|(k, q)| if k == 0 { Spot::On(joint) } else { Spot::At(*q) }).collect();
        let made = bench.draw(sketch, Shape::Spline(SplineBy { nodes, ends: SplineEnds::Open }));
        let curve = curves(&made)[0];
        bench.run(&OpRequest::Sketch(SketchOp::Offset(offset_left(sketch, vec![line, curve], 2.0))));
        // a joint arc rounds the corner where the spline leaves the line off its way: its copies' ends meet too
        let ends = copy_ends(&bench.sketch_held(sketch), &[line, curve]);
        if loose(&ends) != 2 {
            failures.push(format!("{name}: {} loose ends of {} copies' ends, not 2", loose(&ends), ends.len()));
            continue;
        }
        let last = point_at(&bench.sketch_held(sketch), spline[2]).expect("the last node of the spline");
        let to = p(spline[2].x, spline[2].y + 2.0);
        bench.run(&OpRequest::Sketch(SketchOp::DragPoints(DragPoints { sketch, grip: vec![last], to })));
        let ends = copy_ends(&bench.sketch_held(sketch), &[line, curve]);
        if loose(&ends) != 2 {
            failures.push(format!(
                "{name}: a node of the spline dragged, {} loose ends of {}, not 2",
                loose(&ends),
                ends.len()
            ));
        }
        let conflicts = freedom(&bench, sketch).conflicts;
        if conflicts != 0 {
            failures.push(format!("{name}: {conflicts} constraints in conflict at the joint"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// THE WALL BETWEEN AN ELLIPSE AND ITS OFFSET IS A FACE A CURVE: the ring between the ellipse 12 by 6 and its copy 3
/// outside it pushed up 10 is one wall for the ellipse, one for each curve the copy is laid as, and the two ends, of
/// the volume the ring between them holds. Reported behaviour: laid as the segments of its
/// points, the copy gave a face a segment, then a face a span of its spline.
#[test]
fn the_wall_between_an_ellipse_and_its_offset_is_a_face_a_curve() {
    let mut bench = Bench::new("ported-offset-ellipse-wall");
    let sketch = bench.sketch();
    let ellipse = ellipse_offset_outside(&mut bench, sketch, 3.0);
    let held = bench.sketch_held(sketch);
    let copies: Vec<_> =
        held.entities.iter().filter(|e| e.id != ellipse && held.curve(e).is_some()).map(|e| e.id).collect();
    let areas = closed_areas(&held);
    let ring = areas.iter().copied().fold(0.0, f64::max) - areas.iter().copied().fold(f64::MAX, f64::min);
    let outer: Vec<_> =
        held.contours.iter().filter(|c| c.boundary.iter().any(|e| copies.contains(e))).map(|c| c.id).collect();
    assert_eq!(outer.len(), 1, "GUARD: the copy is not one loop round the ellipse");
    let came = make(&mut bench, prism(outer, Extent::Length { value: Value::literal(10.0) }, Combine::NewBody));
    let Came::Built(held) = came else { panic!("the ring is not built: {came:?}") };
    assert_eq!(held.faces, copies.len() + 3, "the ring has {} faces, not a wall a curve and two ends", held.faces);
    // the exact solid: the mesh of the ring holds 0.36 % under it, past the 0.2 % the ring is read within
    let volume = part_exact_volume(&mut bench);
    assert!((volume - ring * 10.0).abs() < 2e-3 * volume, "the ring holds {volume}, its area {ring} x 10");
}

/// The nodes of the large spline: 40 places round a circle of 200, waved by 40 five times and by 10 nine times; its
/// bend inwards is as tight as 13.7 mm, so a copy 5 inside it keeps every piece.
fn wavy() -> Vec<Spot> {
    (0..40)
        .map(|k| {
            let t = core::f64::consts::TAU * f64::from(k) / 40.0;
            let r = 200.0 + 40.0 * (5.0 * t).sin() + 10.0 * (9.0 * t).cos();
            Spot::At(Point2 { x: r * t.cos(), y: r * t.sin() })
        })
        .collect()
}

/// The budget of the push of the ring of the large spline: 0.25-0.30 s measured on a debug build.
const EXTRUDED_IN: Duration = Duration::from_millis(1_000);
/// The budget of the rounding of its top edge along the spline: 1.2-1.5 s measured on a debug build.
const ROUNDED_IN: Duration = Duration::from_millis(3_000);

/// A RING OF A LARGE SPLINE BUILDS AND ROUNDS LIGHTLY: a closed spline of 40 nodes some 500 mm across and its copy 5
/// inside it, the ring between them pushed up 10, is a wall for the spline, one for each curve of the copy and the two
/// ends; its top edge along the spline rounds R1 - within 1 s and 3 s in the tier of time of a release build
/// ([`qymcad_math::work::measures_time`]).
/// Reported behaviour: such a ring was pushed in 3 s into 303 faces, a face a span of its curves, and a rounding of its
/// outer edge ran 11.6 s along 288 joints of them and was refused.
#[test]
fn a_ring_of_a_large_spline_is_a_wall_a_curve_and_rounds_lightly() {
    let mut bench = Bench::new("ported-offset-large-spline");
    let sketch = bench.sketch();
    let spline = curves(&bench.draw(sketch, Shape::Spline(SplineBy { nodes: wavy(), ends: SplineEnds::Closed })))[0];
    let mut op = offset_left(sketch, vec![spline], 5.0);
    op.side = bench
        .doc(|doc| offset_side(doc, &bench.sketch_held(sketch), &op, Point2::ORIGIN))
        .expect("a side toward the centre");
    bench.run(&OpRequest::Sketch(SketchOp::Offset(op)));
    let held = bench.sketch_held(sketch);
    let source = held.entities.get(spline).and_then(|e| held.curve(e)).expect("the spline stays");
    let pieces = held.entities.iter().filter(|e| e.id != spline && held.curve(e).is_some()).count();
    let outer: Vec<_> = held.contours.iter().filter(|c| c.boundary.contains(&spline)).map(|c| c.id).collect();
    assert!(pieces > 0 && outer.len() == 1, "GUARD: the spline is not offset into a ring");
    let mut faults = Vec::new();
    let start = Instant::now();
    let node = made_node(&mut bench, prism(outer, Extent::Length { value: Value::literal(10.0) }, Combine::NewBody));
    bench.settle();
    let extruded = start.elapsed();
    if qymcad_math::work::measures_time() && extruded > EXTRUDED_IN {
        faults.push(format!("the ring was pushed in {extruded:?}, budget {EXTRUDED_IN:?}"));
    }
    let ring = part_holds(&bench);
    if ring.faces != pieces + 3 {
        faults.push(format!(
            "the ring is {} faces, not the spline, the {pieces} curves of its copy and two ends",
            ring.faces
        ));
    }
    let on_spline = |at: qymcad_math::Point3| {
        let flat = Point2 { x: at.x, y: at.y };
        source.nearest(flat).point.distance(flat) < 0.05
    };
    let rim: Vec<_> = bench
        .body(node)
        .built
        .edges()
        .iter()
        .filter(|e| e.middle.z > 9.9 && on_spline(e.middle))
        .map(|e| bench.pick(node, e.name))
        .collect();
    assert!(!rim.is_empty(), "no edge of the top lies along the spline");
    let rounding = FeatureKind::Fillet(FilletFeature {
        legs: qymcad_doc::FilletLegs::Equal,
        counted_from: Vec::new(),
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        source: Bench::body_ref(node),
        edges: TopoRef::picks(rim),
        radius: Value::literal(1.0),
        at_vertices: Vec::new(),
        edge_radii: Vec::new(),
        along: Vec::new(),
        transition: qymcad_doc::FilletTransition::Smooth,
        reach: qymcad_doc::EdgeReach::TangentChain,
        corner: qymcad_doc::FilletCorner::Ball,
        by: qymcad_doc::FilletBy::Radius,
        section: qymcad_doc::FilletSection::Circular,
        tangency: Value::literal(1.0),
        overflow: qymcad_doc::BlendOverflow::KeepEdge,
    });
    let start = Instant::now();
    let came = make(&mut bench, rounding);
    let rounded = start.elapsed();
    if !matches!(came, Came::Built(_)) {
        faults.push(format!("the edge along the spline did not round: {came:?}"));
    }
    if qymcad_math::work::measures_time() && rounded > ROUNDED_IN {
        faults.push(format!("the edge was rounded in {rounded:?}, budget {ROUNDED_IN:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
