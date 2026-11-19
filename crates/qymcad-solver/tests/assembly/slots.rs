//! DRIVEN SLOTS HELD EXACTLY, FREE SLOTS LEFT WHERE THEY STAND, LIMITS CLAMP A FREE SLOT TOO. Every mechanical kind,
//! every slot it frees: a body put 7 along that slot stays there, driven to 19 it goes to 19, driven to 0 it goes to 0
//! (zero is a value, not "unset"); a revolute driven 90 deg turns its X onto Y with the origin unmoved; a slider driven
//! 25 mm stands 25 along, along X or Y when it is chosen to slide so; a rigid joint keeps the gap and the twist it is
//! given; a slider limited to 0..50 leaves a body at 30 and stops one put at 300 or -120 at the bound, reading where it
//! stands; driving the head of a stack of three axes moves the head alone.

use qymcad_math::{Angle, Length, Placement, Vec3};
use qymcad_solver::assembly::{
    Amount, Anchoring, AsmResult, AsmSolution, AsmVerdict, AxisIndex, Bounds, Drive, JointKind, Limits, MateKey,
    SlotIndex, SlotMotion, SlotRef, solve,
};

use crate::fixtures::{Assembly, Both, Ends, anchor, at, poses, request, turn};
use crate::limits::in_slot;

fn unit(axis: AxisIndex) -> Vec3 {
    match axis {
        AxisIndex::X => Vec3 { x: 1.0, y: 0.0, z: 0.0 },
        AxisIndex::Y => Vec3 { x: 0.0, y: 1.0, z: 0.0 },
        AxisIndex::Z => Vec3 { x: 0.0, y: 0.0, z: 1.0 },
    }
}

/// An amount of the motion of a slot: degrees of a turn, millimetres of a travel.
fn amount(motion: SlotMotion, value: f64) -> Amount {
    match motion {
        SlotMotion::Turn => Amount::Turn(Angle::degrees(value)),
        SlotMotion::Travel => Amount::Travel(Length::mm(value)),
    }
}

/// The pose a body on anchors at both origins stands at when one slot reads `value` and the others nought.
fn pose_at(axis: AxisIndex, motion: SlotMotion, value: f64) -> Placement {
    match motion {
        SlotMotion::Turn => Placement { rotation: turn(unit(axis), value.to_radians()), shift: Vec3::ZERO },
        SlotMotion::Travel => at(unit(axis) * value),
    }
}

/// The reading of a slot after a solve, degrees or millimetres.
pub(crate) fn reading(solution: &AsmSolution, slot: SlotRef) -> Option<f64> {
    let readings = match solution.result() {
        AsmResult::Held { readings, .. } | AsmResult::Partly { readings, .. } => readings,
    };
    readings.iter().find(|r| r.slot == slot).map(|r| match r.value {
        Amount::Turn(angle) => angle.to_degrees(),
        Amount::Travel(length) => length.mm,
    })
}

/// How far two poses stand apart: the largest of the shift apart and the turn apart (as millimetres at a lever of 1).
fn apart(both: Both<Placement>) -> f64 {
    let Both { one, other } = both;
    let shift = (one.shift - other.shift).length();
    let turn = [unit(AxisIndex::X), unit(AxisIndex::Y), unit(AxisIndex::Z)]
        .iter()
        .map(|axis| (one.rotation.apply(*axis) - other.rotation.apply(*axis)).length())
        .fold(0.0, f64::max);
    shift.max(turn)
}

/// A grounded body and a body on a joint of `kind` between their origins, standing at `pose`, driven by `drive`.
struct Pair {
    assembly: Assembly,
    mate: MateKey,
}

fn pair(kind: JointKind, pose: Placement, drive: Drive) -> Pair {
    let mut assembly = Assembly::new();
    let ground = assembly.body(Placement::IDENTITY, Anchoring::Grounded);
    let moving = assembly.body(pose, Anchoring::Free);
    let ends = Ends { first: anchor(ground, Placement::IDENTITY), second: anchor(moving, Placement::IDENTITY) };
    let mate = assembly.joint_driven(kind, ends, drive);
    Pair { assembly, mate }
}

