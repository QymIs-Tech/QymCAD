//! A DATUM OR A SKETCH DELETED TAKES ITS DEPENDENTS ONLY WHEN ASKED: a datum plane deleted with what depends on it
//! takes the sketch on it and the body of that sketch, deleted alone it leaves them red; a datum axis deleted alone
//! leaves the ring of copies about it red, with its dependents it takes the ring; a sketch deleted with its dependents
//! takes the body pushed from it; a plane, an axis and a point deleted are gone from the document; a plane offset from
//! another follows it wherever it moves. Deleted alone, what read the
//! datum stays and turns red with its reason, rather than fall back onto another axis; both say the datum is gone, not
//! that it is not placed. A body deleted alone from under a rounding leaves no body of it derived and the rounding red:
//! a body is derived and never kept apart from its node, so nothing of it is left to prune. A
//! plane from a face of a block and an axis from the round face of a cylinder go red when their body is deleted alone,
//! rather than standing green where the face was. A sketch
//! on a face of a body deleted alone stands where the face was, marked (`delete_neighbours.rs`).

use qymcad_doc::{
    AnyId, ArrayAxis, AxisDef, BasePlane, CircularArrayFeature, Combine, DatumNumber, DatumValue, Extent, FeatureKind,
    Id, Node, OffsetBase, PlaneRec, PointDef, RefusalPlace, SketchRec, Target, Value, ValueInput, ValueKey,
};
use qymcad_math::{Point2, Point3, Vec2};
use qymcad_ops::{Cascade, DatumShape, SketchSeat};
use qymcad_rebuild::{DatumPlace, RebuildRefusal};

use crate::bench::{Bench, Rect, datum, plane_from, plane_made};
use crate::kit::{SAME, contours_of, deleted, made_node, prism, red, refusal_of, xyz};

/// A plane 20 off XY, a sketch of a square on it and the body pushed 5 from it.
struct OnPlane {
    plane: Id<PlaneRec>,
    sketch: Id<SketchRec>,
    body: Id<Node>,
}

fn on_plane(bench: &mut Bench) -> OnPlane {
    let made = bench.run(&datum(bench, plane_from(OffsetBase::World(BasePlane::Xy), 20.0)));
    let plane = plane_made(&made).expect("a plane");
    let sketch = bench.sketch_on(SketchSeat::Datum(plane));
    bench.rect(sketch, Rect { centre: Point2::ORIGIN, half: Vec2 { x: 5.0, y: 5.0 } });
    let five = Extent::Length { value: Value::literal(5.0) };
    let body = made_node(bench, prism(contours_of(bench, sketch), five, Combine::NewBody));
    bench.settle();
    OnPlane { plane, sketch, body }
}

