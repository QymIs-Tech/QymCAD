//! A width mate brings its tab midway between its walls by moving it, not by turning it, and holds the connectors it
//! stands on: none of them may be deleted from under it, and deleting a joint takes none of them away.

use qymcad_doc::{
    Axis3, BasePlane, ConnectorField, ConnectorRec, ConnectorValue, MateKind, MateRec, Refusal, WidthMate,
};
use qymcad_math::Point3;
use qymcad_ops::{MateSpec, NewMate, WidthPicks};

use super::anchors::{Shift, made_connector, of_its_own};
use super::*;

/// A connector of its own on the YZ plane of `owner`, shifted 10 along its own X, 5 along its Y and `along` along its
/// normal, the world's X.
fn plane_at(bench: &mut Bench, owner: Id<ComponentRec>, along: f64) -> Id<ConnectorRec> {
    let connector = made_connector(bench, of_its_own(owner, ConnectorAnchor::BasePlane(BasePlane::Yz)));
    let shifts =
        [Shift { axis: Axis3::X, by: 10.0 }, Shift { axis: Axis3::Y, by: 5.0 }, Shift { axis: Axis3::Z, by: along }];
    for shift in shifts {
        let key = ValueKey::Connector(ConnectorValue { connector, field: ConnectorField::Offset(shift.axis) });
        let _shift = bench.set(key, ValueInput::Literal(shift.by));
    }
    bench.settle();
    connector
}

/// The width mate of `walls` and `tab`, picked as connectors of the document.
fn width_of(bench: &mut Bench, walls: [ConnectorPick; 2], tab: ConnectorPick) -> Id<MateRec> {
    let [first_wall, second_wall] = walls;
    let picks = WidthPicks { first_wall, second_wall, tab };
    let made = bench.run(&OpRequest::Assembly(AssemblyOp::AddMate(NewMate { kind: MateSpec::Width(Box::new(picks)) })));
    bench.settle();
    made.iter().find_map(|id| if let AnyId::Mate(m) = id { Some(*m) } else { None }).expect("a width mate")
}

/// The connectors the width mate `mate` stands on.
fn width_connectors(bench: &Bench, mate: Id<MateRec>) -> [Id<ConnectorRec>; 3] {
    let read = bench.session.read();
    let Some(MateKind::Width(WidthMate { first_wall, second_wall, tab })) =
        read.doc().mate(mate).map(|m| m.kind.clone())
    else {
        panic!("the width mate");
    };
    [first_wall, second_wall, tab]
}

/// A slot and a tab: two grounded parts standing at zero, their walls on their YZ planes 20 and 80 along X, and a
/// third part standing at zero, its tab on its YZ plane at 140; the width mate of the three.
struct Slot {
    tab_part: Id<ComponentRec>,
    mate: Id<MateRec>,
    connectors: [Id<ConnectorRec>; 3],
}

fn slot(bench: &mut Bench) -> Slot {
    let near = bench.part();
    let far = bench.new_part(Placement::IDENTITY);
    let tab_part = bench.new_part(Placement::IDENTITY);
    bench.ground(near);
    bench.ground(far);
    let connectors = [plane_at(bench, near, 20.0), plane_at(bench, far, 80.0), plane_at(bench, tab_part, 140.0)];
    let [first, second, tab] = connectors.map(ConnectorPick::Existing);
    let mate = width_of(bench, [first, second], tab);
    Slot { tab_part, mate, connectors }
}

/// A TAB FAR FROM THE SLOT COMES TO IT, IT DOES NOT TURN: walls on the YZ planes of two grounded parts 20 and 80 along
/// X, a tab on the YZ plane of a third part 140 along X, all three shifted 10 and 5 across their planes. The width mate
/// brings the tab's plane to 50, midway, by moving its part 90 back along X, unturned; met by the point alone, a tab
/// so far turned about its own origin to reach the mid-plane.
#[test]
fn a_tab_far_from_the_slot_comes_to_it_rather_than_turning() {
    let mut bench = Bench::new("width-tab-far");
    let slot = slot(&mut bench);
    let want = Point3 { x: -90.0, y: 0.0, z: 0.0 };
    match pose(&bench, slot.tab_part) {
        Some(p) if p.x.x > 1.0 - 1e-9 && p.z.z > 1.0 - 1e-9 && p.origin.distance(want) < 1e-6 => {}
        other => panic!("the tab's part stands {other:?}, not unturned at {want:?}"),
    }
}

