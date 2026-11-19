//! A RELATION OF A DOCUMENT TIES ITS JOINTS AS IT SAYS: two wheels each turning on a housing, the housings grounded,
//! the second pair standing at x = 60 and, for the probes of a turned anchor, the second wheel turned half a turn about
//! X so its anchor faces its housing head-on. A gear of ratio 2 turns the second wheel 60 deg as the first is driven
//! 30, deleted it leaves the second where it stood; reversed it turns it -60; laid between wheels standing at 5 and 17
//! deg it moves nothing and ties what follows; a relation that cannot work is refused by its words; a reversed gear
//! of 2.5 survives a save and an open; on a turned anchor a gear and a linear relation drive the second the way its
//! own joint reads.

use qymcad_doc::{RelationRec, Value};
use qymcad_math::{Angle, Rotation3, Unit3, Vec3};
use qymcad_session::{FileOutcome, FileRequest, UnsavedAnswer};

use super::*;

/// Whether the second pair stands turned half a turn about X.
#[derive(Clone, Copy, Debug)]
enum Stand {
    Straight,
    Turned,
}

/// Two housings, each grounded with a part on it held by a joint of `kind`, the second pair at x = 60.
struct Pairs {
    first_joint: Id<JointRec>,
    second_joint: Id<JointRec>,
    first_part: Id<ComponentRec>,
    second_part: Id<ComponentRec>,
}

fn pairs(bench: &mut Bench, kind: JointKind, stand: Stand) -> Pairs {
    let first_housing = bench.part();
    let first_part = bench.new_part(Placement::IDENTITY);
    let beside = Vec3 { x: 60.0, y: 0.0, z: 0.0 };
    let second_housing = bench.new_part(Placement::shift(beside));
    let rotation = match stand {
        Stand::Straight => Rotation3::IDENTITY,
        Stand::Turned => Rotation3::about(Unit3::X, Angle::degrees(180.0)),
    };
    let second_part = bench.new_part(Placement { rotation, shift: beside });
    for housing in [first_housing, second_housing] {
        let ground = SetGrounding { component: housing, grounding: Grounding::Grounded };
        let _grounded = bench.run(&OpRequest::Assembly(AssemblyOp::Ground(ground)));
    }
    let first_joint = joined(bench, kind, Ends { first: first_housing, second: first_part });
    let second_joint = joined(bench, kind, Ends { first: second_housing, second: second_part });
    bench.settle();
    Pairs { first_joint, second_joint, first_part, second_part }
}

/// The drive of `slot` of `joint`.
fn drive(joint: Id<JointRec>, slot: JointSlot) -> ValueKey {
    ValueKey::Joint(JointValue { joint, slot, role: SlotRole::Drive })
}

/// `key` set to `value` and the assembly settled.
fn driven(bench: &mut Bench, key: ValueKey, value: f64) {
    let _set = bench.set(key, ValueInput::Literal(value));
    bench.settle();
}

/// How far `part` stands turned about its housing's Z, deg: the way its X axis points, in its housing's frame.
fn spin(bench: &Bench, part: Id<ComponentRec>, stand: Stand) -> Option<f64> {
    let x = pose(bench, part)?.x;
    let y = match stand {
        Stand::Straight => x.y,
        Stand::Turned => -x.y,
    };
    Some(y.atan2(x.x).to_degrees())
}

/// The relation of `kind` from the first joint of `pairs` to the second, tied as `how` says, laid.
fn related(bench: &mut Bench, pairs: &Pairs, kind: RelationKind, how: Tie) -> OpOutcome {
    let relation = NewRelation {
        kind,
        first: RelationSlot { joint: pairs.first_joint, slot: how.slot },
        second: RelationSlot { joint: pairs.second_joint, slot: how.slot },
        ratio: ValueInput::Literal(how.ratio),
        sense: how.sense,
    };
    let outcome = bench.outcome(&OpRequest::Assembly(AssemblyOp::AddRelation(relation)));
    bench.settle();
    outcome
}

/// How a relation ties: the slot of both joints, the ratio and the sense.
#[derive(Clone, Copy)]
struct Tie {
    slot: JointSlot,
    ratio: f64,
    sense: RelationSense,
}

/// The relation the outcome made.
fn relation_of(outcome: &OpOutcome) -> Option<Id<RelationRec>> {
    let OpOutcome::Done { made, .. } = outcome else { return None };
    made.iter().find_map(|id| if let AnyId::Relation(r) = id { Some(*r) } else { None })
}

