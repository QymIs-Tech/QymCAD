//! A joint on edges moves the part by the edges it stands on, not by the world's axes: a rigid joint on edges lines
//! the parts up by the faces beside the edges, and a slider runs along the edge it is laid on or its face connectors
//! point at; a connector pointed at an edge takes its secondary axis from it.

use qymcad_doc::{Node, SecondaryAxis, TopoRef};
use qymcad_math::{Angle, Point2, Point3, Rotation3, Unit3, Vec3};
use qymcad_ops::{PolygonBy, PolygonFit, Shape, Spot};
use qymcad_rebuild::BodyKey;

use super::anchors::{frame_of, made_connector, of_its_own};
use super::drives::{Picks, blocks, laid};
use super::*;
use crate::bench::{DOWN, UP};

/// A square prism 5 high in `part`, its corners on the axes 10 from the origin, so its sides run at 45 deg to the
/// world's axes; answers its node.
fn diamond_in(bench: &mut Bench, part: Id<ComponentRec>) -> Id<Node> {
    bench.enter(part);
    let sketch = bench.sketch();
    bench.draw(
        sketch,
        Shape::Polygon(PolygonBy {
            first: Spot::At(Point2::ORIGIN),
            second: Point2 { x: 10.0, y: 0.0 },
            sides: ValueInput::Literal(4.0),
            fit: PolygonFit::Inscribed,
        }),
    );
    let node = bench.extrude(sketch, 5.0);
    bench.in_root();
    bench.settle();
    node
}

/// An edge anchor and the way the edge runs.
struct EdgeOn {
    anchor: ConnectorAnchor,
    way: Unit3,
}

/// The top edge of the diamond of `node` from (10, 0, 5) to (0, 10, 5).
fn slanted_top(bench: &Bench, node: Id<Node>) -> EdgeOn {
    let edge = bench
        .body(node)
        .built
        .edges()
        .iter()
        .find(|e| e.is_straight() && (e.middle - Point3 { x: 5.0, y: 5.0, z: 5.0 }).length() < 1e-6)
        .cloned()
        .expect("the slanted top edge");
    EdgeOn {
        anchor: ConnectorAnchor::EdgeMiddle {
            body: Bench::body_ref(node),
            edge: TopoRef::one(bench.pick(node, edge.name)),
        },
        way: edge.tangent,
    }
}

/// Where the origin of `part` stands with the travel of the slider `joint` driven `mm`.
fn driven_to(bench: &mut Bench, joint: Id<JointRec>, part: Id<ComponentRec>, mm: f64) -> Option<Point3> {
    let key = ValueKey::Joint(JointValue { joint, slot: slider_travel(), role: SlotRole::Drive });
    let _drive = bench.set(key, ValueInput::Literal(mm));
    bench.settle();
    pose(bench, part).map(|p| p.origin)
}

/// Where a part stood with a travel at rest and driven 10.
struct Travel {
    at_rest: Option<Point3>,
    out: Option<Point3>,
}

impl Travel {
    /// How the part ran, if it was placed both times.
    fn run(&self) -> Option<Vec3> {
        Some(self.out? - self.at_rest?)
    }

    /// The fault of a travel that should run 10 mm along `way`, if any.
    fn off_the_way(&self, way: Unit3) -> Option<String> {
        let run = self.run();
        run.is_none_or(|r| (r.dot(way.get()).abs() - 10.0).abs() > 1e-6 || (r.length() - 10.0).abs() > 1e-6)
            .then(|| format!("travelled {run:?}, not 10 along {way:?}"))
    }
}

/// The travel of the slider `joint` driven 0 and then 10, and where the origin of `part` stood each time.
fn travel_of(bench: &mut Bench, joint: Id<JointRec>, part: Id<ComponentRec>) -> Travel {
    let at_rest = driven_to(bench, joint, part, 0.0);
    Travel { at_rest, out: driven_to(bench, joint, part, 10.0) }
}

/// A RIGID JOINT ON EDGES LINES THE PARTS UP BY THEIR FACES, NOT BY THE WORLD'S AXES: two blocks 40 x 30 x 10, the
/// second at x = 60 turned 30 deg about Z, held by a rigid joint on the upright edge at the corner (20, 15) of each.
/// The second comes onto the first unturned, its X along the world's X: the edges' frames take their roll from the
/// faces beside them. Taken from the world's Z, both frames get the same X and the second stays turned.
#[test]
fn a_rigid_joint_on_edges_lines_the_parts_up_by_their_faces() {
    let mut bench = Bench::new("rigid-on-edges");
    let turned = Placement {
        rotation: Rotation3::about(Unit3::Z, Angle::degrees(30.0)),
        shift: Vec3 { x: 60.0, y: 0.0, z: 0.0 },
    };
    let b = blocks(&mut bench, turned);
    let upright = |bench: &Bench, node: Id<Node>| {
        let edge = bench
            .body(node)
            .built
            .edges()
            .iter()
            .find(|e| {
                e.tangent.get().z.abs() > 0.99 && (e.middle - Point3 { x: 20.0, y: 15.0, z: 5.0 }).length() < 1e-6
            })
            .map(|e| e.name)
            .expect("the upright edge at (20, 15)");
        ConnectorAnchor::EdgeMiddle { body: Bench::body_ref(node), edge: TopoRef::one(bench.pick(node, edge)) }
    };
    let picks = Picks {
        first: connector_on(b.first, upright(&bench, b.first_node)),
        second: connector_on(b.second, upright(&bench, b.second_node)),
    };
    let _joint = laid(&mut bench, JointKind::Rigid, picks);
    match pose(&bench, b.second) {
        Some(p) if p.x.x > 1.0 - 1e-9 && p.origin.distance(Point3::ORIGIN) < 1e-6 => {}
        other => panic!("the second block stands {other:?}, not unturned on the first"),
    }
}