/// One slot of one kind, put at 7, then driven to 19, then to 0.
fn free_then_driven(kind: JointKind, slot: SlotIndex, failures: &mut Vec<String>) {
    let Some(table) = kind.slot(slot) else { return };
    let label = format!("{kind:?} / {slot:?}");
    let put = pose_at(table.axis, table.motion, 7.0);
    let free = pair(kind, put, Drive::default());
    let slot_ref = SlotRef { mate: free.mate, slot };
    let solution = solve(&free.assembly.problem, &request(1));
    if apart(Both { one: poses(&solution)[1], other: put }) > 1e-6 {
        failures.push(format!("{label}: a free slot was moved from 7: {:?}", poses(&solution)[1]));
    }
    if !reading(&solution, slot_ref).is_some_and(|v| (v - 7.0).abs() < 1e-6) {
        failures.push(format!("{label}: a free slot at 7 reads {:?}", reading(&solution, slot_ref)));
    }
    for value in [19.0, 0.0] {
        let driven = pair(kind, put, in_slot(slot, amount(table.motion, value)));
        let solution = solve(&driven.assembly.problem, &request(1));
        let landed = poses(&solution)[1];
        let wanted = pose_at(table.axis, table.motion, value);
        if solution.groups()[0].verdict != AsmVerdict::Held || apart(Both { one: landed, other: wanted }) > 1e-3 {
            failures.push(format!("{label}: driven to {value}, stands at {landed:?}, {:?}", solution.groups()[0]));
        }
        let read = reading(&solution, SlotRef { mate: driven.mate, slot });
        if !read.is_some_and(|v| (v - value).abs() < 1e-3) {
            failures.push(format!("{label}: driven to {value}, reads {read:?}"));
        }
    }
}

#[test]
fn every_free_slot_stays_where_it_stands_and_holds_a_value_it_is_driven_to_zero_included() {
    let mut failures = Vec::new();
    let kinds = [
        JointKind::Revolute,
        JointKind::Slider(AxisIndex::Z),
        // a slider chosen to slide along X or Y of its first anchor travels along that axis, nowhere else
        JointKind::Slider(AxisIndex::X),
        JointKind::Slider(AxisIndex::Y),
        JointKind::Cylindrical,
        JointKind::Planar,
        JointKind::Ball,
        JointKind::PinSlot,
    ];
    for kind in kinds {
        for slot in SlotIndex::ALL.into_iter().filter(|slot| kind.frees(*slot)) {
            free_then_driven(kind, slot, &mut failures);
        }
    }
    assert!(failures.is_empty(), "free and driven slots:\n  {}", failures.join("\n  "));
}

/// A revolute joint driven 90 deg turns X of its body onto Y, and driven 180 onto -X: the placement follows the angle;
/// a slider driven 25 stands 25 along.
#[test]
fn a_revolute_driven_90_deg_turns_its_x_onto_y_and_a_slider_driven_25_stands_25_along() {
    let hinge = pair(
        JointKind::Revolute,
        at(Vec3 { x: 50.0, y: 0.0, z: 0.0 }),
        in_slot(SlotIndex::First, Amount::Turn(Angle::degrees(90.0))),
    );
    let solution = solve(&hinge.assembly.problem, &request(1));
    let door = poses(&solution)[1];
    assert_eq!(solution.groups()[0].verdict, AsmVerdict::Held);
    assert_eq!(solution.groups()[0].freedom, 0, "a driven angle takes the one freedom of a revolute joint");
    let x = door.rotation.apply(unit(AxisIndex::X));
    assert!((x - unit(AxisIndex::Y)).length() < 1e-6, "at 90 deg X lands at {x:?}");
    assert!(door.shift.length() < 1e-6, "the turn moved the origin to {:?}", door.shift);
    // the angle changed, the placement follows: at 180 deg X lands at -X
    let half = pair(
        JointKind::Revolute,
        at(Vec3 { x: 50.0, y: 0.0, z: 0.0 }),
        in_slot(SlotIndex::First, Amount::Turn(Angle::degrees(180.0))),
    );
    let door = poses(&solve(&half.assembly.problem, &request(1)))[1];
    let x = door.rotation.apply(unit(AxisIndex::X));
    assert!((x + unit(AxisIndex::X)).length() < 1e-6, "at 180 deg X lands at {x:?}");

    let slide = pair(
        JointKind::Slider(AxisIndex::Z),
        at(Vec3 { x: 0.0, y: 0.0, z: 90.0 }),
        in_slot(SlotIndex::Second, Amount::Travel(Length::mm(25.0))),
    );
    let solution = solve(&slide.assembly.problem, &request(1));
    let car = poses(&solution)[1];
    assert_eq!(solution.groups()[0].freedom, 0, "a driven travel takes the one freedom of a slider");
    assert!((car.shift - Vec3 { x: 0.0, y: 0.0, z: 25.0 }).length() < 1e-6, "the car stands at {:?}", car.shift);
}