#[test]
fn a_gear_of_a_document_drives_the_second_wheel_and_deleted_frees_it() {
    let mut bench = Bench::new("relation-gear");
    let p = pairs(&mut bench, JointKind::Revolute, Stand::Straight);
    let gear = Tie { slot: hinge_turn(), ratio: 2.0, sense: RelationSense::Same };
    let laid = related(&mut bench, &p, RelationKind::Gear, gear);
    let relation = relation_of(&laid).expect("the gear laid");
    driven(&mut bench, drive(p.first_joint, hinge_turn()), 30.0);
    let first = spin(&bench, p.first_part, Stand::Straight);
    let second = spin(&bench, p.second_part, Stand::Straight);
    assert!(first.is_some_and(|s| (s - 30.0).abs() < 1e-4), "the driving wheel stands at {first:?}, not 30");
    assert!(second.is_some_and(|s| (s - 60.0).abs() < 1e-3), "with a ratio of 2 the driven wheel stands at {second:?}");
    let _gone = bench.run(&OpRequest::Assembly(AssemblyOp::DeleteRelation(relation)));
    driven(&mut bench, drive(p.first_joint, hinge_turn()), 45.0);
    let freed = spin(&bench, p.second_part, Stand::Straight);
    assert!(freed.is_some_and(|s| (s - 60.0).abs() < 1e-3), "the relation deleted, the driven wheel went to {freed:?}");
}

#[test]
fn a_reversed_gear_turns_the_second_wheel_the_other_way() {
    let mut bench = Bench::new("relation-reversed");
    let p = pairs(&mut bench, JointKind::Revolute, Stand::Straight);
    let gear = Tie { slot: hinge_turn(), ratio: 2.0, sense: RelationSense::Reversed };
    let _laid = related(&mut bench, &p, RelationKind::Gear, gear);
    driven(&mut bench, drive(p.first_joint, hinge_turn()), 30.0);
    let second = spin(&bench, p.second_part, Stand::Straight);
    assert!(
        second.is_some_and(|s| (s + 60.0).abs() < 1e-3),
        "reversed, the driven wheel stands at {second:?}, not -60"
    );
}

/// The drive `key` let go as the lock of the joint's card lets it go: cleared, every part written where the solve left
/// it in the same step ([`qymcad_ops::stay_where_solved`]).
fn let_go(bench: &mut Bench, key: ValueKey) {
    let clear = OpRequest::Value(ValueOp::ClearValue(key));
    let pull = {
        let read = bench.session.read();
        qymcad_ops::stay_where_solved(read.doc(), &read.facts())
    };
    let request = match pull {
        Some(pull) => OpRequest::Batch(qymcad_ops::Batch {
            steps: vec![
                qymcad_ops::BatchStep { at: None, does: qymcad_ops::StepDoes::Request(clear) },
                qymcad_ops::BatchStep {
                    at: None,
                    does: qymcad_ops::StepDoes::Request(OpRequest::Assembly(AssemblyOp::Pull(pull))),
                },
            ],
        }),
        None => clear,
    };
    let _freed = bench.run(&request);
}

#[test]
fn a_relation_laid_moves_nothing_and_ties_what_follows() {
    let mut bench = Bench::new("relation-phase");
    let p = pairs(&mut bench, JointKind::Revolute, Stand::Straight);
    driven(&mut bench, drive(p.first_joint, hinge_turn()), 5.0);
    driven(&mut bench, drive(p.second_joint, hinge_turn()), 17.0);
    let before = spin(&bench, p.second_part, Stand::Straight).expect("the driven wheel placed");
    assert!((before - 17.0).abs() < 1e-3, "GUARD: the driven wheel stands at {before}, not 17");
    let_go(&mut bench, drive(p.second_joint, hinge_turn()));
    let gear = Tie { slot: hinge_turn(), ratio: 2.0, sense: RelationSense::Same };
    let _laid = related(&mut bench, &p, RelationKind::Gear, gear);
    let after = spin(&bench, p.second_part, Stand::Straight).expect("the driven wheel placed");
    assert!((after - before).abs() < 1e-3, "laying the gear turned the driven wheel from {before} to {after}");
    driven(&mut bench, drive(p.first_joint, hinge_turn()), 15.0);
    let moved = spin(&bench, p.second_part, Stand::Straight).expect("the driven wheel placed");
    assert!((moved - (before + 20.0)).abs() < 1e-2, "the driver went 10 more, the driven wheel stands at {moved}");
}

