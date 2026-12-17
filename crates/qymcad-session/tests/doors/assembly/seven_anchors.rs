//! EVERY JOINT KIND ON EVERY ONE OF THE SEVEN ANCHORS OF A REAL PART: two plates 40 x 40 x 20 with a through bore of 20,
//! built by the kernel, the first grounded at the origin and the second at x = 100, joined by each of the eight kinds
//! on each of the seven anchors a connector stands on - the part origin, a base plane, the flat top, the round wall of
//! the bore, an upright straight edge, the round rim of the bore, and a vertex. For every pair: the joint is no
//! fault; the second part keeps exactly the freedoms its kind leaves; a solve again moves it by nothing; with its
//! first travel driven 10, the part runs exactly 10 along the axis of its anchor or across it, as its kind runs; with every
//! freedom driven to 0, the joint deleted, the part pushed away and the same joint laid again, it comes back to where
//! it stood and turned as it was - a parallel joint, which holds a direction only, to the turn alone.

use qymcad_doc::{
    AnchorEnd, BasePlane, Combine, ContourClosure, Extent, FeatureKind, Node, PrismFeature, Target, TopoRef, Value,
};
use qymcad_math::{Point2, Vec3};
use qymcad_mesh::EdgeShape;
use qymcad_ops::{CircleBy, PlaceComponent, RectBy, Shape, Spot};
use qymcad_rebuild::BodyKey;

use super::*;
use crate::bench::UP;

/// A kind and the freedoms it leaves.
struct Promise {
    kind: JointKind,
    freedom: u32,
}

const KINDS: [Promise; 8] = [
    Promise { kind: JointKind::Rigid, freedom: 0 },
    Promise { kind: JointKind::Revolute, freedom: 1 },
    Promise { kind: JointKind::Slider, freedom: 1 },
    Promise { kind: JointKind::Cylindrical, freedom: 2 },
    Promise { kind: JointKind::Ball, freedom: 3 },
    Promise { kind: JointKind::Planar, freedom: 3 },
    Promise { kind: JointKind::PinSlot, freedom: 2 },
    // a parallel joint holds a direction only
    Promise { kind: JointKind::Parallel, freedom: 4 },
];

/// The seven anchors.
#[derive(Clone, Copy, Debug)]
enum Anchor {
    Origin,
    BasePlane,
    FlatFace,
    RoundFace,
    StraightEdge,
    RoundEdge,
    Vertex,
}

const ANCHORS: [Anchor; 7] = [
    Anchor::Origin,
    Anchor::BasePlane,
    Anchor::FlatFace,
    Anchor::RoundFace,
    Anchor::StraightEdge,
    Anchor::RoundEdge,
    Anchor::Vertex,
];

/// A plate 40 x 40 x 20 with a through bore of 20 at its middle, built in `part`; answers its node.
fn plate(bench: &mut Bench, part: Id<ComponentRec>) -> Id<Node> {
    bench.enter(part);
    let sketch = bench.sketch();
    let _square = bench.draw(
        sketch,
        Shape::Rect(RectBy::Corners { first: Spot::At(Point2::ORIGIN), opposite: Point2 { x: 40.0, y: 40.0 } }),
    );
    let _bore = bench.draw(
        sketch,
        Shape::Circle(CircleBy::Centre {
            centre: Spot::At(Point2 { x: 20.0, y: 20.0 }),
            rim: Point2 { x: 30.0, y: 20.0 },
        }),
    );
    let held = bench.sketch_held(sketch);
    let outer =
        held.contours.iter().filter(|c| c.closure == ContourClosure::Closed && c.parent.is_none()).map(|c| c.id);
    let node = bench.feature(FeatureKind::Prism(PrismFeature {
        faces: Vec::new(),
        profiles: outer.collect(),
        extent: Extent::Length { value: Value::literal(20.0) },
        combine: Combine::Add(Target::PartBody),
    }));
    bench.in_root();
    bench.settle();
    node
}