/// A rigid joint given a gap of 4 mm, a twist of 30 deg, and both at once: the body started at (20, 15, 30) stands 4
/// along the axis, turned 30 about it with its origin on the anchor, and turned 30 standing 4 along.
#[test]
fn a_rigid_joint_keeps_the_gap_and_the_twist_it_is_given() {
    let start = at(Vec3 { x: 20.0, y: 15.0, z: 30.0 });
    let gap = pair(JointKind::Rigid, start, in_slot(SlotIndex::Second, Amount::Travel(Length::mm(4.0))));
    let gapped = poses(&solve(&gap.assembly.problem, &request(1)))[1];
    assert!(
        apart(Both { one: gapped, other: at(Vec3 { x: 0.0, y: 0.0, z: 4.0 }) }) < 1e-6,
        "a gap of 4 mm: the body at {gapped:?}"
    );
    let twist = pair(JointKind::Rigid, start, in_slot(SlotIndex::First, Amount::Turn(Angle::degrees(30.0))));
    let twisted = poses(&solve(&twist.assembly.problem, &request(1)))[1];
    let wanted = pose_at(AxisIndex::Z, SlotMotion::Turn, 30.0);
    assert!(apart(Both { one: twisted, other: wanted }) < 1e-6, "a twist of 30 deg: the body at {twisted:?}");
    let both = Drive {
        first: Some(Amount::Turn(Angle::degrees(30.0))),
        second: Some(Amount::Travel(Length::mm(4.0))),
        third: None,
    };
    let held = poses(&solve(&pair(JointKind::Rigid, start, both).assembly.problem, &request(1)))[1];
    let wanted = Placement { shift: Vec3 { x: 0.0, y: 0.0, z: 4.0 }, ..pose_at(AxisIndex::Z, SlotMotion::Turn, 30.0) };
    assert!(
        apart(Both { one: held, other: wanted }) < 1e-6,
        "a gap of 4 and a twist of 30 at once: the body at {held:?}"
    );
}

/// A slider limited to 0..50 mm along its travel, the body put at 30, 300 and -120: it stays at 30 and stops at 50 and
/// at 0, and the slot reads where the body stands. Reported behaviour: a limited slider could be dragged anywhere.
#[test]
fn a_limit_holds_a_free_slot_too_and_the_reading_is_where_the_body_stands() {
    let mut failures = Vec::new();
    for put in [30.0, 300.0, -120.0] {
        let mut slide = pair(JointKind::Slider(AxisIndex::Z), at(Vec3 { x: 0.0, y: 0.0, z: put }), Drive::default());
        let bounds =
            Bounds { low: Some(Amount::Travel(Length::mm(0.0))), high: Some(Amount::Travel(Length::mm(50.0))) };
        slide.assembly.problem.mates[0].limits = Limits { second: bounds, ..Limits::default() };
        let solution = solve(&slide.assembly.problem, &request(1));
        let stands = poses(&solution)[1].shift.z;
        let wanted = put.clamp(0.0, 50.0);
        if (stands - wanted).abs() > 1e-3 {
            failures.push(format!("put at {put}: stands at {stands:.4}, wants {wanted}"));
        }
        let read = reading(&solution, SlotRef { mate: slide.mate, slot: SlotIndex::Second });
        if !read.is_some_and(|mm| (mm - stands).abs() < 1e-3) {
            failures.push(format!("put at {put}: reads {read:?} where the body stands at {stands:.4}"));
        }
    }
    assert!(failures.is_empty(), "a limit on a free slot:\n  {}", failures.join("\n  "));
}

