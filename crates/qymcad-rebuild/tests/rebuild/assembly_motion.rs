//! How an assembly is seeded and how it moves: a closed loop of joints is closed with its driven slots held and the
//! free one solved, and a part pulled moves along the freedoms its joints leave, the chain following.

use qymcad_doc::{
    AnyId, BasePlane, ComponentRec, ConnectorAnchor, Grounding, Id, JointHold, JointKind, JointRec, JointScope,
    JointSlot, JointValue, RelationMotion, RelationSlot, SlotRole, ValueInput, ValueKey,
};
use qymcad_math::{Placement, Point3};
use qymcad_ops::{
    AssemblyOp, DerivedFacts, NewJoint, OpRequest, RuleState, SetGrounding, reading_in_units, slot_motion,
};
use qymcad_rebuild::{PullOf, PullOn, pull_poses};
use qymcad_session::OpOutcome;

use crate::bench::{Bench, connector_on};

/// The slot a slider travels in.
fn travel() -> JointSlot {
    JointSlot::ALL
        .into_iter()
        .find(|slot| slot_motion(JointKind::Slider, *slot) == Some(RelationMotion::Travel))
        .expect("a slider travels")
}

/// The two ends of a joint: the parts and the anchor each stands on.
struct Ends {
    first: Id<ComponentRec>,
    second: Id<ComponentRec>,
    anchor: ConnectorAnchor,
}

/// A slider between `ends`, laid in the root.
fn slider(bench: &mut Bench, ends: Ends) -> Id<JointRec> {
    let joint = NewJoint {
        kind: JointKind::Slider,
        first: connector_on(ends.first, ends.anchor.clone()),
        second: connector_on(ends.second, ends.anchor),
        hold: JointHold::Align,
        scope: JointScope::Local,
        slide: qymcad_doc::Axis3::Z,
    };
    let made = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
    made.iter().find_map(|id| if let AnyId::Joint(j) = id { Some(*j) } else { None }).expect("a joint")
}

/// The travel of `joint` driven to `mm`.
fn drive(bench: &mut Bench, joint: Id<JointRec>, mm: f64) {
    let key = ValueKey::Joint(JointValue { joint, slot: travel(), role: SlotRole::Drive });
    let outcome = bench.set(key, ValueInput::Literal(mm));
    assert!(matches!(outcome, OpOutcome::Done { .. }), "drive {joint:?} to {mm}: {outcome:?}");
}

/// The travel `joint` reads after the last solve, mm.
fn reading(bench: &Bench, joint: Id<JointRec>) -> Option<f64> {
    reading_in_units(&bench.session.read().facts(), JointKind::Slider, RelationSlot { joint, slot: travel() })
}

/// A joint and the travel it must read, mm, whatever its sign.
struct Reads {
    joint: Id<JointRec>,
    mm: f64,
}

/// Three parts of the root: the part of the new document, grounded, and two more standing at the origin.
struct Three {
    grounded: Id<ComponentRec>,
    second: Id<ComponentRec>,
    third: Id<ComponentRec>,
}

/// The three parts made.
fn three_parts(bench: &mut Bench) -> Three {
    let grounded = bench.part();
    let second = bench.new_part(Placement::IDENTITY);
    let third = bench.new_part(Placement::IDENTITY);
    let ground = SetGrounding { component: grounded, grounding: Grounding::Grounded };
    let _ground = bench.run(&OpRequest::Assembly(AssemblyOp::Ground(ground)));
    Three { grounded, second, third }
}

#[test]
fn a_loop_of_joints_closes_with_its_drivers_held_and_the_free_one_solved() {
    let mut bench = Bench::new("asm-loop");
    let Three { grounded, second, third } = three_parts(&mut bench);
    let up = ConnectorAnchor::Origin;
    let first = slider(&mut bench, Ends { first: grounded, second, anchor: up.clone() });
    let free = slider(&mut bench, Ends { first: second, second: third, anchor: up.clone() });
    let closing = slider(&mut bench, Ends { first: grounded, second: third, anchor: up });
    drive(&mut bench, first, 3.0);
    drive(&mut bench, closing, 10.0);
    let mut failures = Vec::new();
    let wanted = [Reads { joint: first, mm: 3.0 }, Reads { joint: free, mm: 7.0 }, Reads { joint: closing, mm: 10.0 }];
    for Reads { joint, mm: want } in wanted {
        match reading(&bench, joint) {
            Some(mm) if (mm.abs() - want).abs() < 1e-3 => {}
            other => failures.push(format!("{joint:?} reads {other:?}, want {want} mm")),
        }
        let state = bench.session.read().facts().rule_state(AnyId::Joint(joint));
        if state != RuleState::Holds {
            failures.push(format!("{joint:?} stands {state:?}"));
        }
    }
    let ground = bench.derived().assembly().poses.get(&grounded).copied().unwrap_or(Placement::IDENTITY);
    if ground.shift.length() > 1e-9 {
        failures.push(format!("the grounded part moved to {ground:?}"));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_part_pulled_moves_along_the_freedoms_and_the_chain_follows() {
    let mut bench = Bench::new("asm-pull");
    let Three { grounded, second: middle, third: last } = three_parts(&mut bench);
    let across = ConnectorAnchor::BasePlane(BasePlane::Yz);
    let _across = slider(&mut bench, Ends { first: grounded, second: middle, anchor: across });
    let _up = slider(&mut bench, Ends { first: middle, second: last, anchor: ConnectorAnchor::Origin });
    let budget = bench.budget();
    let read = bench.session.read();
    let on =
        PullOn { view: read.doc(), evaluation: &read.state().evaluation, derived: read.derived(), threads: &budget };
    let grip = Point3::ORIGIN;
    let to = Point3 { x: 5.0, y: 0.0, z: 5.0 };
    let poses = pull_poses(on, PullOf { component: last, grip, to }).expect("the pull is solved");
    let shift_of = |component| poses.iter().find(|p| p.component == component).map(|p| p.placement.shift);
    let mut failures = Vec::new();
    match shift_of(middle) {
        Some(shift) if shift.x > 1.0 && shift.z.abs() < 1e-6 => {}
        other => failures.push(format!("the middle part went to {other:?}, along X alone wanted")),
    }
    match shift_of(last) {
        Some(shift) if shift.x > 1.0 && shift.z > 1.0 => {}
        other => failures.push(format!("the pulled part went to {other:?}, along X and Z wanted")),
    }
    if shift_of(grounded).is_some_and(|shift| shift.length() > 1e-9) {
        failures.push("the grounded part moved".to_owned());
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