/// The anchor `anchor` of the plate of `node`, found in the geometry the kernel built.
fn anchor_of(bench: &Bench, node: Id<Node>, anchor: Anchor) -> Option<ConnectorAnchor> {
    let key = BodyKey::own(node);
    let body = Bench::body_ref(node);
    let edge_ref = |name: qymcad_doc::NameId| TopoRef::one(bench.pick(node, name));
    let built = &bench.body(node).built;
    let straight = built.edges().iter().find(|e| e.is_straight() && e.tangent.get().z.abs() > 0.99);
    let round = built.edges().iter().find(|e| matches!(e.shape, EdgeShape::Circular(_)));
    Some(match anchor {
        Anchor::Origin => ConnectorAnchor::Origin,
        Anchor::BasePlane => ConnectorAnchor::BasePlane(BasePlane::Xy),
        Anchor::FlatFace => bench.face_anchor(key, bench.face_towards(node, UP)),
        Anchor::RoundFace => bench.face_anchor(key, *bench.body(node).kinds.axes().keys().next()?),
        Anchor::StraightEdge => ConnectorAnchor::EdgeMiddle { body, edge: edge_ref(straight?.name) },
        Anchor::RoundEdge => ConnectorAnchor::EdgeMiddle { body, edge: edge_ref(round?.name) },
        Anchor::Vertex => ConnectorAnchor::Vertex { body, edge: edge_ref(straight?.name), end: AnchorEnd::Start },
    })
}

/// Two plates, the first grounded at the origin, the second at x = 100, and their nodes.
struct Plates {
    first: Id<ComponentRec>,
    second: Id<ComponentRec>,
    first_node: Id<Node>,
    second_node: Id<Node>,
}

fn plates(bench: &mut Bench) -> Plates {
    let first = bench.part();
    let first_node = plate(bench, first);
    let second = bench.new_part(Placement::shift(Vec3 { x: 100.0, y: 0.0, z: 0.0 }));
    let second_node = plate(bench, second);
    bench.ground(first);
    bench.settle();
    Plates { first, second, first_node, second_node }
}

/// The joint of `kind` between the plates on `anchor` of each; `None` where an anchor is not found.
fn joint_on(bench: &mut Bench, plates: &Plates, kind: JointKind, anchor: Anchor) -> Option<Id<JointRec>> {
    let first = anchor_of(bench, plates.first_node, anchor)?;
    let second = anchor_of(bench, plates.second_node, anchor)?;
    let joint = NewJoint {
        kind,
        first: connector_on(plates.first, first),
        second: connector_on(plates.second, second),
        hold: JointHold::Align,
        scope: JointScope::Local,
        slide: qymcad_doc::Axis3::Z,
    };
    let made = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
    bench.settle();
    made.iter().find_map(|id| if let AnyId::Joint(j) = id { Some(*j) } else { None })
}

/// Which way a travel of a kind runs against the axis of its anchor - Z for every anchor of the plate but the vertex:
/// the normal of the top and of the base plane, the axis of the bore and of its rim, the upright edge.
#[derive(Clone, Copy, Debug)]
enum Way {
    /// Along the axis: a slider and a cylindrical joint, a pin through a plate on a flat face too.
    Along,
    /// Across it: a planar joint within its plane, a pin slot along the slot and not along the pin.
    Across,
    /// A vertex is a point and gives no axis of its own: the travel runs 10, whichever way.
    Unsaid,
}

fn way_of(kind: JointKind, anchor: Anchor) -> Way {
    match anchor {
        Anchor::Vertex => Way::Unsaid,
        Anchor::Origin
        | Anchor::BasePlane
        | Anchor::FlatFace
        | Anchor::RoundFace
        | Anchor::StraightEdge
        | Anchor::RoundEdge => match kind {
            JointKind::Planar | JointKind::PinSlot => Way::Across,
            JointKind::Rigid
            | JointKind::Revolute
            | JointKind::Slider
            | JointKind::Cylindrical
            | JointKind::Ball
            | JointKind::Parallel => Way::Along,
        },
    }
}

/// The first travel of `joint`, if its kind has one, driven from 0 to 10: the second part runs exactly 10 the way its
/// kind runs on `anchor`.
fn travels(bench: &mut Bench, joint: Id<JointRec>, at: Travelled) -> Result<(), String> {
    let Some(slot) = first_travel(bench, joint).map(|h| h.slot) else { return Ok(()) };
    let key = ValueKey::Joint(JointValue { joint, slot, role: SlotRole::Drive });
    // a drive is where the slot stands, not a step from where the joint left it: read from 0
    let _rest = bench.set(key.clone(), ValueInput::Literal(0.0));
    bench.settle();
    let from = pose(bench, at.part).ok_or("driven 0, the second part is not placed")?.origin;
    let _out = bench.set(key, ValueInput::Literal(10.0));
    bench.settle();
    let out = pose(bench, at.part).ok_or("driven 10, the second part is not placed")?;
    let run = out.origin - from;
    let along = run.z.abs();
    let wrong = match way_of(at.kind, at.anchor) {
        Way::Along => (along - 10.0).abs() > 1e-6,
        Way::Across => along > 1e-6,
        Way::Unsaid => false,
    };
    if wrong || (run.length() - 10.0).abs() > 1e-6 {
        return Err(format!("driven 10 the travel ran {run:?}, not 10 {:?} the axis", way_of(at.kind, at.anchor)));
    }
    Ok(())
}

