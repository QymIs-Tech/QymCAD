//! A RELATION TIES TWO MEASURED FREEDOMS BY ITS RATIO: `driven = ratio x driver + phase`. Without it the second wheel
//! does not move; a gear of ratio -2 turns it -60 deg for 30 and takes its last freedom, its axle staying put; the
//! ratio acts as a number (1, 2, 4, -1); past half a turn and across the +-180 deg seam the driven wheel moves
//! smoothly; a linear relation, a rack and pinion and a screw are the same row with other units; a relation keeps both
//! its joints in one group; laid with the phase where the bodies stand it moves nothing; on turned anchors and far
//! from the origin it holds the same; a relation on a joint the problem lacks, or on a slot that is no freedom, is
//! refused.
//!
//! The period of the residual (`the_period_of_a_relation_follows_from_what_it_relates`) is a rule private to the crate
//! here (`ratio_period`); the seam and the half turn above hold it from outside.

use qymcad_math::{Angle, Length, Placement, Vec3};
use qymcad_solver::assembly::{
    Amount, Anchoring, AsmProblem, AsmRefusal, AsmVerdict, JointKind, MateKey, Relation, SlotIndex, SlotRef, solve,
};

use crate::fixtures::{Assembly, Ends, anchor, at, poses, request, turn};
use crate::limits::in_slot;
use crate::slots::reading;

fn turned_by(deg: f64) -> Amount {
    Amount::Turn(Angle::degrees(deg))
}

fn travel(mm: f64) -> Amount {
    Amount::Travel(Length::mm(mm))
}

/// The turn of a body about world Z, degrees: where its X axis points.
fn spin(pose: Placement) -> f64 {
    let x = pose.rotation.apply(Vec3 { x: 1.0, y: 0.0, z: 0.0 });
    x.y.atan2(x.x).to_degrees()
}

/// Two wheels on revolute joints 50 mm apart, the first driven, the second free; both on one housing, or each on a
/// housing of its own; the anchors laid by `frame` on every body.
struct Wheels {
    problem: AsmProblem,
    driver: MateKey,
    driven: MateKey,
}