#[test]
fn a_relation_that_cannot_work_is_refused_by_its_words() {
    let mut bench = Bench::new("relation-refused");
    // a cylindrical joint turns and travels: each cause is asked alone, by a pair that breaks it and nothing else
    let p = pairs(&mut bench, JointKind::Cylindrical, Stand::Straight);
    let slot_of = |motion: RelationMotion| {
        JointSlot::ALL
            .into_iter()
            .find(|s| slot_motion(JointKind::Cylindrical, *s) == Some(motion))
            .expect("a slot of the cylindrical joint")
    };
    let turn = slot_of(RelationMotion::Turn);
    let travel = slot_of(RelationMotion::Travel);
    let on = |joint, slot| RelationSlot { joint, slot };
    let base = NewRelation {
        kind: RelationKind::Gear,
        first: on(p.first_joint, turn),
        second: on(p.first_joint, turn),
        ratio: ValueInput::Literal(2.0),
        sense: RelationSense::Same,
    };
    let cases = [
        Refused { words: "relation-same-slot", request: base.clone() },
        Refused {
            words: "relation-needs-two-joints",
            request: NewRelation { kind: RelationKind::RackPinion, second: on(p.first_joint, travel), ..base.clone() },
        },
        Refused {
            words: "relation-needs-one-joint",
            request: NewRelation { kind: RelationKind::Screw, second: on(p.second_joint, travel), ..base.clone() },
        },
        Refused {
            words: "relation-needs-travel",
            request: NewRelation { kind: RelationKind::Linear, second: on(p.second_joint, turn), ..base.clone() },
        },
    ];
    let mut failures = Vec::new();
    for case in cases {
        let refusal = bench.refused(&OpRequest::Assembly(AssemblyOp::AddRelation(case.request)));
        let said = format!("{:?}", refusal.cause);
        if !said.contains(case.words) {
            failures.push(format!("{}: refused as {said}", case.words));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A relation refused and the words it is refused by.
struct Refused {
    words: &'static str,
    request: NewRelation,
}

#[test]
fn a_reversed_gear_of_two_and_a_half_survives_a_save_and_an_open() {
    let mut bench = Bench::new("relation-saved");
    let p = pairs(&mut bench, JointKind::Revolute, Stand::Straight);
    let gear = Tie { slot: hinge_turn(), ratio: 2.5, sense: RelationSense::Reversed };
    let relation = relation_of(&related(&mut bench, &p, RelationKind::Gear, gear)).expect("the gear laid");
    let path = bench.folder().join("gears.qcad");
    assert!(matches!(bench.session.file(FileRequest::SaveAs(path.clone())), FileOutcome::Started(_)));
    bench.settle();
    let saved: RelationRec = bench.session.read().doc().relation(relation).cloned().expect("the gear");
    let mut again = bench.next_run();
    let _opened = again.session.file(FileRequest::Open(path));
    let _answered = again.session.unsaved(UnsavedAnswer::Discard);
    again.settle();
    let read: Option<RelationRec> = again.session.read().doc().relation(relation).cloned();
    let Some(read) = read else { panic!("the gear is gone after an open") };
    assert_eq!(read.kind, RelationKind::Gear, "the kind");
    assert_eq!(read.ratio, Value::literal(2.5), "the ratio");
    assert_eq!(read.sense, RelationSense::Reversed, "the sense");
    assert_eq!(read.first, saved.first, "the slot the gear drives by");
    assert_eq!(read.second, saved.second, "the slot the gear drives");
}

/// What is wrong when the first joint of `kind` on a turned anchor is driven 10 further from 0, tied by `tie` to the
/// second.
fn on_a_turned_anchor(kind: JointKind, relation: RelationKind, tie: Tie) -> Option<String> {
    let mut bench = Bench::new(&format!("relation-turned-{relation:?}"));
    let p = pairs(&mut bench, kind, Stand::Turned);
    for joint in [p.first_joint, p.second_joint] {
        driven(&mut bench, drive(joint, tie.slot), 0.0);
    }
    let Some(start) = pose(&bench, p.second_part) else { return Some("the second part is not placed".to_owned()) };
    let_go(&mut bench, drive(p.second_joint, tie.slot));
    let _laid = related(&mut bench, &p, relation, tie);
    driven(&mut bench, drive(p.first_joint, tie.slot), 10.0);
    let second = RelationSlot { joint: p.second_joint, slot: tie.slot };
    let reading = reading_in_units(&bench.session.read().facts(), kind, second);
    let Some(now) = pose(&bench, p.second_part) else { return Some("the second part is not placed".to_owned()) };
    let want = 10.0 * tie.ratio;
    if reading.is_none_or(|read| (read - want).abs() > 1e-3) {
        return Some(format!("the second joint reads {reading:?}, not {want}"));
    }
    // a part turned half a turn about X runs along -Z of the world and turns about it by the right hand
    let moved = match relation {
        RelationKind::Linear | RelationKind::RackPinion | RelationKind::Screw => start.origin.z - now.origin.z,
        RelationKind::Gear => (-now.x.y).atan2(now.x.x).to_degrees(),
    };
    ((moved - want).abs() > 1e-3).then(|| format!("the second moved {moved} its own way, not {want}"))
}

#[test]
fn on_a_turned_anchor_a_relation_drives_the_second_the_way_its_own_joint_reads() {
    let mut failures = Vec::new();
    let linear = Tie { slot: slider_travel(), ratio: 1.0, sense: RelationSense::Same };
    let gear = Tie { slot: hinge_turn(), ratio: 1.0, sense: RelationSense::Same };
    if let Some(why) = on_a_turned_anchor(JointKind::Slider, RelationKind::Linear, linear) {
        failures.push(format!("a linear relation of two sliders: {why}"));
    }
    if let Some(why) = on_a_turned_anchor(JointKind::Revolute, RelationKind::Gear, gear) {
        failures.push(format!("a gear of two wheels: {why}"));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