/// A SLIDER RUNS ALONG THE EDGE IT IS LAID ON, AND MADE AGAIN RUNS THE SAME: a slider from the slanted top edge of a
/// square prism, 45 deg to the world's axes, to the origin of a second part; its travel driven 10 takes the part 10
/// along the edge. The joint deleted and laid again, the same travel takes the part to the same place.
#[test]
fn a_slider_runs_along_the_edge_it_is_laid_on_and_made_again_runs_the_same() {
    let mut bench = Bench::new("slider-on-edge");
    let first = bench.part();
    let node = diamond_in(&mut bench, first);
    let second = bench.new_part(Placement::shift(Vec3 { x: 60.0, y: 0.0, z: 0.0 }));
    bench.ground(first);
    let edge = slanted_top(&bench, node);
    let picks = || Picks { first: connector_on(first, edge.anchor.clone()), second: at_origin(second) };
    let joint = laid(&mut bench, JointKind::Slider, picks());
    let travel = travel_of(&mut bench, joint, second);
    let mut faults: Vec<String> = travel.off_the_way(edge.way).into_iter().collect();
    let _gone = bench.run(&OpRequest::Assembly(AssemblyOp::DeleteJoint(joint)));
    bench.settle();
    let again = laid(&mut bench, JointKind::Slider, picks());
    let out_again = driven_to(&mut bench, again, second, 10.0);
    let same = travel.out.is_some_and(|out| out_again.is_some_and(|o| o.distance(out) < 1e-6));
    if !same {
        faults.push(format!("made again, the same travel took the part to {out_again:?}, not {:?}", travel.out));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A SLIDER ON FACES POINTED AT AN EDGE RUNS ALONG THAT EDGE: a slider from the top of a square prism to the bottom of
/// another standing 20 above, the secondary axis of each connector laid along the slanted top edge of its prism, 45 deg
/// to the world's axes; its travel driven 10 moves the second part 10 along that edge, within the plane of the faces.
#[test]
fn a_slider_on_faces_pointed_at_an_edge_runs_along_that_edge() {
    let mut bench = Bench::new("slider-on-faces-pointed");
    let first = bench.part();
    let first_node = diamond_in(&mut bench, first);
    let second = bench.new_part(Placement::shift(Vec3 { x: 0.0, y: 0.0, z: 20.0 }));
    let second_node = diamond_in(&mut bench, second);
    bench.ground(first);
    let on = |bench: &Bench, at: Face| {
        let anchor = bench.face_anchor(BodyKey::own(at.node), bench.face_towards(at.node, at.way));
        let mut pick = connector_on(at.part, anchor);
        if let ConnectorPick::New(new) = &mut pick {
            new.secondary = SecondaryAxis::Along(slanted_top(bench, at.node).anchor);
        }
        pick
    };
    let picks = Picks {
        first: on(&bench, Face { part: first, node: first_node, way: UP }),
        second: on(&bench, Face { part: second, node: second_node, way: DOWN }),
    };
    let joint = laid(&mut bench, JointKind::Slider, picks);
    // the connector's X along the edge, the slider chosen to slide along X: a slider slides along Z unless told
    let along = ChangeJoint { joint, change: JointChange::Slide(qymcad_doc::Axis3::X) };
    let chosen = bench.outcome(&OpRequest::Assembly(AssemblyOp::ChangeJoint(along)));
    assert!(matches!(chosen, OpOutcome::Done { .. }), "the slide along X: {chosen:?}");
    let travel = travel_of(&mut bench, joint, second);
    let way = slanted_top(&bench, first_node).way;
    assert!(travel.off_the_way(way).is_none(), "{:?}", travel.off_the_way(way));
}

/// A flat face of a prism a connector is put on: the part, the prism's node and the way the face looks.
#[derive(Clone, Copy)]
struct Face {
    part: Id<ComponentRec>,
    node: Id<Node>,
    way: Vec3,
}

/// A CONNECTOR TAKES ITS SECONDARY AXIS FROM THE EDGE IT IS POINTED AT: a connector at the origin of a part holding a
/// square prism, its secondary axis laid along the slanted top edge, 45 deg to the world's axes - a way the derived
/// axis never takes. Its X runs along the edge, either way, and its normal stays the world's Z: the pick sets the
/// secondary axis and leaves the main one.
#[test]
fn a_connector_takes_its_secondary_axis_from_the_edge_it_is_pointed_at() {
    let mut bench = Bench::new("connector-axis-from-edge");
    let part = bench.part();
    let node = diamond_in(&mut bench, part);
    let edge = slanted_top(&bench, node);
    let connector = made_connector(
        &mut bench,
        NewConnector { secondary: SecondaryAxis::Along(edge.anchor), ..of_its_own(part, ConnectorAnchor::Origin) },
    );
    match frame_of(&bench, connector) {
        Some(f) if f.x.get().dot(edge.way.get()).abs() > 1.0 - 1e-9 && f.normal().get().z.abs() > 1.0 - 1e-9 => {}
        other => panic!("pointed at the edge along {:?}, the connector stands {other:?}", edge.way),
    }
}
