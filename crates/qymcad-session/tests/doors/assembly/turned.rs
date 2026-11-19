//! A JOINT ON A TURNED ANCHOR MOVES ITS PART THE WAY ITS GIZMO SHOWS: two parts joined at their origins, the second
//! placed half a turn about X so the anchors face each other and the solve turns the first anchor itself. For every
//! kind and every freedom of it, the drive given 10 mm more (a travel) or 30 deg more (a turn) moves the second part
//! along the axis the gizmo lays the handle of that freedom on ([`hand_slots`]) by +10, or round it by +30 by the right
//! hand, and the field of the drive reads what was asked. On
//! the turned anchor a slider limited to 0..10 and driven to 50 stops at 10 along its arrow; a slider remade from the
//! same anchors, its part put back, reads, points and moves as the first did; a rigid joint held as the parts stand,
//! the second turned and aside, leaves it where it stood and brings it back when it is moved by hand. A pin
//! slot whose slot is turned a quarter runs along the slot.

use qymcad_doc::evaluate;
use qymcad_math::{Angle, AxisLine, Point3, Rotation3, Unit3, Vec3};
use qymcad_ops::{HandSlot, Specs};

use super::*;

/// The kinds that have a freedom.
const KINDS: [JointKind; 6] = [
    JointKind::Revolute,
    JointKind::Slider,
    JointKind::Cylindrical,
    JointKind::Planar,
    JointKind::Ball,
    JointKind::PinSlot,
];

/// How much more a travel is driven, mm.
const TRAVEL: f64 = 10.0;

/// How much more a turn is driven, deg.
const TURN: f64 = 30.0;

/// The points of the second part a turn is measured on, in its own frame: the one standing farthest off the axis.
const MARKS: [Point3; 3] =
    [Point3 { x: 10.0, y: 0.0, z: 0.0 }, Point3 { x: 0.0, y: 10.0, z: 0.0 }, Point3 { x: 0.0, y: 0.0, z: 10.0 }];

/// Two parts joined by `kind` at their origins, the second turned half a turn about X, the first grounded: the joint
/// and the second part.
fn on_a_turned_anchor(bench: &mut Bench, kind: JointKind) -> Turned {
    let first = bench.part();
    let turned = Placement { rotation: Rotation3::about(Unit3::X, Angle::degrees(180.0)), shift: Vec3::ZERO };
    let second = bench.new_part(turned);
    bench.ground(first);
    let joint = joined(bench, kind, Ends { first, second });
    bench.settle();
    Turned { joint, second }
}

/// A joint on a turned anchor and the part it moves.
struct Turned {
    joint: Id<JointRec>,
    second: Id<ComponentRec>,
}

/// Where the point `mark` of `part` stands now.
fn standing(bench: &Bench, part: Id<ComponentRec>, mark: Point3) -> Option<Point3> {
    bench.session.read().derived().assembly().poses.get(&part).map(|pose| pose.point(mark))
}

/// Where a point stood and where it stands.
#[derive(Clone, Copy)]
struct Went {
    from: Point3,
    to: Point3,
}

/// The angle, deg, a point went round `line`, by the right hand about its direction.
fn turned_round(line: AxisLine, went: Went) -> f64 {
    let dir = line.direction.get();
    let across = |p: Point3| {
        let off = p - line.origin;
        off - dir * off.dot(dir)
    };
    let a = across(went.from);
    let b = across(went.to);
    a.turn_about(b, line.direction).to_degrees()
}

/// The mark of the second part standing farthest off `line`.
fn mark_off(bench: &Bench, part: Id<ComponentRec>, line: AxisLine) -> Point3 {
    let off = |mark: Point3| {
        standing(bench, part, mark).map_or(0.0, |at| (at - line.origin).cross(line.direction.get()).length())
    };
    MARKS.into_iter().max_by(|a, b| off(*a).total_cmp(&off(*b))).expect("a mark")
}

/// What is wrong when the drive of `handle` of `turned` is given its step more.
fn stepped(bench: &mut Bench, turned: &Turned, handle: HandSlot) -> Option<String> {
    let step = match handle.motion {
        RelationMotion::Travel => TRAVEL,
        RelationMotion::Turn => TURN,
    };
    let mark = mark_off(bench, turned.second, handle.line);
    let before = standing(bench, turned.second, mark)?;
    let key = ValueKey::Joint(JointValue { joint: turned.joint, slot: handle.slot, role: SlotRole::Drive });
    let asked = handle.from + step;
    let outcome = bench.set(key.clone(), ValueInput::Literal(asked));
    bench.settle();
    if !matches!(outcome, OpOutcome::Done { .. }) {
        return Some(format!("the drive {asked} refused: {outcome:?}"));
    }
    let shown = evaluate(bench.session.read().doc().doc(), &Specs).number(&key).ok();
    if shown.is_none_or(|shown| (shown - asked).abs() > 1e-9) {
        return Some(format!("the field shows {shown:?}, {asked} was asked"));
    }
    let after = standing(bench, turned.second, mark)?;
    let dir = handle.line.direction.get();
    match handle.motion {
        RelationMotion::Travel => {
            let along = (after - before).dot(dir);
            let aside = ((after - before) - dir * along).length();
            (aside > 1e-6).then(|| format!("moved {aside:.6} off its arrow")).or_else(|| {
                ((along - step).abs() > 1e-6).then(|| format!("travelled {along:.6} along its arrow, not {step}"))
            })
        }
        RelationMotion::Turn => {
            let round = turned_round(handle.line, Went { from: before, to: after });
            ((round - step).abs() > 1e-6).then(|| format!("turned {round:.6} deg round its ring, not {step}"))
        }
    }
}