/// A machine of three axes as built: a beam along Y on a frame, a carriage along X on the beam, a head along Z on the
/// carriage, each slider driven to where its body stands. The head driven 60 mm up moves 60 mm up and nothing sideways,
/// and the carriage does not creep. Reported behaviour: a spindle went up 60 mm and 0.183 mm sideways, the Z axis
/// beneath it drifting along its free X.
#[test]
fn driving_the_head_of_a_stack_of_axes_moves_the_head_alone() {
    let mut a = Assembly::new();
    let frame = a.body(Placement::IDENTITY, Anchoring::Grounded);
    let beam = a.body(at(Vec3 { x: 0.0, y: 100.0, z: 200.0 }), Anchoring::Free);
    let carriage = a.body(at(Vec3 { x: 300.0, y: 100.0, z: 200.0 }), Anchoring::Free);
    let head = a.body(at(Vec3 { x: 300.0, y: 120.0, z: 150.0 }), Anchoring::Free);
    let quarter = core::f64::consts::FRAC_PI_2;
    let along_y = Placement { rotation: turn(unit(AxisIndex::X), -quarter), shift: Vec3::ZERO };
    let along_x = Placement { rotation: turn(unit(AxisIndex::Y), quarter), shift: Vec3::ZERO };
    let travel = |mm: f64| in_slot(SlotIndex::Second, Amount::Travel(Length::mm(mm)));
    a.joint_driven(
        JointKind::Slider(AxisIndex::Z),
        Ends {
            first: anchor(frame, Placement { shift: Vec3 { x: 0.0, y: 0.0, z: 200.0 }, ..along_y }),
            second: anchor(beam, along_y),
        },
        travel(100.0),
    );
    a.joint_driven(
        JointKind::Slider(AxisIndex::Z),
        Ends { first: anchor(beam, along_x), second: anchor(carriage, along_x) },
        travel(300.0),
    );
    let lift = a.joint_driven(
        JointKind::Slider(AxisIndex::Z),
        Ends {
            first: anchor(carriage, at(Vec3 { x: 0.0, y: 20.0, z: 0.0 })),
            second: anchor(head, Placement::IDENTITY),
        },
        travel(-50.0),
    );
    let built = solve(&a.problem, &request(1));
    assert!(matches!(built.result(), AsmResult::Held { .. }), "the machine as built: {:?}", built.groups());
    let before = poses(&built);
    for (body, pose) in a.problem.bodies.iter_mut().zip(&before) {
        body.pose = *pose;
    }
    let lift_at = a.problem.mates.iter().position(|m| m.key == lift).expect("the joint of the head");
    a.problem.mates[lift_at].drive = travel(10.0);
    let raised = solve(&a.problem, &request(1));
    let after = poses(&raised);
    let head_moved = after[3].shift - before[3].shift;
    let carriage_moved = (after[2].shift - before[2].shift).length();
    assert!((head_moved.z - 60.0).abs() < 1e-6, "the head did not travel 60 mm: {head_moved:?}");
    assert!(carriage_moved < 1e-6, "the carriage crept {carriage_moved:.6} mm while the head travelled");
    let sideways = Vec3 { x: head_moved.x, y: head_moved.y, z: 0.0 }.length();
    assert!(sideways < 1e-6, "the head drifted {sideways:.6} mm sideways over a 60 mm stroke");
}

/// A JOINT THAT SAYS NOTHING OF A TURN TURNS NO PART: a body turned half a turn about Y and standing at (400, 90, 0),
/// held by a ball joint at its origin to the origin of the ground, comes to the origin and keeps its turn to 1e-6
/// deg - a point says nothing about rotation.
#[test]
fn a_joint_that_says_nothing_of_a_turn_turns_no_part() {
    let turned = Placement {
        rotation: turn(unit(AxisIndex::Y), core::f64::consts::PI),
        shift: Vec3 { x: 400.0, y: 90.0, z: 0.0 },
    };
    let ball = pair(JointKind::Ball, turned, Drive::default());
    let solution = solve(&ball.assembly.problem, &request(1));
    assert_eq!(solution.groups()[0].verdict, AsmVerdict::Held, "the ball joint holds");
    let body = poses(&solution)[1];
    let x_was = turned.rotation.apply(unit(AxisIndex::X));
    let z_was = turned.rotation.apply(unit(AxisIndex::Z));
    let x_now = body.rotation.apply(unit(AxisIndex::X));
    let z_now = body.rotation.apply(unit(AxisIndex::Z));
    let off = x_now.dot(x_was).clamp(-1.0, 1.0).acos().max(z_now.dot(z_was).clamp(-1.0, 1.0).acos()).to_degrees();
    assert!(off < 1e-6, "a point says nothing of a turn, yet the body turned {off:.3e} deg");
    assert!(body.shift.length() < 1e-6, "the body stands at {:?}, not on the origin", body.shift);
}