/// THE CONNECTORS A WIDTH STANDS ON ARE HELD: a width mate between two walls and a tab, each a connector of its own.
/// Deleting any of the three is refused, and it stays; the mate deleted, the tab's connector is deleted.
#[test]
fn the_connectors_a_width_stands_on_are_held() {
    let mut bench = Bench::new("width-holds-connectors");
    let slot = slot(&mut bench);
    let mut faults = Vec::new();
    for connector in slot.connectors {
        let delete = OpRequest::Assembly(AssemblyOp::DeleteConnector(connector));
        let _refusal: Refusal = bench.refused(&delete);
        if bench.session.read().doc().connector(connector).is_none() {
            faults.push(format!("{connector:?}, which the width stands on, went though its deletion was refused"));
        }
    }
    let _gone = bench.run(&OpRequest::Assembly(AssemblyOp::DeleteMate(slot.mate)));
    let [_, _, tab] = slot.connectors;
    let _freed = bench.run(&OpRequest::Assembly(AssemblyOp::DeleteConnector(tab)));
    if bench.session.read().doc().connector(tab).is_some() {
        faults.push("the width deleted, its tab's connector could not be deleted".to_owned());
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// DELETING A JOINT TAKES AWAY ITS OWN CONNECTORS AND NO OTHER: a rigid joint between the origins of two parts, and a
/// width mate whose walls and tab are made with it on three other parts. The joint deleted, its two connectors go and
/// the three of the width stay; a connector made on its own stays when a second joint, laid and deleted, goes.
#[test]
fn deleting_a_joint_takes_away_its_own_connectors_and_no_other() {
    let mut bench = Bench::new("joint-deleted-keeps-others");
    let first = bench.part();
    let second = bench.new_part(Placement::IDENTITY);
    bench.ground(first);
    let joint = joined(&mut bench, JointKind::Rigid, Ends { first, second });
    let own = {
        let read = bench.session.read();
        let record = read.doc().joint(joint).expect("the joint");
        [record.first, record.second]
    };
    let near = bench.new_part(Placement::IDENTITY);
    let far = bench.new_part(Placement::shift(qymcad_math::Vec3 { x: 40.0, y: 0.0, z: 0.0 }));
    let tab_part = bench.new_part(Placement::shift(qymcad_math::Vec3 { x: 10.0, y: 0.0, z: 0.0 }));
    bench.ground(near);
    bench.ground(far);
    let mate = width_of(&mut bench, [at_origin(near), at_origin(far)], at_origin(tab_part));
    let of_width = width_connectors(&bench, mate);
    let _gone = bench.run(&OpRequest::Assembly(AssemblyOp::DeleteJoint(joint)));
    bench.settle();
    let mut faults = Vec::new();
    let stands = |bench: &Bench, c: Id<ConnectorRec>| bench.session.read().doc().connector(c).is_some();
    faults.extend(own.iter().filter(|c| stands(&bench, **c)).map(|c| format!("{c:?} of the deleted joint stayed")));
    faults.extend(of_width.iter().filter(|c| !stands(&bench, **c)).map(|c| format!("{c:?} of the width went")));
    let standalone = made_connector(&mut bench, of_its_own(second, ConnectorAnchor::Origin));
    let again = joined(&mut bench, JointKind::Rigid, Ends { first, second });
    let _gone = bench.run(&OpRequest::Assembly(AssemblyOp::DeleteJoint(again)));
    bench.settle();
    if !stands(&bench, standalone) {
        faults.push("a connector made on its own went with a joint it was no part of".to_owned());
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