#[test]
fn every_freedom_on_a_turned_anchor_moves_its_part_along_its_handle_and_shows_what_was_asked() {
    let mut faults = Vec::new();
    for kind in KINDS {
        let slots: Vec<JointSlot> = {
            let mut bench = Bench::new(&format!("ported-turned-{kind:?}"));
            let turned = on_a_turned_anchor(&mut bench, kind);
            handles(&bench, turned.joint).iter().map(|handle| handle.slot).collect()
        };
        if slots.is_empty() {
            faults.push(format!("{kind:?}: no handle on the turned anchor"));
        }
        for slot in slots {
            let mut bench = Bench::new(&format!("ported-turned-{kind:?}-{slot:?}"));
            let turned = on_a_turned_anchor(&mut bench, kind);
            let Some(handle) = handles(&bench, turned.joint).into_iter().find(|handle| handle.slot == slot) else {
                faults.push(format!("{kind:?} {slot:?}: the handle is gone"));
                continue;
            };
            if let Some(fault) = stepped(&mut bench, &turned, handle) {
                faults.push(format!("{kind:?} {slot:?}: {fault}"));
            }
        }
    }
    assert!(faults.is_empty(), "a joint on a turned anchor:\n{}", faults.join("\n"));
}

/// The handle of the travel of `joint`.
fn travel_handle(bench: &Bench, joint: Id<JointRec>) -> HandSlot {
    first_travel(bench, joint).expect("a travel of the joint")
}

/// The drive of the travel of `joint` given `input`, the derived data settled.
fn driven(bench: &mut Bench, joint: Id<JointRec>, input: ValueInput) -> OpOutcome {
    let key = ValueKey::Joint(JointValue { joint, slot: slider_travel(), role: SlotRole::Drive });
    let outcome = bench.set(key, input);
    bench.settle();
    outcome
}

#[test]
fn a_limit_stops_the_part_at_its_mark_on_a_turned_anchor() {
    let mut bench = Bench::new("ported-turned-limit");
    let turned = on_a_turned_anchor(&mut bench, JointKind::Slider);
    let arrow = travel_handle(&bench, turned.joint).line.direction.get();
    let at = |bench: &Bench| standing(bench, turned.second, Point3::ORIGIN).expect("the part placed");
    let _start = driven(&mut bench, turned.joint, ValueInput::Literal(0.0));
    let from = at(&bench);
    let limit = |role| ValueKey::Joint(JointValue { joint: turned.joint, slot: slider_travel(), role });
    let _low = bench.set(limit(SlotRole::LimitMin), ValueInput::Literal(0.0));
    let _high = bench.set(limit(SlotRole::LimitMax), ValueInput::Literal(10.0));
    let outcome = driven(&mut bench, turned.joint, ValueInput::of_text("25 * 2").expect("a formula of 50"));
    assert!(matches!(outcome, OpOutcome::Done { .. }), "a formula of 50 was not taken: {outcome:?}");
    let went = at(&bench) - from;
    let along = went.dot(arrow);
    let aside = (went - arrow * along).length();
    assert!(
        aside < 1e-6 && (along - 10.0).abs() < 1e-6,
        "driven to 50 past a limit of 10 the part went {along:.6} along its arrow and {aside:.6} aside"
    );
}

/// What a slider driven 12 shows, the way its arrow points and where its part stands.
#[derive(Debug)]
struct Ran {
    shown: Option<f64>,
    arrow: Vec3,
    at: Point3,
}

/// The slider of `turned` driven 12.
fn ran(bench: &mut Bench, turned: &Turned) -> Ran {
    let _driven = driven(bench, turned.joint, ValueInput::Literal(12.0));
    let key = ValueKey::Joint(JointValue { joint: turned.joint, slot: slider_travel(), role: SlotRole::Drive });
    let shown = evaluate(bench.session.read().doc().doc(), &Specs).number(&key).ok();
    let arrow = travel_handle(bench, turned.joint).line.direction.get();
    let at = standing(bench, turned.second, Point3::ORIGIN).expect("the part placed");
    Ran { shown, arrow, at }
}

