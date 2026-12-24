//! A DATUM STANDS WHERE ITS DEFINITION PUTS IT AND FOLLOWS WHAT IT IS BUILT ON: a plane 10 off XY tilted 90 deg about
//! X faces -Y at a height of 10, rebuilt twice alike, and tilted 90 deg about Y it faces +X, its turn of 30 deg turning
//! it on itself; a point at either end of an edge stands at that end, and at a vertex of a block follows the vertex
//! when the block grows; an axis along an upright edge
//! follows the edge's middle, and one along the side of a cylinder its centre when the circle moves; an axis through
//! two points runs from the first to the second and turns when the second moves.

use qymcad_doc::{
    AnyId, Axis3, AxisDef, BasePlane, DatumNumber, DatumValue, EntityKind, Id, NameId, Node, OffsetBase, PointDef,
    PointRec, TopoRef, ValueInput, ValueKey,
};
use qymcad_math::{Point2, Point3, Vec3};
use qymcad_ops::{DatumShape, DragPoints, OpRequest, SketchOp};
use qymcad_rebuild::DatumPlace;

use crate::bench::{Bench, Circle, datum, plane_from, plane_made};
use crate::kit::{SAME, transformed, xyz};

/// Where the datum `id` stands as derived now.
fn place_of(bench: &Bench, id: AnyId) -> Option<DatumPlace> {
    bench.session.read().derived().datums().get(&id).copied()
}

/// The record a step made that `pick` takes.
fn made_of<T>(made: &[AnyId], pick: fn(&AnyId) -> Option<T>) -> T {
    made.iter().find_map(pick).expect("a datum made")
}

