//! A connector stands where the geometry it is put on says: the centre of a flat face with that face's normal, the
//! middle of the axis of a round face with the axis for its normal.

use qymcad_doc::{
    AnchorEnd, Axis3, Combine, ConnectorField, ConnectorRec, ConnectorValue, FeatureKind, NameId, Node,
    PrimitiveFeature, PrimitiveShape, TopoRef, Value,
};
use qymcad_math::{Angle, Frame3, Point3, Rotation3, Unit3, Vec3};
use qymcad_mesh::EdgeShape;
use qymcad_rebuild::BodyKey;

use super::drives::front_edge;
use super::flip::block_in;
use super::*;
use crate::bench::{FRONT, UP};

/// Where a connector of its own is put: on what, of which part, and at which point of it.
struct PutOn {
    owner: Id<ComponentRec>,
    anchor: ConnectorAnchor,
    point: AttachPoint,
}

/// A connector of its own put as `on` says.
fn put(bench: &mut Bench, on: PutOn) -> Id<ConnectorRec> {
    let PutOn { owner, anchor, point } = on;
    made_connector(bench, NewConnector { point, ..of_its_own(owner, anchor) })
}

/// A connector of its own on `anchor` of `owner`: at the middle, facing as the anchor does, its secondary axis derived.
pub(crate) fn of_its_own(owner: Id<ComponentRec>, anchor: ConnectorAnchor) -> NewConnector {
    NewConnector {
        owner,
        anchor,
        point: AttachPoint::Middle,
        facing: ConnectorFacing::AsAnchor,
        secondary: SecondaryAxis::Derived,
        life: ConnectorLife::Standalone,
    }
}

/// The connector `new` made on its own, the derived data settled.
pub(crate) fn made_connector(bench: &mut Bench, new: NewConnector) -> Id<ConnectorRec> {
    let made = bench.run(&OpRequest::Assembly(AssemblyOp::AddConnector(new)));
    let connector =
        made.iter().find_map(|id| if let AnyId::Connector(c) = id { Some(*c) } else { None }).expect("a connector");
    bench.settle();
    connector
}

/// The frame `connector` stands in now.
pub(crate) fn frame_of(bench: &Bench, connector: Id<ConnectorRec>) -> Option<Frame3> {
    bench.session.read().facts().connector_frame(connector)
}

/// A connector of its own put as `on` says, and the frame it stands in.
fn frame_on(bench: &mut Bench, on: PutOn) -> Option<Frame3> {
    let connector = put(bench, on);
    frame_of(bench, connector)
}

/// Where a connector of the table should stand: its origin and its normal, either way along it.
struct Stands {
    name: &'static str,
    origin: Point3,
    normal: Unit3,
}

/// A flat face of the block the table puts a connector on: the way it faces, and where the connector should stand.
struct OnFlat {
    way: Vec3,
    stands: Stands,
}

/// A point of the round side of the cylinder a connector is put at, and the height it should stand at.
struct OnRound {
    point: AttachPoint,
    z: f64,
}

/// A cylinder of radius 5 and height `height` standing on the XY plane of `part` about its origin; answers its node.
fn cylinder_in(bench: &mut Bench, part: Id<ComponentRec>, height: f64) -> Id<Node> {
    bench.enter(part);
    let rod = bench.feature(FeatureKind::Primitive(PrimitiveFeature {
        shape: PrimitiveShape::Cylinder { radius: Value::literal(5.0), height: Value::literal(height) },
        placement: Placement::IDENTITY,
        combine: Combine::NewBody,
    }));
    bench.in_root();
    bench.settle();
    rod
}

/// Whether `frame` is what `want` says.
fn stands_as(frame: Option<Frame3>, want: &Stands) -> bool {
    frame.is_some_and(|f| {
        f.origin.distance(want.origin) < 1e-6 && f.normal().get().dot(want.normal.get()).abs() > 1.0 - 1e-9
    })
}