/// What a travel is checked against: the part it moves, the kind and the anchor.
#[derive(Clone, Copy)]
struct Travelled {
    part: Id<ComponentRec>,
    kind: JointKind,
    anchor: Anchor,
}

/// Every freedom of `joint` driven to 0.
fn pinned(bench: &mut Bench, joint: Id<JointRec>) {
    let slots: Vec<JointSlot> = handles(bench, joint).into_iter().map(|h| h.slot).collect();
    for slot in slots {
        let key = ValueKey::Joint(JointValue { joint, slot, role: SlotRole::Drive });
        let _driven = bench.set(key, ValueInput::Literal(0.0));
    }
    bench.settle();
}

/// Whether the joint of `promise` on `anchor` holds as it promises; what is wrong where it does not.
fn holds(promise: &Promise, anchor: Anchor) -> Result<(), String> {
    let mut bench = Bench::new(&format!("seven-anchors-{:?}-{anchor:?}", promise.kind));
    let plates = plates(&mut bench);
    let unplaced = || "the second part is not placed".to_owned();
    let joint =
        joint_on(&mut bench, &plates, promise.kind, anchor).ok_or("no anchor of the plate, or no joint laid")?;
    let faults = bench.session.faults();
    if !faults.is_empty() {
        return Err(format!("faults right after the joint is laid: {faults:?}"));
    }
    let freedom = bench.session.read().facts().freedom(plates.second);
    if freedom != Some(promise.freedom) {
        return Err(format!("the second part keeps {freedom:?} freedoms, not {}", promise.freedom));
    }
    let settled = pose(&bench, plates.second).ok_or_else(unplaced)?;
    bench.param("again", 1.0);
    bench.settle();
    let again = pose(&bench, plates.second).ok_or_else(unplaced)?;
    let creep = again.origin.distance(settled.origin);
    if creep > 1e-6 {
        return Err(format!("a solve again moved the part {creep:.2e} mm"));
    }
    travels(&mut bench, joint, Travelled { part: plates.second, kind: promise.kind, anchor })?;
    pinned(&mut bench, joint);
    let held = pose(&bench, plates.second).ok_or_else(unplaced)?;
    let _gone = bench.run(&OpRequest::Assembly(AssemblyOp::DeleteJoint(joint)));
    let away = Placement::shift(Vec3 { x: 70.0, y: -30.0, z: 45.0 });
    let _pushed = bench
        .run(&OpRequest::Assembly(AssemblyOp::Place(PlaceComponent { component: plates.second, placement: away })));
    bench.settle();
    let displaced = pose(&bench, plates.second).ok_or_else(unplaced)?;
    let joint = joint_on(&mut bench, &plates, promise.kind, anchor).ok_or("the joint not laid again")?;
    pinned(&mut bench, joint);
    let remade = pose(&bench, plates.second).ok_or_else(unplaced)?;
    if promise.kind != JointKind::Parallel {
        if remade.origin.distance(displaced.origin) < 1.0 {
            return Err("the joint laid again did not move the part pushed away".to_owned());
        }
        let drift = remade.origin.distance(held.origin);
        if drift > 1e-6 {
            return Err(format!("the same joint laid again took the part {drift:.2e} mm from where it stood"));
        }
    }
    let turn = remade.x.dot(held.x);
    if turn < 0.999 {
        return Err(format!("the same joint laid again turned the part: {:?} against {:?}", remade.x, held.x));
    }
    Ok(())
}

#[test]
fn every_kind_on_every_one_of_the_seven_anchors_holds() {
    let mut failures = Vec::new();
    for anchor in ANCHORS {
        for promise in &KINDS {
            if let Err(why) = holds(promise, anchor) {
                failures.push(format!("{:?} on {anchor:?}: {why}", promise.kind));
            }
        }
    }
    assert!(failures.is_empty(), "{} of 56:\n{}", failures.len(), failures.join("\n"));
}