#[test]
fn a_datum_plane_is_tilted_by_its_angles_through_the_point_it_stands_at() {
    let mut bench = Bench::new("ported-datum-follow-tilt");
    let plane =
        plane_made(&bench.run(&datum(&bench, plane_from(OffsetBase::World(BasePlane::Xy), 10.0)))).expect("a plane");
    let key = |field| ValueKey::Datum(DatumValue::Plane { datum: plane, field });
    let mut faults = Vec::new();
    let _tilted = bench.set(key(DatumNumber::TiltX), ValueInput::Literal(90.0));
    bench.settle();
    for pass in 0..2 {
        match place_of(&bench, AnyId::Plane(plane)) {
            Some(DatumPlace::Plane(qymcad_ops::PlacedPlane { frame, .. }))
                if (frame.normal().get() - Vec3 { x: 0.0, y: -1.0, z: 0.0 }).length() < SAME
                    && (frame.origin.z - 10.0).abs() < SAME => {}
            other => faults.push(format!("rebuild {pass}: tilted 90 about X the plane stands {other:?}")),
        }
        bench.session.rebuild_everything();
        bench.settle();
    }
    let _back = bench.set(key(DatumNumber::TiltX), ValueInput::Literal(0.0));
    let _about_y = bench.set(key(DatumNumber::TiltY), ValueInput::Literal(90.0));
    bench.settle();
    let unturned = match place_of(&bench, AnyId::Plane(plane)) {
        Some(DatumPlace::Plane(qymcad_ops::PlacedPlane { frame, .. })) => frame,
        other => panic!("the plane tilted about Y stands {other:?}"),
    };
    let _turn = bench.set(key(DatumNumber::Turn), ValueInput::Literal(30.0));
    bench.settle();
    match place_of(&bench, AnyId::Plane(plane)) {
        Some(DatumPlace::Plane(qymcad_ops::PlacedPlane { frame, .. })) => {
            let turned = frame.x.get().angle_to(unturned.x.get()).to_degrees();
            if (frame.normal().get() - Vec3 { x: 1.0, y: 0.0, z: 0.0 }).length() > SAME || (turned - 30.0).abs() > 1e-6
            {
                faults.push(format!("tilted 90 about Y and turned 30: {frame:?}, turned {turned} deg on itself"));
            }
        }
        other => faults.push(format!("the plane tilted about Y and turned stands {other:?}")),
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The name of the vertex at the top end of an upright edge of the own body of `node`, and where it stands.
struct Corner {
    name: NameId,
    at: Point3,
}

/// An upright edge and the vertices at its top and at its foot.
struct Upright {
    edge: NameId,
    top: Corner,
    foot: Corner,
}

/// The name the body gives its vertex at `at`, as the kernel named it.
fn vertex_at(body: &qymcad_rebuild::BodyDerived, at: Point3) -> NameId {
    body.vertices.iter().find(|v| v.at.distance(at) < SAME).map(|v| v.name).expect("a vertex there")
}

/// An upright edge of the own body of `node` and the vertex at its top.
fn upright_top(bench: &Bench, node: Id<Node>) -> Upright {
    let body = bench.body(node);
    let edge = body
        .built
        .edges()
        .iter()
        .find(|e| (e.start.z - e.end.z).abs() > 1.0 && (e.start.x - e.end.x).abs() < 1e-9)
        .cloned()
        .expect("an upright edge");
    let corner = |at: Point3| Corner { name: vertex_at(body, at), at };
    let [top, foot] = if edge.start.z < edge.end.z {
        [corner(edge.end), corner(edge.start)]
    } else {
        [corner(edge.start), corner(edge.end)]
    };
    Upright { edge: edge.name, top, foot }
}

#[test]
fn a_point_at_a_vertex_follows_the_vertex_when_its_block_grows() {
    let mut bench = Bench::new("ported-datum-follow-vertex");
    let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let Upright { top: corner, foot, .. } = upright_top(&bench, block);
    let point_at = |bench: &mut Bench, at: &Corner| {
        let vertex = TopoRef::one(bench.pick(block, at.name));
        let made = bench
            .run(&datum(bench, DatumShape::Point(PointDef::AtVertex { vertex, body: qymcad_doc::DatumBody::OfPart })));
        made_of(&made, |id| if let AnyId::Point(p) = id { Some(*p) } else { None })
    };
    let point = point_at(&mut bench, &corner);
    let at_foot = point_at(&mut bench, &foot);
    let mut faults = Vec::new();
    match place_of(&bench, AnyId::Point(at_foot)) {
        Some(DatumPlace::Point(p)) if p.distance(foot.at) < SAME => {}
        other => faults.push(format!("the point at the other end stands {other:?}, not at {:?}", foot.at)),
    }
    match place_of(&bench, AnyId::Point(point)) {
        Some(DatumPlace::Point(p)) if p.distance(corner.at) < SAME => {}
        other => faults.push(format!("the point stands {other:?}, not at the vertex {:?}", corner.at)),
    }
    bench.height(block, 15.0);
    bench.settle();
    let grown = Point3 { x: corner.at.x, y: corner.at.y, z: 15.0 };
    match place_of(&bench, AnyId::Point(point)) {
        Some(DatumPlace::Point(p)) if p.distance(grown) < SAME => {}
        other => faults.push(format!("the block grown to 15, the point stands {other:?}, not at {grown:?}")),
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn an_axis_along_an_edge_and_one_along_a_round_face_follow_what_they_stand_on() {
    let mut faults = Vec::new();
    let mut bench = Bench::new("ported-datum-follow-edge");
    let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let Upright { edge, top: corner, .. } = upright_top(&bench, block);
    let along = TopoRef::one(bench.pick(block, edge));
    let made = bench
        .run(&datum(&bench, DatumShape::Axis(AxisDef::FromEdge { edge: along, body: qymcad_doc::DatumBody::OfPart })));
    let axis = made_of(&made, |id| if let AnyId::Axis(a) = id { Some(*a) } else { None });
    bench.height(block, 20.0);
    bench.settle();
    let middle = Point3 { x: corner.at.x, y: corner.at.y, z: 10.0 };
    match place_of(&bench, AnyId::Axis(axis)) {
        Some(DatumPlace::Axis(line))
            if line.origin.distance(middle) < SAME && line.direction.get().z.abs() > 1.0 - SAME => {}
        other => {
            faults
                .push(format!("the block grown to 20, the axis of its edge stands {other:?}, not through {middle:?}"));
        }
    }
    let mut bench = Bench::new("ported-datum-follow-face");
    let sketch = bench.sketch();
    bench.circle(sketch, Circle { centre: Point2 { x: 4.0, y: 0.0 }, radius: 5.0 });
    let drum = bench.extrude(sketch, 10.0);
    bench.settle();
    let side = bench
        .body(drum)
        .built
        .faces()
        .iter()
        .map(|f| f.name)
        .find(|name| {
            bench
                .derived()
                .seen_place(qymcad_rebuild::BodyKey::own(drum), *name)
                .is_some_and(|seen| seen.way.is_none_or(|w| w.get().z.abs() < 0.5))
        })
        .expect("the side of the drum");
    let made = bench.run(&datum(
        &bench,
        DatumShape::Axis(AxisDef::FromFace {
            face: TopoRef::one(bench.pick(drum, side)),
            body: qymcad_doc::DatumBody::OfPart,
        }),
    ));
    let axis = made_of(&made, |id| if let AnyId::Axis(a) = id { Some(*a) } else { None });
    let held = bench.sketch_held(sketch);
    let centre = held
        .entities
        .iter()
        .find_map(|e| if let EntityKind::Circle { centre, .. } = e.kind { Some(centre) } else { None })
        .expect("the circle");
    bench.run(&OpRequest::Sketch(SketchOp::DragPoints(DragPoints {
        sketch,
        grip: vec![centre],
        to: Point2 { x: 9.0, y: 0.0 },
    })));
    bench.settle();
    match place_of(&bench, AnyId::Axis(axis)) {
        Some(DatumPlace::Axis(line))
            if (line.origin.x - 9.0).abs() < SAME
                && line.origin.y.abs() < SAME
                && line.direction.get().z.abs() > 1.0 - SAME => {}
        other => faults.push(format!("the circle moved to (9, 0), the axis of the drum stands {other:?}")),
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn an_axis_through_two_points_runs_from_the_first_and_turns_when_the_second_moves() {
    let mut bench = Bench::new("ported-datum-follow-two-points");
    let point = |bench: &mut Bench, at: Point3| -> Id<PointRec> {
        let made = bench.run(&datum(bench, DatumShape::Point(PointDef::Manual { at: xyz(at) })));
        made_of(&made, |id| if let AnyId::Point(p) = id { Some(*p) } else { None })
    };
    let from = point(&mut bench, Point3 { x: 1.0, y: 0.0, z: 0.0 });
    let to = point(&mut bench, Point3 { x: 1.0, y: 0.0, z: 10.0 });
    let made = bench.run(&datum(&bench, DatumShape::Axis(AxisDef::TwoPoints { from, to })));
    let axis = made_of(&made, |id| if let AnyId::Axis(a) = id { Some(*a) } else { None });
    let mut faults = Vec::new();
    match place_of(&bench, AnyId::Axis(axis)) {
        Some(DatumPlace::Axis(line))
            if line.origin.distance(Point3 { x: 1.0, y: 0.0, z: 0.0 }) < SAME
                && (line.direction.get().z - 1.0).abs() < SAME => {}
        other => faults.push(format!("the axis stands {other:?}, not from (1, 0, 0) along +Z")),
    }
    let at = |axis3| ValueKey::Datum(DatumValue::Point { datum: to, field: DatumNumber::At(axis3) });
    let _x = bench.set(at(Axis3::X), ValueInput::Literal(11.0));
    let _z = bench.set(at(Axis3::Z), ValueInput::Literal(0.0));
    bench.settle();
    match place_of(&bench, AnyId::Axis(axis)) {
        Some(DatumPlace::Axis(line)) if (line.direction.get().x - 1.0).abs() < SAME => {}
        other => faults.push(format!("the second point moved to (11, 0, 0), the axis stands {other:?}, not along +X")),
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A CUT ON A DATUM PLANE FOLLOWS THE PARAMETER BOTH READ: a parameter t = 6; a block 40 x 40 whose height is t; a
/// plane t above XY; a square of 10 on the plane cut 3 down. The floor of the cut stands at t - 3 = 3; t set to 10, the
/// plane stands at 10 and the floor at 7 - on one worker and on four.
#[test]
fn a_cut_on_a_datum_plane_follows_the_parameter_both_read() {
    let mut faults = Vec::new();
    for workers in [1, 4] {
        let mut bench = Bench::on(&format!("ported-datum-cut-{workers}"), qymcad_threads::ThreadCount::new(workers));
        bench.param("t", 6.0);
        let block = bench.block(Vec3 { x: 40.0, y: 40.0, z: 6.0 });
        let t = || ValueInput::of_text("t").expect("a formula");
        let height =
            ValueKey::Feature(qymcad_doc::FeatureValue { node: block, field: qymcad_doc::FeatureField::Distance });
        let _height = bench.set(height, t());
        let plane =
            plane_made(&bench.run(&datum(&bench, plane_from(OffsetBase::World(BasePlane::Xy), 6.0)))).expect("a plane");
        let _offset = bench.set(ValueKey::Datum(DatumValue::Plane { datum: plane, field: DatumNumber::Offset }), t());
        let sketch = bench.sketch_on(qymcad_ops::SketchSeat::Datum(plane));
        bench.square(sketch, 5.0);
        let cut = bench.prism(
            sketch,
            qymcad_doc::Extent::Length { value: qymcad_doc::Value::literal(-3.0) },
            qymcad_doc::Combine::Cut(qymcad_doc::Target::PartBody),
        );
        bench.settle();
        let floor_at = |bench: &Bench, z: f64| {
            let key = qymcad_rebuild::BodyKey::own(cut);
            let derived = bench.derived();
            bench.body(cut).built.faces().iter().any(|f| {
                derived.seen_place(key, f.name).is_some_and(|seen| {
                    seen.way.is_some_and(|w| w.get().z > 1.0 - SAME) && (seen.at.z - z).abs() < SAME
                })
            })
        };
        if !floor_at(&bench, 3.0) {
            faults.push(format!("{workers} workers, t = 6: no floor looking up at z = 3"));
        }
        bench.set_param("t", 10.0);
        bench.settle();
        match place_of(&bench, AnyId::Plane(plane)) {
            Some(DatumPlace::Plane(qymcad_ops::PlacedPlane { frame, .. })) if (frame.origin.z - 10.0).abs() < SAME => {}
            other => faults.push(format!("{workers} workers, t = 10: the plane stands {other:?}")),
        }
        if !floor_at(&bench, 7.0) {
            faults.push(format!("{workers} workers, t = 10: no floor looking up at z = 7"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// AN AXIS TAKEN FROM A LEVEL EDGE RUNS ALONG IT AT ONCE: on a block 20 x 20 x 10 an axis taken from the top edge of
/// its front stands, with no other edit after the step that made it, along X through (0, -10, 10) - not along the
/// world's Z an axis waiting for its rebuild would read.
#[test]
fn an_axis_taken_from_a_level_edge_runs_along_it_at_once() {
    let mut bench = Bench::new("ported-datum-axis-level-edge");
    let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let front = bench
        .body(block)
        .built
        .edges()
        .iter()
        .find(|e| (e.middle - Point3 { x: 0.0, y: -10.0, z: 10.0 }).length() < 1e-6)
        .map(|e| e.name)
        .expect("the top edge of the front");
    let along = TopoRef::one(bench.pick(block, front));
    let made = bench
        .run(&datum(&bench, DatumShape::Axis(AxisDef::FromEdge { edge: along, body: qymcad_doc::DatumBody::OfPart })));
    let axis = made_of(&made, |id| if let AnyId::Axis(a) = id { Some(*a) } else { None });
    match place_of(&bench, AnyId::Axis(axis)) {
        Some(DatumPlace::Axis(line))
            if line.direction.get().x.abs() > 1.0 - SAME
                && (line.origin.z - 10.0).abs() < SAME
                && (line.origin.y + 10.0).abs() < SAME => {}
        other => panic!("the axis of the level edge stands {other:?}, not along X through (0, -10, 10)"),
    }
}

/// A plate `width` x 40 x 12 from the origin, the two top edges meeting at its corner (`width`, 40, 12) rounded R1
/// and R2 at that corner; the sketch and the rounding.
struct Plate {
    sketch: Id<qymcad_doc::SketchRec>,
    rounding: Id<Node>,
}

fn rounded_plate(bench: &mut Bench, width: f64) -> Plate {
    let sketch = bench.sketch();
    bench.draw(
        sketch,
        qymcad_ops::Shape::Rect(qymcad_ops::RectBy::Corners {
            first: qymcad_ops::Spot::At(Point2::ORIGIN),
            opposite: Point2 { x: width, y: 40.0 },
        }),
    );
    let plate = bench.extrude(sketch, 12.0);
    bench.settle();
    let corner = Point3 { x: width, y: 40.0, z: 12.0 };
    let body = bench.body(plate);
    let edges: Vec<NameId> = body
        .built
        .edges()
        .iter()
        .filter(|e| {
            e.start.z > 11.0 && e.end.z > 11.0 && (e.start.distance(corner) < SAME || e.end.distance(corner) < SAME)
        })
        .map(|e| e.name)
        .collect();
    let vertex = vertex_at(body, corner);
    let rounding = bench.feature(qymcad_doc::FeatureKind::Fillet(qymcad_doc::FilletFeature {
        legs: qymcad_doc::FilletLegs::Equal,
        counted_from: Vec::new(),
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        overflow: qymcad_doc::BlendOverflow::KeepEdge,
        source: Bench::body_ref(plate),
        edges: TopoRef::picks(edges.into_iter().map(|e| bench.pick(plate, e)).collect()),
        radius: qymcad_doc::Value::literal(1.0),
        at_vertices: vec![qymcad_doc::VertexRadius {
            vertex: TopoRef::one(bench.pick(plate, vertex)),
            radius: qymcad_doc::Value::literal(2.0),
        }],
        edge_radii: Vec::new(),
        along: Vec::new(),
        transition: qymcad_doc::FilletTransition::Smooth,
        reach: qymcad_doc::EdgeReach::TangentChain,
        corner: qymcad_doc::FilletCorner::Ball,
        by: qymcad_doc::FilletBy::Radius,
        section: qymcad_doc::FilletSection::Circular,
        tangency: qymcad_doc::Value::literal(1.0),
    }));
    bench.settle();
    Plate { sketch, rounding }
}

/// A ROUNDING SIZED AT A VERTEX FOLLOWS THE VERTEX WHEN THE SKETCH IS STRETCHED: a plate 60 x 40 x 12, the top edges
/// meeting at its corner (60, 40) rounded R1 and R2 at that corner; the right side of its sketch moved to x = 80. The
/// rounding stands built and the body holds the volume of the same plate drawn 80 long and rounded the same at
/// (80, 40): the radius of 2 went with the corner.
#[test]
fn a_rounding_sized_at_a_vertex_follows_the_vertex_when_the_sketch_is_stretched() {
    let mut bench = Bench::new("ported-vertex-rounding-stretched");
    let plate = rounded_plate(&mut bench, 60.0);
    let held = bench.sketch_held(plate.sketch);
    let on_right =
        |p: &Id<qymcad_doc::SketchPointRec>| held.points.get(*p).is_some_and(|q| (q.at.x - 60.0).abs() < SAME);
    let right = held
        .entities
        .iter()
        .find(|e| matches!(e.kind, EntityKind::Line(l) if on_right(&l.start) && on_right(&l.end)))
        .map(|e| e.id)
        .expect("the right side");
    bench.run(&transformed(
        plate.sketch,
        vec![right],
        qymcad_ops::ItemTransform::Move { by: qymcad_math::Vec2 { x: 20.0, y: 0.0 } },
    ));
    bench.settle();
    let stretched = bench.part_volume(bench.part());
    let state = bench.state(plate.rounding);
    let mut fresh = Bench::new("ported-vertex-rounding-drawn-long");
    let _drawn = rounded_plate(&mut fresh, 80.0);
    let drawn = fresh.part_volume(fresh.part());
    assert!(
        matches!(state, Some(qymcad_rebuild::NodeOutcome::Built)) && (stretched - drawn).abs() < 1e-6 * drawn,
        "stretched to 80 the plate holds {stretched} ({state:?}), drawn 80 long {drawn}"
    );
}