/// THE FRAME OF A CONNECTOR IS READ FROM THE GEOMETRY: on a block 20 x 20 x 10 standing on the table, a connector at
/// the centre of its top stands at (0, 0, 10) facing up and one at the centre of its front at (0, -10, 5) facing the
/// front; on a cylinder of radius 5 and height 10 in a part standing at x = 100, one on its round side stands at the
/// middle of its axis, (100, 0, 5) in the world, with the axis for its normal, and at its start and its end at the
/// heights 0 and 10; on a ball of 5 in a part at y = 100, one on its face stands at its centre.
#[test]
fn a_connector_stands_where_the_face_it_is_put_on_says() {
    let mut bench = Bench::new("connector-frames");
    let part = bench.part();
    let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let mut failures = Vec::new();
    let flat = [
        OnFlat {
            way: UP,
            stands: Stands { name: "the top", origin: Point3 { x: 0.0, y: 0.0, z: 10.0 }, normal: Unit3::Z },
        },
        OnFlat {
            way: FRONT,
            stands: Stands { name: "the front", origin: Point3 { x: 0.0, y: -10.0, z: 5.0 }, normal: Unit3::Y },
        },
    ];
    for OnFlat { way, stands } in flat {
        let anchor = bench.face_anchor(BodyKey::own(block), bench.face_towards(block, way));
        let frame = frame_on(&mut bench, PutOn { owner: part, anchor, point: AttachPoint::Middle });
        if !stands_as(frame, &stands) {
            failures.push(format!("{}: {frame:?}", stands.name));
        }
    }
    let round = bench.new_part(Placement::shift(Vec3 { x: 100.0, y: 0.0, z: 0.0 }));
    let rod = cylinder_in(&mut bench, round, 10.0);
    let round_side = [
        OnRound { point: AttachPoint::Middle, z: 5.0 },
        OnRound { point: AttachPoint::Start, z: 0.0 },
        OnRound { point: AttachPoint::End, z: 10.0 },
    ];
    for OnRound { point, z } in round_side {
        let anchor = round_face(&bench, rod);
        let frame = frame_on(&mut bench, PutOn { owner: round, anchor, point });
        let want = Stands { name: "the round side", origin: Point3 { x: 100.0, y: 0.0, z }, normal: Unit3::Z };
        if !stands_as(frame, &want) {
            failures.push(format!("{} at {point:?}: {frame:?}", want.name));
        }
    }
    let ball_part = bench.new_part(Placement::shift(Vec3 { x: 0.0, y: 100.0, z: 0.0 }));
    bench.enter(ball_part);
    let ball = bench.feature(FeatureKind::Primitive(PrimitiveFeature {
        shape: PrimitiveShape::Sphere { radius: Value::literal(5.0) },
        placement: Placement::IDENTITY,
        combine: Combine::NewBody,
    }));
    bench.in_root();
    let anchor = round_face(&bench, ball);
    let frame = frame_on(&mut bench, PutOn { owner: ball_part, anchor, point: AttachPoint::Middle });
    if !frame.is_some_and(|f| f.origin.distance(Point3 { x: 0.0, y: 100.0, z: 0.0 }) < 1e-6) {
        failures.push(format!("the ball: {frame:?}, not at its centre (0, 100, 0)"));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// THE FRAME OF A CONNECTOR ON AN EDGE IS READ FROM THE EDGE: on a block 40 x 30 x 10, a connector at the middle of
/// the top edge of its front stands at (0, -15, 10) along X, and a part held to it by a rigid joint at its origin
/// stands there too; one at either end of that edge stands at that end, (-20, -15, 10) or (20, -15, 10); on a
/// cylinder of radius 5 and height 10 in a part at x = 100, one on its top rim stands at the centre of the rim,
/// (100, 0, 10), its axis for its normal, not on the rim.
#[test]
fn a_connector_stands_where_the_edge_it_is_put_on_says() {
    let mut bench = Bench::new("connector-edge-frames");
    let part = bench.part();
    let block = block_in(&mut bench, part);
    let mut failures = Vec::new();
    let middle =
        Stands { name: "the middle of the edge", origin: Point3 { x: 0.0, y: -15.0, z: 10.0 }, normal: Unit3::X };
    let frame = {
        let anchor = front_edge(&bench, block);
        frame_on(&mut bench, PutOn { owner: part, anchor, point: AttachPoint::Middle })
    };
    if !stands_as(frame, &middle) {
        failures.push(format!("{}: {frame:?}", middle.name));
    }
    let held = bench.new_part(Placement::shift(Vec3 { x: 60.0, y: 40.0, z: 0.0 }));
    bench.ground(part);
    let joint = NewJoint {
        kind: JointKind::Rigid,
        first: connector_on(part, front_edge(&bench, block)),
        second: at_origin(held),
        hold: JointHold::Align,
        scope: JointScope::Local,
        slide: Axis3::Z,
    };
    let _joint = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
    bench.settle();
    match pose(&bench, held) {
        Some(p) if p.origin.distance(middle.origin) < 1e-6 => {}
        other => failures.push(format!("the part held to the middle of the edge stands {other:?}")),
    }
    let ConnectorAnchor::EdgeMiddle { body, edge } = front_edge(&bench, block) else { panic!("an edge anchor") };
    let mut ends = Vec::new();
    for end in [AnchorEnd::Start, AnchorEnd::Finish] {
        let anchor = ConnectorAnchor::Vertex { body, edge: edge.clone(), end };
        let frame = frame_on(&mut bench, PutOn { owner: part, anchor, point: AttachPoint::Middle });
        match frame {
            Some(f) => ends.push(f.origin),
            None => failures.push(format!("the {end:?} of the edge: no frame")),
        }
    }
    let corners = [Point3 { x: -20.0, y: -15.0, z: 10.0 }, Point3 { x: 20.0, y: -15.0, z: 10.0 }];
    let at_corners = |p: &Point3| corners.iter().any(|c| c.distance(*p) < 1e-6);
    if ends.len() != 2 || !ends.iter().all(at_corners) || ends[0].distance(ends[1]) < 1.0 {
        failures.push(format!("the ends of the edge stand at {ends:?}, not one at each of {corners:?}"));
    }
    let round = bench.new_part(Placement::shift(Vec3 { x: 100.0, y: 0.0, z: 0.0 }));
    let rod = cylinder_in(&mut bench, round, 10.0);
    let rim = bench
        .body(rod)
        .built
        .edges()
        .iter()
        .find(|e| matches!(e.shape, EdgeShape::Circular(_)) && e.middle.z > 5.0)
        .map(|e| e.name)
        .expect("the top rim of the cylinder");
    let anchor = ConnectorAnchor::EdgeMiddle { body: Bench::body_ref(rod), edge: TopoRef::one(bench.pick(rod, rim)) };
    let frame = frame_on(&mut bench, PutOn { owner: round, anchor, point: AttachPoint::Middle });
    let centre = Stands { name: "the top rim", origin: Point3 { x: 100.0, y: 0.0, z: 10.0 }, normal: Unit3::Z };
    if !stands_as(frame, &centre) {
        failures.push(format!("{}: {frame:?}", centre.name));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A shift of a connector along one of its own axes, mm.
pub(crate) struct Shift {
    pub(crate) axis: Axis3,
    pub(crate) by: f64,
}

/// A CONNECTOR SHIFTS ALONG ITS OWN AXES AND TURNS BY ANY ANGLE: a connector at the centre of the front of a block 40
/// x 30 x 10, whose axes are not the world's, shifted 3, 7 and 11 along its own X, Y and Z stands that far along
/// each of its own axes from where it stood; shifted back and its secondary axis turned 30 deg, its X stands 30 deg
/// from where it pointed, towards its Y, and its normal stays.
#[test]
fn a_connector_shifts_along_its_own_axes_and_turns_by_any_angle() {
    let mut bench = Bench::new("connector-shift-turn");
    let part = bench.part();
    let block = block_in(&mut bench, part);
    let anchor = bench.face_anchor(BodyKey::own(block), bench.face_towards(block, FRONT));
    let connector = put(&mut bench, PutOn { owner: part, anchor, point: AttachPoint::Middle });
    let first = frame_of(&bench, connector).expect("the connector placed");
    let key = |field| ValueKey::Connector(ConnectorValue { connector, field });
    let shifts =
        [Shift { axis: Axis3::X, by: 3.0 }, Shift { axis: Axis3::Y, by: 7.0 }, Shift { axis: Axis3::Z, by: 11.0 }];
    for shift in &shifts {
        let _shift = bench.set(key(ConnectorField::Offset(shift.axis)), ValueInput::Literal(shift.by));
    }
    bench.settle();
    let mut failures = Vec::new();
    let want = first.origin + first.x.get() * 3.0 + first.y.get() * 7.0 + first.normal().get() * 11.0;
    match frame_of(&bench, connector) {
        Some(f) if f.origin.distance(want) < 1e-6 => {}
        other => failures.push(format!("shifted 3, 7, 11 along its own axes: {other:?}, not at {want:?}")),
    }
    for shift in &shifts {
        let _back = bench.set(key(ConnectorField::Offset(shift.axis)), ValueInput::Literal(0.0));
    }
    let _turn = bench.set(key(ConnectorField::Turn), ValueInput::Literal(30.0));
    bench.settle();
    let cos = 30.0_f64.to_radians().cos();
    let sin = 30.0_f64.to_radians().sin();
    match frame_of(&bench, connector) {
        Some(f)
            if (f.x.get().dot(first.x.get()) - cos).abs() < 1e-9
                && (f.x.get().dot(first.y.get()) - sin).abs() < 1e-9
                && f.normal().get().dot(first.normal().get()) > 1.0 - 1e-9
                && f.origin.distance(first.origin) < 1e-6 => {}
        other => failures.push(format!("turned 30 deg: {other:?}, from {first:?}")),
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// The round face of the body of `node` - the side of a cylinder, the face of a ball - as a connector stands on it.
fn round_face(bench: &Bench, node: Id<Node>) -> ConnectorAnchor {
    // a face with no one normal: a ball has no axis the kernel answers, a cylinder and a cone have one
    let face: NameId = bench
        .body(node)
        .built
        .faces()
        .iter()
        .find(|f| f.face.normal().is_none())
        .map(|f| f.name)
        .expect("a round face");
    bench.face_anchor(BodyKey::own(node), face)
}

/// A point of both round sides a hinge is laid at, and where the long rod's origin then stands along Z.
struct Meet {
    point: AttachPoint,
    z: f64,
}

/// RODS OF DIFFERENT LENGTH MEET BY THE POINTS OF THEIR AXES ASKED: a rod 10 long grounded at the origin and one 140
/// long in a part at x = 60, both of radius 5 standing up from their origins, held by a hinge on their round sides.
/// At the middles, 5 and 70 up their axes, the long rod's origin stands 65 below the short one's; at their starts it
/// stands on it; at their ends, 10 and 140 up, 130 below - the middles of holes of different length are apart, their
/// ends are not.
#[test]
fn rods_of_different_length_meet_by_the_points_of_their_axes_asked() {
    let meets = [
        Meet { point: AttachPoint::Middle, z: -65.0 },
        Meet { point: AttachPoint::Start, z: 0.0 },
        Meet { point: AttachPoint::End, z: -130.0 },
    ];
    let mut failures = Vec::new();
    for meet in meets {
        let mut bench = Bench::new(&format!("rods-meet-{:?}", meet.point));
        let short = bench.part();
        let short_rod = cylinder_in(&mut bench, short, 10.0);
        let long = bench.new_part(Placement::shift(Vec3 { x: 60.0, y: 0.0, z: 0.0 }));
        let long_rod = cylinder_in(&mut bench, long, 140.0);
        bench.ground(short);
        let at = |owner, anchor| {
            ConnectorPick::New(NewConnector {
                owner,
                anchor,
                point: meet.point,
                facing: ConnectorFacing::AsAnchor,
                secondary: SecondaryAxis::Derived,
                life: ConnectorLife::OfJoint,
            })
        };
        let joint = NewJoint {
            kind: JointKind::Revolute,
            first: at(short, round_face(&bench, short_rod)),
            second: at(long, round_face(&bench, long_rod)),
            hold: JointHold::Align,
            scope: JointScope::Local,
            slide: Axis3::Z,
        };
        let _joint = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
        bench.settle();
        let want = Point3 { x: 0.0, y: 0.0, z: meet.z };
        match pose(&bench, long) {
            Some(p) if p.origin.distance(want) < 1e-6 => {}
            other => failures.push(format!("at the {:?} the long rod stands {other:?}, not at {want:?}", meet.point)),
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A CONNECTOR GOES WITH ITS TURNED PART: a block 40 x 30 x 10 in a part turned 90 deg about Z and shifted 5 along
/// Y, a connector at the centre of the block's face looking along its own X, (20, 0, 5) in the part: it stands at
/// (0, 25, 5) in the world, its normal along the world's Y - turned and moved with the part, not left in the part's
/// own space.
#[test]
fn a_connector_goes_with_its_turned_part() {
    let mut bench = Bench::new("connector-turned-part");
    let turned = Placement {
        rotation: Rotation3::about(Unit3::Z, Angle::degrees(90.0)),
        shift: Vec3 { x: 0.0, y: 5.0, z: 0.0 },
    };
    let part = bench.new_part(turned);
    let block = block_in(&mut bench, part);
    let anchor = bench.face_anchor(BodyKey::own(block), bench.face_towards(block, Vec3 { x: 1.0, y: 0.0, z: 0.0 }));
    let frame = frame_on(&mut bench, PutOn { owner: part, anchor, point: AttachPoint::Middle });
    let want =
        Stands { name: "the face of the turned part", origin: Point3 { x: 0.0, y: 25.0, z: 5.0 }, normal: Unit3::Y };
    assert!(stands_as(frame, &want), "{}: {frame:?}", want.name);
}

/// A CONNECTOR ON AN EDGE GOES WITH THE EDGE THROUGH AN EDIT ABOVE: a connector of its own at the middle of the top
/// edge of the front of a block 40 x 30 x 10; the block made 15 high, the connector stands at (0, -15, 15), still
/// along X - where one put on that edge afresh stands.
#[test]
fn a_connector_on_an_edge_goes_with_the_edge_through_an_edit_above() {
    let mut bench = Bench::new("connector-edge-edit-above");
    let part = bench.part();
    let block = block_in(&mut bench, part);
    let anchor = front_edge(&bench, block);
    let connector = put(&mut bench, PutOn { owner: part, anchor, point: AttachPoint::Middle });
    bench.height(block, 15.0);
    bench.settle();
    let want = Stands { name: "the front edge raised", origin: Point3 { x: 0.0, y: -15.0, z: 15.0 }, normal: Unit3::X };
    let frame = frame_of(&bench, connector);
    assert!(stands_as(frame, &want), "{}: {frame:?}", want.name);
}