/// Whether the document of `bench` holds what `ask` asks.
fn holds(bench: &Bench, ask: impl Fn(qymcad_doc::DocView<'_>) -> bool) -> bool {
    ask(bench.session.read().doc())
}

#[test]
fn a_plane_deleted_takes_its_sketch_and_body_with_its_dependents_and_alone_leaves_the_sketch_standing_marked() {
    let mut faults = Vec::new();
    let mut bench = Bench::new("ported-delete-plane-cascade");
    let built = on_plane(&mut bench);
    deleted(&mut bench, AnyId::Plane(built.plane), Cascade::WithDependents);
    if holds(&bench, |doc| doc.plane(built.plane).is_some()) {
        faults.push(String::from("with its dependents, the plane stays"));
    }
    if holds(&bench, |doc| doc.sketch(built.sketch).is_some()) {
        faults.push(String::from("with its dependents, the sketch on the plane stays"));
    }
    if holds(&bench, |doc| doc.node(built.body).is_some()) {
        faults.push(String::from("with its dependents, the body of the sketch stays"));
    }
    let mut bench = Bench::new("ported-delete-plane-alone");
    let built = on_plane(&mut bench);
    deleted(&mut bench, AnyId::Plane(built.plane), Cascade::Alone);
    if holds(&bench, |doc| doc.plane(built.plane).is_some()) {
        faults.push(String::from("alone, the plane stays"));
    }
    if !holds(&bench, |doc| doc.sketch(built.sketch).is_some()) {
        faults.push(String::from("alone, the sketch on the plane went too"));
    }
    // a sketch does not depend on the history: its plane gone, it stands where it stood, marked, and what is built of
    // it builds
    if red(&bench, built.body) {
        faults.push(String::from("alone, the body of the sketch on the plane is red"));
    }
    let sketch_node = node_of(&bench, AnyId::Sketch(built.sketch));
    let marked = bench
        .session
        .read()
        .derived()
        .node(sketch_node)
        .is_some_and(|node| node.notes.contains(&qymcad_rebuild::NodeNote::SeatLost));
    if !marked {
        faults.push(format!(
            "alone, the sketch on the plane is not marked as standing where it stood: {:?}",
            refusal_of(&bench, sketch_node)
        ));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A block of 10 pushed from a square at (20, 0), and a ring of four of its copies about a datum axis along Z.
struct Ring {
    axis: Id<qymcad_doc::AxisRec>,
    ring: Id<Node>,
}

fn ring(bench: &mut Bench) -> Ring {
    let sketch = bench.sketch();
    bench.rect(sketch, Rect { centre: Point2 { x: 20.0, y: 0.0 }, half: Vec2 { x: 5.0, y: 5.0 } });
    let ten = Extent::Length { value: Value::literal(10.0) };
    let block = made_node(bench, prism(contours_of(bench, sketch), ten, Combine::Add(Target::PartBody)));
    let along_z = AxisDef::Manual {
        origin: Box::new(xyz(Point3::ORIGIN)),
        direction: Box::new(xyz(Point3 { x: 0.0, y: 0.0, z: 1.0 })),
    };
    let made = bench.run(&datum(bench, DatumShape::Axis(along_z)));
    let axis = made.iter().find_map(|id| if let AnyId::Axis(a) = id { Some(*a) } else { None }).expect("an axis");
    let ring = made_node(
        bench,
        FeatureKind::CircularArray(CircularArrayFeature {
            keeps: qymcad_doc::ArrayKeeps::United,
            features: Vec::new(),
            source: Bench::body_ref(block),
            count: Value::literal(4.0),
            angle: Value::literal(360.0),
            axis: ArrayAxis::Datum(axis),
        }),
    );
    bench.settle();
    Ring { axis, ring }
}

#[test]
fn an_axis_deleted_alone_leaves_its_ring_red_and_with_its_dependents_takes_it() {
    let mut faults = Vec::new();
    let mut bench = Bench::new("ported-delete-axis-alone");
    let built = ring(&mut bench);
    if red(&bench, built.ring) {
        faults.push(String::from("GUARD: the ring about the axis is red before the delete"));
    }
    deleted(&mut bench, AnyId::Axis(built.axis), Cascade::Alone);
    let said = refusal_of(&bench, built.ring);
    let gone = RebuildRefusal::InputGone { input: AnyId::Axis(built.axis) };
    if said != Some(gone.at(RefusalPlace::Record(AnyId::Axis(built.axis)))) {
        faults.push(format!("the axis deleted alone, the ring about it does not say the axis is gone: {said:?}"));
    }
    let mut bench = Bench::new("ported-delete-axis-cascade");
    let built = ring(&mut bench);
    deleted(&mut bench, AnyId::Axis(built.axis), Cascade::WithDependents);
    if holds(&bench, |doc| doc.node(built.ring).is_some()) {
        faults.push(String::from("the axis deleted with its dependents, the ring stays"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_sketch_deleted_with_its_dependents_takes_the_body_pushed_from_it() {
    let mut bench = Bench::new("ported-delete-sketch-cascade");
    let built = on_plane(&mut bench);
    deleted(&mut bench, AnyId::Sketch(built.sketch), Cascade::WithDependents);
    assert!(!holds(&bench, |doc| doc.sketch(built.sketch).is_some()), "the sketch stays");
    assert!(!holds(&bench, |doc| doc.node(built.body).is_some()), "the body pushed from the sketch stays");
    assert!(holds(&bench, |doc| doc.plane(built.plane).is_some()), "the plane under the sketch went too");
}

#[test]
fn a_plane_an_axis_and_a_point_deleted_are_gone_from_the_document() {
    let mut bench = Bench::new("ported-delete-datums");
    let plane =
        plane_made(&bench.run(&datum(&bench, plane_from(OffsetBase::World(BasePlane::Xy), 7.0)))).expect("a plane");
    let along_x = AxisDef::Manual {
        origin: Box::new(xyz(Point3::ORIGIN)),
        direction: Box::new(xyz(Point3 { x: 1.0, y: 0.0, z: 0.0 })),
    };
    let made = bench.run(&datum(&bench, DatumShape::Axis(along_x)));
    let axis = made.iter().find_map(|id| if let AnyId::Axis(a) = id { Some(*a) } else { None }).expect("an axis");
    let made =
        bench.run(&datum(&bench, DatumShape::Point(PointDef::Manual { at: xyz(Point3 { x: 1.0, y: 2.0, z: 3.0 }) })));
    let point = made.iter().find_map(|id| if let AnyId::Point(p) = id { Some(*p) } else { None }).expect("a point");
    for item in [AnyId::Plane(plane), AnyId::Axis(axis), AnyId::Point(point)] {
        deleted(&mut bench, item, Cascade::Alone);
    }
    assert!(!holds(&bench, |doc| doc.plane(plane).is_some()), "the plane deleted stays");
    assert!(!holds(&bench, |doc| doc.axis(axis).is_some()), "the axis deleted stays");
    assert!(!holds(&bench, |doc| doc.point(point).is_some()), "the point deleted stays");
    let places = bench.derived().datums().len();
    assert_eq!(places, 0, "a datum deleted is still placed: {places} places");
}

#[test]
fn a_plane_offset_from_another_follows_it_wherever_it_moves() {
    let mut bench = Bench::new("ported-datum-on-datum");
    let base = plane_made(&bench.run(&datum(&bench, plane_from(OffsetBase::World(BasePlane::Xy), 10.0))))
        .expect("the base plane");
    let child =
        plane_made(&bench.run(&datum(&bench, plane_from(OffsetBase::Plane(base), 5.0)))).expect("the plane off it");
    let offset = ValueKey::Datum(DatumValue::Plane { datum: base, field: DatumNumber::Offset });
    let _set = bench.set(offset, ValueInput::Literal(20.0));
    bench.settle();
    let at = bench.derived().datums().get(&AnyId::Plane(child)).copied();
    assert!(
        matches!(at, Some(DatumPlace::Plane(stands)) if (stands.frame.origin.z - 25.0).abs() < SAME),
        "the plane 5 off a base moved to 20 stands at {at:?}, not 25"
    );
}

#[test]
fn a_body_deleted_alone_leaves_nothing_of_it_and_its_rounding_red() {
    let mut bench = Bench::new("ported-delete-base-alone");
    let base = bench.box_primitive(crate::bench::Block {
        size: qymcad_math::Vec3 { x: 10.0, y: 10.0, z: 10.0 },
        at: qymcad_math::Vec3::ZERO,
        combine: Combine::NewBody,
    });
    let edge = bench.edges_at(base, 10.0).into_iter().next().expect("a top edge");
    let spec = FeatureKind::Fillet(qymcad_doc::FilletFeature {
        legs: qymcad_doc::FilletLegs::Equal,
        counted_from: Vec::new(),
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        source: Bench::body_ref(base),
        edges: qymcad_doc::TopoRef::picks(vec![bench.pick(base, edge)]),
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
    let rounding = made_node(&mut bench, spec);
    bench.settle();
    assert!(!red(&bench, rounding), "GUARD: the rounding is red before the delete");
    deleted(&mut bench, AnyId::Node(base), Cascade::Alone);
    let left = bench.derived().bodies().keys().filter(|key| key.node == base).count();
    assert_eq!(left, 0, "{left} bodies of the node deleted are still derived");
    assert!(holds(&bench, |doc| doc.node(rounding).is_some()), "the rounding went with its base");
    assert!(red(&bench, rounding), "the rounding stands on nothing and is not red");
}

/// The node of the datum or the sketch `item` in the timeline.
fn node_of(bench: &Bench, item: AnyId) -> Id<Node> {
    bench.doc(|doc| qymcad_doc::node_holding(doc, item).map(|node| node.id)).expect("the node of the item")
}

/// A DATUM ON A BODY DELETED ALONE STANDS WHERE IT STOOD, MARKED AS A SUPPORT LOST: a plane 5 above the top of a block
/// and an axis on the side of a cylinder, the block and the cylinder deleted alone - both datums stand built at their
/// last places, marked ([`qymcad_rebuild::NodeNote::SeatLost`]), not refused: a datum is no step of the history.
#[test]
fn a_datum_on_a_body_deleted_alone_stands_where_it_stood_marked_lost() {
    let mut bench = Bench::new("ported-datum-on-deleted-body");
    let block = bench.box_primitive(crate::bench::Block {
        size: qymcad_math::Vec3 { x: 40.0, y: 30.0, z: 10.0 },
        at: qymcad_math::Vec3::ZERO,
        combine: Combine::NewBody,
    });
    let top = crate::kit::face_facing(&bench, crate::bench::UP);
    let plane = plane_made(&bench.run(&datum(&bench, plane_from(OffsetBase::Face(top), 5.0)))).expect("a plane");
    let tube = made_node(
        &mut bench,
        FeatureKind::Primitive(qymcad_doc::PrimitiveFeature {
            shape: qymcad_doc::PrimitiveShape::Cylinder { radius: Value::literal(5.0), height: Value::literal(20.0) },
            placement: qymcad_math::Placement::shift(qymcad_math::Vec3 { x: 100.0, y: 0.0, z: 0.0 }),
            combine: Combine::NewBody,
        }),
    );
    bench.settle();
    let side = *bench.body(tube).kinds.axes().keys().next().expect("the round face of the cylinder");
    let from_face = AxisDef::FromFace {
        face: qymcad_doc::TopoRef::one(bench.pick(tube, side)),
        body: qymcad_doc::DatumBody::OfPart,
    };
    let made = bench.run(&datum(&bench, DatumShape::Axis(from_face)));
    let axis = made.iter().find_map(|id| if let AnyId::Axis(a) = id { Some(*a) } else { None }).expect("an axis");
    bench.settle();
    let plane_node = node_of(&bench, AnyId::Plane(plane));
    let axis_node = node_of(&bench, AnyId::Axis(axis));
    assert!(!red(&bench, plane_node) && !red(&bench, axis_node), "GUARD: a datum on its body is red before the delete");
    deleted(&mut bench, AnyId::Node(block), Cascade::Alone);
    deleted(&mut bench, AnyId::Node(tube), Cascade::Alone);
    let stands_lost = |node: Id<Node>| {
        bench.derived().node(node).is_some_and(|n| {
            n.outcome == qymcad_rebuild::NodeOutcome::Built && n.notes.contains(&qymcad_rebuild::NodeNote::SeatLost)
        })
    };
    let mut faults = Vec::new();
    if !stands_lost(plane_node) {
        faults.push("the plane from the face of the deleted block is not standing marked lost");
    }
    if !stands_lost(axis_node) {
        faults.push("the axis from the face of the deleted cylinder is not standing marked lost");
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A SKETCH WHOSE SUPPORT IS GONE IS GIVEN A PLANE WHERE IT STANDS: a plane 20 above XY, a sketch on it with a square
/// pushed 5, the plane deleted alone - the sketch stands where it stood, marked; "a plane where it stands" asked - a
/// datum plane is made, the sketch seated on it, no longer marked, standing where it stood (its frame as before), its
/// body still built; one undo gives back the sketch marked on no plane. The plane is shifted along itself and the
/// sketch shifted and turned on it before, so its place is not the one a new sketch on a plane takes. Reported
/// behaviour: a sketch whose support was gone could only stand marked.
#[test]
fn a_sketch_whose_support_is_gone_is_given_a_plane_where_it_stands() {
    let mut faults = Vec::new();
    let mut bench = Bench::new("sketch-plane-where-it-stands");
    let built = on_plane(&mut bench);
    for (field, number) in [(DatumNumber::ShiftX, 30.0), (DatumNumber::ShiftY, -20.0)] {
        let key = ValueKey::Datum(DatumValue::Plane { datum: built.plane, field });
        assert!(matches!(bench.set(key, ValueInput::Literal(number)), qymcad_session::OpOutcome::Done { .. }));
    }
    let shifted = qymcad_ops::SketchOrigin {
        sketch: built.sketch,
        at: Point2 { x: 3.0, y: 4.0 },
        turn: qymcad_math::Angle::degrees(30.0),
    };
    let _moved = bench.run(&qymcad_ops::OpRequest::Sketch(qymcad_ops::SketchOp::SetOrigin(shifted)));
    bench.settle();
    let frame_of = |bench: &Bench| bench.session.read().derived().sketch(built.sketch).map(|derived| derived.frame);
    let before = frame_of(&bench);
    deleted(&mut bench, AnyId::Plane(built.plane), Cascade::Alone);
    let sketch_node = node_of(&bench, AnyId::Sketch(built.sketch));
    let marked = |bench: &Bench| {
        bench
            .session
            .read()
            .derived()
            .node(sketch_node)
            .is_some_and(|node| node.notes.contains(&qymcad_rebuild::NodeNote::SeatLost))
    };
    if !marked(&bench) {
        faults.push("GUARD the sketch whose plane went is marked".to_owned());
    }
    let made = bench.run(&qymcad_ops::OpRequest::Sketch(qymcad_ops::SketchOp::PlaneWhereItStands(built.sketch)));
    bench.settle();
    let plane = plane_made(&made);
    let seated = holds(&bench, |doc| {
        plane.is_some_and(|plane| {
            doc.sketch(built.sketch).is_some_and(|s| s.plane == qymcad_doc::SketchPlane::Datum(plane))
        })
    });
    if !seated {
        faults.push(format!("no plane made and the sketch seated on it: made {made:?}"));
    }
    if marked(&bench) {
        faults.push("the sketch on its own plane is still marked".to_owned());
    }
    let after = frame_of(&bench);
    let same = before.is_some_and(|was| {
        after.is_some_and(|now| was.origin.distance(now.origin) < 1e-6 && (was.x.get() - now.x.get()).length() < 1e-9)
    });
    if !same {
        faults.push(format!("the sketch moved: {before:?} -> {after:?}"));
    }
    if red(&bench, built.body) {
        faults.push("the body of the sketch is red".to_owned());
    }
    bench.undo_steps(1);
    bench.settle();
    if !marked(&bench) {
        faults.push("one undo did not give back the sketch marked".to_owned());
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