#[test]
fn a_slider_remade_on_a_turned_anchor_behaves_as_the_first() {
    let mut bench = Bench::new("ported-turned-remade");
    let turned = on_a_turned_anchor(&mut bench, JointKind::Slider);
    let first = ran(&mut bench, &turned);
    let _gone = bench.run(&OpRequest::Assembly(AssemblyOp::DeleteJoint(turned.joint)));
    let home = Placement { rotation: Rotation3::about(Unit3::X, Angle::degrees(180.0)), shift: Vec3::ZERO };
    // put back where the document holds it already: a step that may change nothing
    let _back = bench.outcome(&OpRequest::Assembly(AssemblyOp::Place(qymcad_ops::PlaceComponent {
        component: turned.second,
        placement: home,
    })));
    let root = bench.root();
    let first_part = bench
        .session
        .read()
        .doc()
        .components()
        .children(root)
        .map(|c| c.id)
        .find(|c| *c != turned.second)
        .expect("the first part");
    let joint = joined(&mut bench, JointKind::Slider, Ends { first: first_part, second: turned.second });
    bench.settle();
    let again = ran(&mut bench, &Turned { joint, second: turned.second });
    let same =
        first.shown == again.shown && (first.arrow - again.arrow).length() < 1e-9 && first.at.distance(again.at) < 1e-6;
    assert!(same, "the slider remade from the same anchors: {first:?} then {again:?}");
}

#[test]
fn a_rigid_joint_held_as_it_stands_on_a_turned_anchor_keeps_and_brings_back_its_part() {
    let mut bench = Bench::new("ported-turned-as-built");
    let first = bench.part();
    let aside = Placement {
        rotation: Rotation3::about(Unit3::X, Angle::degrees(180.0)),
        shift: Vec3 { x: 25.0, y: 13.0, z: 40.0 },
    };
    let second = bench.new_part(aside);
    bench.ground(first);
    let hold =
        qymcad_ops::as_built_hold(qymcad_solver::assembly::WorldFrames { first: Placement::IDENTITY, second: aside })
            .expect("a finite arrangement");
    let joint = NewJoint {
        kind: JointKind::Rigid,
        first: at_origin(first),
        second: at_origin(second),
        hold,
        scope: JointScope::Local,
        slide: qymcad_doc::Axis3::Z,
    };
    let _joined = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
    bench.settle();
    let at = |bench: &Bench| standing(bench, second, Point3::ORIGIN).expect("the part placed");
    let declared = Point3 { x: 25.0, y: 13.0, z: 40.0 };
    let mut faults = Vec::new();
    if at(&bench).distance(declared) > 1e-6 {
        faults.push(format!("held as it stands, the part moved to {:?}", at(&bench)));
    }
    let moved = Placement { shift: Vec3 { x: 90.0, y: 13.0, z: 40.0 }, ..aside };
    let _by_hand = bench.run(&OpRequest::Assembly(AssemblyOp::Place(qymcad_ops::PlaceComponent {
        component: second,
        placement: moved,
    })));
    bench.settle();
    if at(&bench).distance(declared) > 1e-6 {
        faults.push(format!("moved by hand to x = 90, the part held as it stood came to {:?}", at(&bench)));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A PIN SLOT RUNS ALONG ITS SLOT, NOT ALONG ITS PIN: two parts joined by a pin slot at their origins, the secondary
/// axis of the second connector - the slot - turned a quarter, so the slot runs along the world's Y. Its travel driven
/// 10 takes the second part to (0, 10, 0), not along the first anchor's X nor along the pin.
#[test]
fn a_pin_slot_runs_along_its_slot_turned_a_quarter() {
    let mut bench = Bench::new("pin-slot-turned");
    let first = bench.part();
    let second = bench.new_part(Placement::IDENTITY);
    bench.ground(first);
    let joint = joined(&mut bench, JointKind::PinSlot, Ends { first, second });
    let slot_end = bench.session.read().doc().joint(joint).expect("the joint").second;
    let turn = ValueKey::Connector(qymcad_doc::ConnectorValue {
        connector: slot_end,
        field: qymcad_doc::ConnectorField::Turn,
    });
    let _turn = bench.set(turn, ValueInput::Literal(90.0));
    bench.settle();
    let slot = travel_handle(&bench, joint).slot;
    let _drive =
        bench.set(ValueKey::Joint(JointValue { joint, slot, role: SlotRole::Drive }), ValueInput::Literal(10.0));
    bench.settle();
    let want = Point3 { x: 0.0, y: 10.0, z: 0.0 };
    match pose(&bench, second) {
        Some(p) if p.origin.distance(want) < 1e-6 => {}
        other => panic!("the pin slot driven 10 left the part at {other:?}, not along its slot at {want:?}"),
    }
}