/// How the wheels are laid.
struct Laying {
    /// Each wheel on a grounded housing of its own.
    housings: Housings,
    /// The anchor frame of every joint, on every body.
    frame: Placement,
    /// Where the pair stands.
    shift: Vec3,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Housings {
    One,
    Two,
}

const PLAIN: Laying = Laying { housings: Housings::One, frame: Placement::IDENTITY, shift: Vec3::ZERO };

fn wheels(drive_deg: f64, laying: &Laying) -> Wheels {
    let mut a = Assembly::new();
    let housing = a.body(at(laying.shift), Anchoring::Grounded);
    let second_housing = match laying.housings {
        Housings::One => housing,
        Housings::Two => a.body(at(laying.shift), Anchoring::Grounded),
    };
    let apart = Vec3 { x: 50.0, y: 0.0, z: 0.0 };
    let first_wheel = a.body(at(laying.shift), Anchoring::Free);
    let second_wheel = a.body(at(laying.shift + apart), Anchoring::Free);
    let hub = |shift: Vec3| Placement { rotation: laying.frame.rotation, shift: laying.frame.shift + shift };
    let driver = a.joint_driven(
        JointKind::Revolute,
        Ends { first: anchor(housing, hub(Vec3::ZERO)), second: anchor(first_wheel, laying.frame) },
        in_slot(SlotIndex::First, turned_by(drive_deg)),
    );
    let follower = a.joint(
        JointKind::Revolute,
        Ends { first: anchor(second_housing, hub(apart)), second: anchor(second_wheel, laying.frame) },
    );
    Wheels { problem: a.problem, driver, driven: follower }
}

fn first_slot(mate: MateKey) -> SlotRef {
    SlotRef { mate, slot: SlotIndex::First }
}

fn gear(wheels: &mut Wheels, ratio: f64) {
    wheels.problem.relations.push(Relation {
        key: MateKey { raw: 9_001 },
        driver: first_slot(wheels.driver),
        driven: first_slot(wheels.driven),
        ratio,
        phase: turned_by(0.0),
    });
}

/// A turn from one angle to another, degrees.
#[derive(Clone, Copy)]
struct Turn {
    from: f64,
    to: f64,
}

/// The shortest turn from `from` to `to`, degrees, in (-180, 180].
fn turn_between(turn: Turn) -> f64 {
    (turn.to - turn.from + 540.0).rem_euclid(360.0) - 180.0
}

#[test]
fn without_a_relation_the_second_wheel_stands_and_one_freedom_is_left() {
    let w = wheels(30.0, &PLAIN);
    let solution = solve(&w.problem, &request(1));
    let at = poses(&solution);
    assert_eq!(solution.groups()[0].verdict, AsmVerdict::Held);
    assert!((spin(at[1]) - 30.0).abs() < 1e-6, "the driving wheel turned {}", spin(at[1]));
    assert!(spin(at[2]).abs() < 1e-6, "the second wheel turned {} with no relation", spin(at[2]));
    assert_eq!(solution.groups()[0].freedom, 1, "the turn of the second wheel is left");
}

#[test]
fn a_gear_turns_the_second_wheel_by_its_ratio_and_takes_its_freedom() {
    let mut w = wheels(30.0, &PLAIN);
    gear(&mut w, -2.0);
    let solution = solve(&w.problem, &request(1));
    let at = poses(&solution);
    assert_eq!(solution.groups()[0].verdict, AsmVerdict::Held, "{:?}", solution.groups());
    assert!((spin(at[1]) - 30.0).abs() < 1e-6, "the driving wheel left its 30 deg: {}", spin(at[1]));
    assert!((spin(at[2]) + 60.0).abs() < 1e-4, "the driven wheel at {}, wants -60", spin(at[2]));
    assert_eq!(solution.groups()[0].freedom, 0, "the relation takes the last freedom");
    let axle = at[2].shift - Vec3 { x: 50.0, y: 0.0, z: 0.0 };
    assert!(axle.length() < 1e-6, "the driven wheel left its axle: {:?}", at[2].shift);
}

#[test]
fn the_ratio_acts_as_a_number_and_a_negative_one_turns_the_other_way() {
    let mut failures = Vec::new();
    for ratio in [1.0, 2.0, 4.0, -1.0] {
        let mut w = wheels(20.0, &PLAIN);
        gear(&mut w, ratio);
        let solution = solve(&w.problem, &request(1));
        let got = spin(poses(&solution)[2]);
        if solution.groups()[0].verdict != AsmVerdict::Held {
            failures.push(format!("ratio {ratio}: not held, {:?}", solution.groups()[0].verdict));
        } else if (got - 20.0 * ratio).abs() > 1e-4 {
            failures.push(format!("ratio {ratio}: the driven wheel at {got:.6}, wants {}", 20.0 * ratio));
        }
    }
    assert!(failures.is_empty(), "the ratio is not kept:\n  {}", failures.join("\n  "));
}

/// The driver at 170 deg and a ratio of 2 put the driven wheel at 340 deg, which its measure reads as -20: a residual
/// without a period would chase a 180 deg miss that has no solution.
#[test]
fn past_half_a_turn_a_gear_still_holds() {
    let mut w = wheels(170.0, &PLAIN);
    gear(&mut w, 2.0);
    let solution = solve(&w.problem, &request(1));
    assert_eq!(solution.groups()[0].verdict, AsmVerdict::Held, "{:?}", solution.groups());
    let got = spin(poses(&solution)[2]);
    assert!(turn_between(Turn { from: got, to: -20.0 }).abs() < 1e-3, "the driven wheel at {got:.6}, wants 340 = -20");
}

/// The driver walked from 80 to 100 deg by single degrees, a ratio of 2: the driven wheel sweeps 160 to 200 deg across
/// the seam of its measure, two degrees a step, never yanked.
#[test]
fn the_driven_wheel_moves_smoothly_across_the_seam_of_its_measure() {
    let mut before: Option<f64> = None;
    let mut jumps = Vec::new();
    let mut steps = 0_u32;
    for k in 0..=20_u32 {
        let drive = 80.0 + f64::from(k);
        let mut w = wheels(drive, &PLAIN);
        gear(&mut w, 2.0);
        let solution = solve(&w.problem, &request(1));
        assert_eq!(solution.groups()[0].verdict, AsmVerdict::Held, "at {drive} deg: {:?}", solution.groups());
        let got = spin(poses(&solution)[2]);
        if let Some(last) = before {
            let step = turn_between(Turn { from: last, to: got });
            if (step - 2.0).abs() > 0.01 {
                jumps.push(format!("at {drive} deg the driven wheel stepped {step:.4} deg instead of 2"));
            }
            steps += 1;
        }
        before = Some(got);
    }
    assert_eq!(steps, 20, "twenty steps are compared");
    assert!(jumps.is_empty(), "the driven wheel jumps:\n  {}", jumps.join("\n  "));
}

/// Two sliders along Z on one rail, 40 mm apart: the first driven 20 mm, the second tied at twice its travel.
#[test]
fn a_linear_relation_makes_one_slider_travel_twice_the_other() {
    let mut a = Assembly::new();
    let rail = a.body(Placement::IDENTITY, Anchoring::Grounded);
    let first_car = a.body(Placement::IDENTITY, Anchoring::Free);
    let second_car = a.body(at(Vec3 { x: 0.0, y: 40.0, z: 0.0 }), Anchoring::Free);
    let driver = a.joint_driven(
        JointKind::Slider(qymcad_solver::assembly::AxisIndex::Z),
        Ends { first: anchor(rail, Placement::IDENTITY), second: anchor(first_car, Placement::IDENTITY) },
        in_slot(SlotIndex::Second, travel(20.0)),
    );
    let follower = a.joint(
        JointKind::Slider(qymcad_solver::assembly::AxisIndex::Z),
        Ends {
            first: anchor(rail, at(Vec3 { x: 0.0, y: 40.0, z: 0.0 })),
            second: anchor(second_car, Placement::IDENTITY),
        },
    );
    let along = |mate| SlotRef { mate, slot: SlotIndex::Second };
    a.problem.relations.push(Relation {
        key: MateKey { raw: 9_002 },
        driver: along(driver),
        driven: along(follower),
        ratio: 2.0,
        phase: travel(0.0),
    });
    let solution = solve(&a.problem, &request(1));
    let at = poses(&solution);
    assert_eq!(solution.groups()[0].verdict, AsmVerdict::Held, "{:?}", solution.groups());
    assert!((at[1].shift.z - 20.0).abs() < 1e-6, "the first slider travelled {}", at[1].shift.z);
    assert!((at[2].shift.z - 40.0).abs() < 1e-4, "the second slider travelled {}, wants 40", at[2].shift.z);
    assert_eq!(solution.groups()[0].freedom, 0, "the relation takes the freedom of the second slider");
}

/// A pinion turned a quarter, a rack along world X tied at 60 mm a turn: the rack travels 15 mm.
#[test]
fn a_rack_and_pinion_moves_the_rack_by_its_travel_per_turn() {
    let mut a = Assembly::new();
    let housing = a.body(Placement::IDENTITY, Anchoring::Grounded);
    let pinion = a.body(Placement::IDENTITY, Anchoring::Free);
    let rack = a.body(at(Vec3 { x: 0.0, y: 30.0, z: 0.0 }), Anchoring::Free);
    let quarter = core::f64::consts::FRAC_PI_2;
    let along_x = Placement { rotation: turn(Vec3 { x: 0.0, y: 1.0, z: 0.0 }, quarter), shift: Vec3::ZERO };
    let rail = Placement { shift: Vec3 { x: 0.0, y: 30.0, z: 0.0 }, ..along_x };
    let pinion_joint = a.joint_driven(
        JointKind::Revolute,
        Ends { first: anchor(housing, Placement::IDENTITY), second: anchor(pinion, Placement::IDENTITY) },
        in_slot(SlotIndex::First, turned_by(90.0)),
    );
    let slide = a.joint(
        JointKind::Slider(qymcad_solver::assembly::AxisIndex::Z),
        Ends { first: anchor(housing, rail), second: anchor(rack, along_x) },
    );
    a.problem.relations.push(Relation {
        key: MateKey { raw: 9_003 },
        driver: first_slot(pinion_joint),
        driven: SlotRef { mate: slide, slot: SlotIndex::Second },
        ratio: 60.0 / 360.0,
        phase: travel(0.0),
    });
    let solution = solve(&a.problem, &request(1));
    assert_eq!(solution.groups()[0].verdict, AsmVerdict::Held, "{:?}", solution.groups());
    let x = poses(&solution)[2].shift.x;
    assert!((x - 15.0).abs() < 1e-4, "a quarter turn at 60 mm a turn moved the rack {x:.6}, wants 15");
}

/// A bolt in a nut on one cylindrical joint, turned a quarter, its travel tied to its turn at a pitch of 2.5 mm: it
/// goes 0.625 mm along, and nothing is left free. A quarter, not a half: at 180 deg the travel is two-valued.
#[test]
fn a_screw_ties_the_turn_and_the_travel_of_one_joint() {
    let mut a = Assembly::new();
    let nut = a.body(Placement::IDENTITY, Anchoring::Grounded);
    let bolt = a.body(Placement::IDENTITY, Anchoring::Free);
    let thread = a.joint_driven(
        JointKind::Cylindrical,
        Ends { first: anchor(nut, Placement::IDENTITY), second: anchor(bolt, Placement::IDENTITY) },
        in_slot(SlotIndex::First, turned_by(90.0)),
    );
    a.problem.relations.push(Relation {
        key: MateKey { raw: 9_004 },
        driver: first_slot(thread),
        driven: SlotRef { mate: thread, slot: SlotIndex::Second },
        ratio: 2.5 / 360.0,
        phase: travel(0.0),
    });
    let solution = solve(&a.problem, &request(1));
    let bolt_at = poses(&solution)[1];
    assert_eq!(solution.groups()[0].verdict, AsmVerdict::Held, "{:?}", solution.groups());
    assert!((spin(bolt_at) - 90.0).abs() < 1e-6, "the bolt turned {}", spin(bolt_at));
    assert!((bolt_at.shift.z - 0.625).abs() < 1e-4, "the bolt went {} along, wants 0.625", bolt_at.shift.z);
    assert_eq!(solution.groups()[0].freedom, 0, "the turn is driven and the screw takes the travel");
}

/// Each wheel on a housing of its own: two groups; tied by a gear, one.
#[test]
fn a_relation_keeps_both_its_joints_in_one_group() {
    let apart = Laying { housings: Housings::Two, ..PLAIN };
    let loose = wheels(30.0, &apart);
    assert_eq!(solve(&loose.problem, &request(1)).groups().len(), 2, "two wheels on two housings, untied");
    let mut tied = wheels(30.0, &apart);
    gear(&mut tied, -2.0);
    let solution = solve(&tied.problem, &request(1));
    assert_eq!(solution.groups().len(), 1, "a relation splits its joints apart: {:?}", solution.groups());
    assert!((spin(poses(&solution)[3]) + 60.0).abs() < 1e-4, "the driven wheel ignores the relation");
}

/// A relation laid with the phase the bodies stand at: the driven wheel at 17 deg and the driver at 0 stay put; the
/// driver then turned 10 deg turns the driven wheel 20 deg on, to 37.
#[test]
fn a_relation_laid_with_the_phase_where_the_bodies_stand_moves_nothing() {
    let mut w = wheels(0.0, &PLAIN);
    w.problem.bodies[2].pose.rotation = turn(Vec3 { x: 0.0, y: 0.0, z: 1.0 }, 17.0_f64.to_radians());
    let at_rest = solve(&w.problem, &request(1));
    assert!((spin(poses(&at_rest)[2]) - 17.0).abs() < 1e-3, "setup: the driven wheel stands at 17");
    let relation = Relation {
        key: MateKey { raw: 9_005 },
        driver: first_slot(w.driver),
        driven: first_slot(w.driven),
        ratio: 2.0,
        phase: turned_by(17.0),
    };
    w.problem.relations.push(relation);
    let laid = solve(&w.problem, &request(1));
    let after = spin(poses(&laid)[2]);
    assert!((after - 17.0).abs() < 1e-3, "laying the relation turned the driven wheel from 17 to {after:.4}");
    w.problem.mates[0].drive = in_slot(SlotIndex::First, turned_by(10.0));
    let moved = spin(poses(&solve(&w.problem, &request(1)))[2]);
    assert!((moved - 37.0).abs() < 1e-2, "the driver went 10 deg, the driven wheel to {moved:.4}, wants 37");
}

/// The same gear on anchors turned a quarter about X (the axles along -Y), and the pair 1 000 and 2 000 mm from the
/// origin: the readings keep `driven = -2 x driver` and the group holds.
#[test]
fn a_gear_holds_its_ratio_on_turned_anchors_and_far_from_the_origin() {
    let mut failures = Vec::new();
    let quarter = core::f64::consts::FRAC_PI_2;
    let turned = Placement { rotation: turn(Vec3 { x: 1.0, y: 0.0, z: 0.0 }, quarter), shift: Vec3::ZERO };
    let layings = [
        Laying { frame: turned, ..PLAIN },
        Laying { shift: Vec3 { x: 1_000.0, y: 2_000.0, z: 0.0 }, ..PLAIN },
        Laying { frame: turned, shift: Vec3 { x: -1_000.0, y: 2_000.0, z: 500.0 }, housings: Housings::One },
    ];
    for (k, laying) in layings.iter().enumerate() {
        for drive in [30.0, -45.0] {
            let mut w = wheels(drive, laying);
            gear(&mut w, -2.0);
            let solution = solve(&w.problem, &request(1));
            if solution.groups()[0].verdict != AsmVerdict::Held {
                failures.push(format!("laying {k}, {drive} deg: not held, {:?}", solution.groups()[0].verdict));
                continue;
            }
            let driver = reading(&solution, first_slot(w.driver));
            let follows = reading(&solution, first_slot(w.driven));
            let kept = match driver {
                Some(turned) => {
                    follows.is_some_and(|read| turn_between(Turn { from: -2.0 * turned, to: read }).abs() < 1e-3)
                }
                None => false,
            };
            if !kept {
                failures.push(format!("laying {k}, {drive} deg: the driver reads {driver:?}, the driven {follows:?}"));
            }
        }
    }
    assert!(failures.is_empty(), "a gear on turned anchors:\n  {}", failures.join("\n  "));
}

/// A slider driven 10 mm and a pin in a slot tied to it one to one: the pin travels 10 mm along its slot.
#[test]
fn the_travel_of_a_pin_in_its_slot_is_tied_by_a_relation_too() {
    let mut a = Assembly::new();
    let frame = a.body(Placement::IDENTITY, Anchoring::Grounded);
    let car = a.body(Placement::IDENTITY, Anchoring::Free);
    let pin = a.body(at(Vec3 { x: 0.0, y: 50.0, z: 0.0 }), Anchoring::Free);
    let slide = a.joint_driven(
        JointKind::Slider(qymcad_solver::assembly::AxisIndex::Z),
        Ends { first: anchor(frame, Placement::IDENTITY), second: anchor(car, Placement::IDENTITY) },
        in_slot(SlotIndex::Second, travel(10.0)),
    );
    let slot = a.joint(
        JointKind::PinSlot,
        Ends { first: anchor(frame, at(Vec3 { x: 0.0, y: 50.0, z: 0.0 })), second: anchor(pin, Placement::IDENTITY) },
    );
    let pin_travel = SlotRef { mate: slot, slot: SlotIndex::Second };
    a.problem.relations.push(Relation {
        key: MateKey { raw: 9_006 },
        driver: SlotRef { mate: slide, slot: SlotIndex::Second },
        driven: pin_travel,
        ratio: 1.0,
        phase: travel(0.0),
    });
    let solution = solve(&a.problem, &request(1));
    assert_eq!(solution.groups()[0].verdict, AsmVerdict::Held, "{:?}", solution.groups());
    let read = reading(&solution, pin_travel);
    assert!(read.is_some_and(|mm| (mm - 10.0).abs() < 1e-4), "the pin read {read:?} along its slot, wants 10");
}

/// A relation to a joint the problem does not have, and one on the turn of a slider (a setting, no freedom): both
/// refused by name; the wheel driven to 30 deg solves as without them.
#[test]
fn a_relation_that_cannot_work_is_refused_by_name() {
    let mut a = Assembly::new();
    let housing = a.body(Placement::IDENTITY, Anchoring::Grounded);
    let wheel = a.body(Placement::IDENTITY, Anchoring::Free);
    let car = a.body(at(Vec3 { x: 0.0, y: 80.0, z: 0.0 }), Anchoring::Free);
    let driver = a.joint_driven(
        JointKind::Revolute,
        Ends { first: anchor(housing, Placement::IDENTITY), second: anchor(wheel, Placement::IDENTITY) },
        in_slot(SlotIndex::First, turned_by(30.0)),
    );
    let rail = at(Vec3 { x: 0.0, y: 80.0, z: 0.0 });
    let slide = a.joint(
        JointKind::Slider(qymcad_solver::assembly::AxisIndex::Z),
        Ends { first: anchor(housing, rail), second: anchor(car, Placement::IDENTITY) },
    );
    let ghost = MateKey { raw: 9_007 };
    let setting = MateKey { raw: 9_008 };
    let tie = |key, driven| Relation { key, driver: first_slot(driver), driven, ratio: 1.0, phase: turned_by(0.0) };
    a.problem.relations.push(tie(ghost, first_slot(MateKey { raw: 404 })));
    a.problem.relations.push(tie(setting, first_slot(slide)));
    let solution = solve(&a.problem, &request(1));
    for relation in [ghost, setting] {
        assert!(
            solution.refusals().contains(&AsmRefusal::LooseRelation { relation }),
            "{relation:?} is not refused: {:?}",
            solution.refusals()
        );
    }
    assert!((spin(poses(&solution)[1]) - 30.0).abs() < 1e-6, "a refused relation spoilt the wheel");
}

/// THE PERIOD OF A GEAR FOLLOWS FROM ITS RATIO: a gear of 2, 1:2, 3:2, 17:53 and the square root of two, the driver at
/// 100, 190, 370 and 725 deg, each driver and ratio solved alone: the driven wheel stands at the ratio times the turn
/// of the driver, a whole turn of it aside. A ratio of 1:2 repeats its configuration twice a turn and 17:53 fifty-three
/// times, so a period of one turn breaks it past half a turn; an irrational ratio never repeats, and a period made up
/// for it would hold the wrong wheel.
#[test]
fn a_gear_holds_its_ratio_far_round_whatever_its_ratio() {
    let mut failures = Vec::new();
    for ratio in [2.0, 0.5, 1.5, 17.0 / 53.0, core::f64::consts::SQRT_2] {
        for drive in [100.0, 190.0, 370.0, 725.0] {
            let mut w = wheels(drive, &PLAIN);
            gear(&mut w, ratio);
            let solution = solve(&w.problem, &request(1));
            if solution.groups()[0].verdict != AsmVerdict::Held {
                failures.push(format!("ratio {ratio:.4} at {drive}: {:?}", solution.groups()[0].verdict));
                continue;
            }
            let got = spin(poses(&solution)[2]);
            let off = turn_between(Turn { from: got, to: ratio * drive });
            if off.abs() > 1e-3 {
                failures.push(format!("ratio {ratio:.4} at {drive}: the driven wheel stands {off:.4} deg off"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// WHEELS TURNING FAR FROM THEIR ORIGINS SETTLE UNDER A RELATION: each wheel's hub stands 100 mm off the origin
/// of its body - a lever as long - with two housings, the driver at 15, 45, 90 and 135 deg, a gear of 1: the
/// driven wheel turns as far, held.
#[test]
fn wheels_turning_far_from_their_origins_settle_under_a_relation() {
    let lever = Laying { frame: at(Vec3 { x: 100.0, y: 0.0, z: 10.0 }), housings: Housings::Two, ..PLAIN };
    let mut failures = Vec::new();
    for drive in [15.0, 45.0, 90.0, 135.0] {
        let mut w = wheels(drive, &lever);
        gear(&mut w, 1.0);
        let solution = solve(&w.problem, &request(1));
        if solution.groups()[0].verdict != AsmVerdict::Held {
            failures.push(format!("{drive} deg: not held, {:?}", solution.groups()[0].verdict));
            continue;
        }
        let follows = reading(&solution, first_slot(w.driven));
        if follows.is_none_or(|read| turn_between(Turn { from: drive, to: read }).abs() > 1e-4) {
            failures.push(format!("{drive} deg: the tied wheel reads {follows:?}"));
        }
    }
    assert!(failures.is_empty(), "turns far from the origin:\n  {}", failures.join("\n  "));
}
