//! Every joint kind x anchor roll known or not x each slot driven or none: the joint holds, the freedom the rank
//! counts is the freedom the kind promises, and the slot reads back the value it was driven to.

use qymcad_math::{Angle, Length, Placement, Vec3};
use qymcad_solver::assembly::{
    Amount, Anchoring, AsmResult, Contact, Drive, JointKind, RollKnowledge, SlotIndex, SlotMotion, Tangency, solve,
};

use crate::fixtures::{Assembly, Ends, anchor, far, request, turn};

pub(crate) fn kinds() -> Vec<JointKind> {
    let tangent = |contact: Contact| JointKind::Tangent(Tangency { contact, distance: Length::mm(5.0) });
    vec![
        JointKind::Rigid,
        JointKind::Revolute,
        JointKind::Slider(qymcad_solver::assembly::AxisIndex::Z),
        JointKind::Cylindrical,
        JointKind::Planar,
        JointKind::Ball,
        JointKind::PinSlot,
        JointKind::Parallel,
        tangent(Contact::CylinderOnPlane),
        tangent(Contact::CylinderOnCylinder),
        tangent(Contact::SphereOnPlane),
        tangent(Contact::SphereOnSphere),
    ]
}

/// Whether driving the slot takes a freedom: the settings of a rigid joint and the turn of a rigid joint or a slider
/// with a known roll are held by the kind already.
fn takes_freedom(kind: JointKind, slot: SlotIndex, roll: RollKnowledge) -> bool {
    if matches!(kind, JointKind::Rigid | JointKind::Slider(_)) && slot == SlotIndex::First {
        roll == RollKnowledge::Unknown
    } else if matches!(kind, JointKind::Rigid) {
        false
    } else {
        kind.slot(slot).is_some()
    }
}

fn value_for(motion: SlotMotion) -> Amount {
    match motion {
        SlotMotion::Turn => Amount::Turn(Angle::degrees(30.0)),
        SlotMotion::Travel => Amount::Travel(Length::mm(25.0)),
    }
}

fn drive_of(slot: Option<SlotIndex>, amount: Amount) -> Drive {
    match slot {
        None => Drive::default(),
        Some(SlotIndex::First) => Drive { first: Some(amount), ..Drive::default() },
        Some(SlotIndex::Second) => Drive { second: Some(amount), ..Drive::default() },
        Some(SlotIndex::Third) => Drive { third: Some(amount), ..Drive::default() },
    }
}

/// A slot's value read after a solve and the value asked of it.
#[derive(Clone, Copy)]
struct Reading {
    read: Amount,
    asked: Amount,
}

fn near(reading: Reading) -> bool {
    let Reading { read, asked } = reading;
    if let (Amount::Turn(a), Amount::Turn(b)) = (read, asked) {
        let d = (a.to_radians() - b.to_radians()).rem_euclid(core::f64::consts::TAU);
        d.min(core::f64::consts::TAU - d) < 1e-6
    } else if let (Amount::Travel(a), Amount::Travel(b)) = (read, asked) {
        (a.mm - b.mm).abs() < 1e-6
    } else {
        false
    }
}

#[test]
fn every_kind_holds_with_the_freedom_it_promises_and_reads_its_driven_slot() {
    let mut failures = Vec::new();
    for kind in kinds() {
        for roll in [RollKnowledge::Known, RollKnowledge::Unknown] {
            let mut slots: Vec<Option<SlotIndex>> = vec![None];
            slots.extend(SlotIndex::ALL.into_iter().filter(|s| takes_freedom(kind, *s, roll)).map(Some));
            for slot in slots {
                let label = format!("{kind:?} / {roll:?} / {slot:?}");
                let mut a = Assembly::new();
                let ground = a.body(Placement::IDENTITY, Anchoring::Grounded);
                let moving = a.body(far(), Anchoring::Free);
                let first = anchor(
                    ground,
                    Placement {
                        rotation: turn(Vec3 { x: 1.0, y: 0.0, z: 0.0 }, 0.3),
                        shift: Vec3 { x: 1.0, y: 2.0, z: 3.0 },
                    },
                );
                let mut second = anchor(
                    moving,
                    Placement {
                        rotation: turn(Vec3 { x: 0.0, y: 1.0, z: 0.0 }, -0.4),
                        shift: Vec3 { x: -2.0, y: 0.5, z: 1.0 },
                    },
                );
                second.roll = roll;
                let asked = slot.and_then(|s| kind.slot(s)).map(|m| value_for(m.motion));
                let drive = match asked {
                    Some(amount) => drive_of(slot, amount),
                    None => Drive::default(),
                };
                let mate = a.joint_driven(kind, Ends { first, second }, drive);
                let solution = solve(&a.problem, &request(1));
                let AsmResult::Held { readings, .. } = solution.result() else {
                    failures.push(format!("{label}: not held, {:?}", solution.groups()));
                    continue;
                };
                let extra = u32::from(
                    roll == RollKnowledge::Unknown && matches!(kind, JointKind::Rigid | JointKind::Slider(_)),
                );
                let expected = u32::from(kind.free_dof()) + extra - u32::from(slot.is_some());
                let freedom = solution.groups()[0].freedom;
                if freedom != expected {
                    failures.push(format!("{label}: freedom {freedom}, the kind promises {expected}"));
                }
                if let (Some(slot), Some(amount)) = (slot, asked) {
                    let read = readings.iter().find(|r| r.slot.mate == mate && r.slot.slot == slot).map(|r| r.value);
                    if !read.is_some_and(|r| near(Reading { read: r, asked: amount })) {
                        failures.push(format!("{label}: reads {read:?}, driven to {amount:?}"));
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "the kinds do not keep their word:\n  {}", failures.join("\n  "));
}
