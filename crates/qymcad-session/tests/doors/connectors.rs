//! What a joint ties and where its connectors stand: a connector whose offset does not read is said, not placed at 0;
//! a slider has no turn a relation may tie; a connector is placed in one step, and a change of one gone is refused.

use qymcad_doc::{
    AnyId, AttachPoint, Axis3, ConnectorAnchor, ConnectorFacing, ConnectorField, ConnectorLife, ConnectorValue, Id,
    InputSlot, JointHold, JointKind, JointScope, JointSlot, JointValue, RefusalPlace, RelationKind, RelationMotion,
    RelationSense, RelationSlot, SecondaryAxis, SlotRole, ValueInput, ValueKey,
};
use qymcad_math::{Placement, Point2};
use qymcad_notice::FaultSource;
use qymcad_ops::{
    AssemblyOp, Batch, BatchStep, ChangeConnector, ChangeJoint, ConnectorChange, ConnectorPick, ContextPath,
    DerivedFacts, JointChange, JointNumber, MadeIndex, MadeValue, NewComponent, NewConnector, NewJoint, NewRelation,
    OpRequest, RuleState, SetValue, StepDoes, StepIndex, ValueField, ValueOp, slot_motion,
};
use qymcad_rebuild::BodyKey;
use qymcad_session::{ContextChange, Navigated, OpOutcome};
use qymcad_value::Code;

use crate::assembly::{Ends, at_origin, joined, made, slider_travel};
use crate::bench::{Bench, Circle};

/// A CONNECTOR WHOSE OFFSET DOES NOT READ IS NOT PLACED, AND SAID: a slider between two parts, its first connector
/// shifted along X by the parameter `gap`, which is then removed. The connector stands as a fault of the assembly,
/// not at an offset of 0. Red before: it was placed at 0, and the assembly said nothing of it.
#[test]
fn a_connector_whose_offset_does_not_read_is_not_placed_and_said() {
    let mut bench = Bench::new("connector-offset-unread");
    let first = bench.part();
    let root = bench.session.read().doc().root();
    let new = NewComponent { parent: root, placement: Placement::IDENTITY };
    let second = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new)));
    assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::root())), Navigated::Moved);
    let joint = NewJoint {
        kind: JointKind::Slider,
        first: at_origin(first),
        second: at_origin(second),
        hold: JointHold::Align,
        scope: JointScope::Local,
        slide: Axis3::Z,
    };
    let made = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
    let joint = made.iter().find_map(|id| if let AnyId::Joint(j) = id { Some(*j) } else { None }).expect("a joint");
    let connector = bench.session.read().doc().joint(joint).expect("the joint").first;
    bench.param("gap", 5.0);
    let key = ValueKey::Connector(ConnectorValue { connector, field: ConnectorField::Offset(Axis3::X) });
    let input = ValueInput::of_text("gap").expect("a formula");
    let _set = bench.run(&OpRequest::Value(ValueOp::SetValue(SetValue { key, input })));
    let param = bench.session.read().doc().params().iter().map(|p| p.id).next().expect("the parameter");
    let _removed = bench.run(&OpRequest::Value(ValueOp::RemoveParam(param)));
    bench.settle();
    let rows = bench.session.faults();
    let said = rows
        .iter()
        .filter(|r| r.source == FaultSource::Assembly { at: AnyId::Connector(connector) })
        .map(|r| format!("{:?}", r.notice.phrase.key))
        .collect::<Vec<_>>();
    // the value's own words, not the bare "not placed"
    assert!(
        !said.is_empty() && said.iter().all(|key| !key.contains("anchor-not-placed")),
        "the fault at the connector: {said:?} among {rows:#?}"
    );
}

/// A SLIDER HAS NO TURN TO TIE: a gear asked between the turn of a hinge and the turn slot of a slider is refused with
/// the words that the slider has no turn, as the released program refused it; tied to the hinge's turn and the
/// slider's travel a rack and pinion is made. Red before: the gear was made, tying the slider's roll.
#[test]
fn a_slider_has_no_turn_to_tie() {
    let mut bench = Bench::new("slider-no-turn");
    let first = bench.part();
    let root = bench.session.read().doc().root();
    let new = NewComponent { parent: root, placement: Placement::IDENTITY };
    let second = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new.clone())));
    let third = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new)));
    assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::root())), Navigated::Moved);
    let hinge = joined(&mut bench, JointKind::Revolute, Ends { first, second });
    let slider = joined(&mut bench, JointKind::Slider, Ends { first: second, second: third });
    let turn = JointSlot::ALL
        .into_iter()
        .find(|slot| slot_motion(JointKind::Revolute, *slot) == Some(RelationMotion::Turn))
        .expect("a hinge turns");
    let relation = |kind: RelationKind, second: RelationSlot| NewRelation {
        kind,
        first: RelationSlot { joint: hinge, slot: turn },
        second,
        ratio: ValueInput::Literal(1.0),
        sense: RelationSense::Same,
    };
    let gear = relation(RelationKind::Gear, RelationSlot { joint: slider, slot: turn });
    let refused = bench.session.run(&OpRequest::Assembly(AssemblyOp::AddRelation(gear)));
    let said = match &refused {
        OpOutcome::Refused(refusal) => format!("{:?}", refusal.cause),
        other @ (OpOutcome::Done { .. } | OpOutcome::Unchanged | OpOutcome::Pending | OpOutcome::Busy) => {
            format!("not refused: {other:?}")
        }
    };
    assert!(said.contains("relation-needs-turn"), "a gear on the slider's turn: {said}");
    let rack = relation(RelationKind::RackPinion, RelationSlot { joint: slider, slot: slider_travel() });
    let outcome = bench.session.run(&OpRequest::Assembly(AssemblyOp::AddRelation(rack)));
    assert!(matches!(outcome, OpOutcome::Done { .. }), "a rack and pinion on the slider's travel: {outcome:?}");
}

/// A SLOT A KIND HOLDS NO VALUE IN TAKES NONE: a drive typed for the turn of a slider, or a limit for the turn of a
/// rigid joint, is refused as no value of the joint, through the value door every writer goes by. Red before: it was
/// stored, and acted nowhere and was said nowhere.
#[test]
fn a_slot_a_kind_holds_no_value_in_takes_none() {
    let mut bench = Bench::new("slot-takes-none");
    let first = bench.part();
    let root = bench.session.read().doc().root();
    let new = NewComponent { parent: root, placement: Placement::IDENTITY };
    let second = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new.clone())));
    let third = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new)));
    assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::root())), Navigated::Moved);
    let slider = joined(&mut bench, JointKind::Slider, Ends { first, second });
    let rigid = joined(&mut bench, JointKind::Rigid, Ends { first: second, second: third });
    let turn = JointSlot::ALL
        .into_iter()
        .find(|slot| slot_motion(JointKind::Slider, *slot) == Some(RelationMotion::Turn))
        .expect("the table has the turn of a slider");
    let mut stored = Vec::new();
    let asked = [
        JointValue { joint: slider, slot: turn, role: SlotRole::Drive },
        JointValue { joint: rigid, slot: turn, role: SlotRole::LimitMax },
    ];
    for value in asked {
        let role = value.role;
        let key = ValueKey::Joint(value);
        let set = SetValue { key, input: ValueInput::Literal(15.0) };
        let outcome = bench.session.run(&OpRequest::Value(ValueOp::SetValue(set)));
        if !matches!(outcome, OpOutcome::Refused(_)) {
            stored.push(format!("{role:?}: {outcome:?}"));
        }
    }
    assert!(stored.is_empty(), "taken where the kind holds no value: {stored:#?}");
}

/// One value a batch sets on the joint it makes first, and what it is refused for (`None` for a value taken).
struct BatchValue {
    name: &'static str,
    kind: JointKind,
    limit: Option<f64>,
    role: SlotRole,
    at: f64,
    refused: Option<&'static str>,
}

/// A VALUE A BATCH SETS ON A JOINT IT MADE TAKES THE SAME DOOR AS A TYPED ONE: a limit of a rigid joint's turn, a
/// setting and no freedom, is refused as no value of the joint; the turn of a rigid joint, which it holds, is taken; a
/// drive of a hinge typed past the upper limit typed with it is refused as above it, and one within it is taken. A
/// refusal stands at the input the value came from.
#[test]
fn a_value_a_batch_sets_on_a_joint_it_made_takes_the_same_door() {
    let rows = [
        BatchValue {
            name: "rigid-limit",
            kind: JointKind::Rigid,
            limit: None,
            role: SlotRole::LimitMax,
            at: 15.0,
            refused: Some("NoSuchValue"),
        },
        BatchValue {
            name: "rigid-turn",
            kind: JointKind::Rigid,
            limit: None,
            role: SlotRole::Drive,
            at: 15.0,
            refused: None,
        },
        BatchValue {
            name: "hinge-within-limit",
            kind: JointKind::Revolute,
            limit: Some(90.0),
            role: SlotRole::Drive,
            at: 45.0,
            refused: None,
        },
        BatchValue {
            name: "hinge-past-limit",
            kind: JointKind::Revolute,
            limit: Some(90.0),
            role: SlotRole::Drive,
            at: 120.0,
            refused: Some("Above"),
        },
    ];
    let mut faults = Vec::new();
    for row in &rows {
        let mut bench = Bench::new(&format!("batch-slot-value-{}", row.name));
        let first = bench.part();
        let root = bench.session.read().doc().root();
        let new = NewComponent { parent: root, placement: Placement::IDENTITY };
        let second = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new)));
        assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::root())), Navigated::Moved);
        let turn = JointSlot::ALL
            .into_iter()
            .find(|slot| slot_motion(row.kind, *slot) == Some(RelationMotion::Turn))
            .expect("the kind has a turn");
        let joint = NewJoint {
            kind: row.kind,
            first: at_origin(first),
            second: at_origin(second),
            hold: JointHold::Align,
            scope: JointScope::Local,
            slide: Axis3::Z,
        };
        let input = InputSlot { code: Code::fixed("typed").expect("a code") };
        let value = |role: SlotRole, at: f64| BatchStep {
            at: Some(input.clone()),
            does: StepDoes::MadeValue(MadeValue {
                step: StepIndex { index: 0 },
                among: MadeIndex { index: 0 },
                field: ValueField::Joint(JointNumber { slot: turn, role }),
                input: ValueInput::Literal(at),
            }),
        };
        let mut steps = vec![BatchStep {
            at: None,
            does: StepDoes::Request(OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint)))),
        }];
        steps.extend(row.limit.map(|limit| value(SlotRole::LimitMax, limit)));
        steps.push(value(row.role, row.at));
        let outcome = bench.session.run(&OpRequest::Batch(Batch { steps }));
        let fits = match (&outcome, row.refused) {
            (OpOutcome::Refused(refusal), Some(why)) => {
                format!("{:?}", refusal.cause).contains(why) && refusal.at == RefusalPlace::Input(input.clone())
            }
            (OpOutcome::Done { .. }, None) => true,
            (
                OpOutcome::Refused(_)
                | OpOutcome::Done { .. }
                | OpOutcome::Unchanged
                | OpOutcome::Pending
                | OpOutcome::Busy,
                _,
            ) => false,
        };
        if !fits {
            faults.push(format!("{}: {outcome:?}", row.name));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A value typed into a slot of a joint, deg.
struct Typed {
    role: SlotRole,
    at: f64,
}

/// A HINGE MADE A SLIDER KEEPS NOTHING OF ITS TURN: a hinge whose turn is driven at 30 deg within limits of 0..90,
/// tied by a gear to another hinge, changed to a slider. The turn's drive and limits go with the change, and the gear
/// on the turn the slider no longer frees is said loose, not held. Red before: the drive and the limits stayed,
/// turning the part with nothing on the bar to clear them, and the gear tied the slider's roll.
#[test]
fn a_hinge_made_a_slider_keeps_nothing_of_its_turn() {
    let mut bench = Bench::new("hinge-made-slider");
    let first = bench.part();
    let root = bench.session.read().doc().root();
    let new = NewComponent { parent: root, placement: Placement::IDENTITY };
    let second = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new.clone())));
    let third = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new)));
    assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::root())), Navigated::Moved);
    let driving = joined(&mut bench, JointKind::Revolute, Ends { first, second });
    let turned = joined(&mut bench, JointKind::Revolute, Ends { first: second, second: third });
    let turn = JointSlot::ALL
        .into_iter()
        .find(|slot| slot_motion(JointKind::Revolute, *slot) == Some(RelationMotion::Turn))
        .expect("a hinge turns");
    let typed = [
        Typed { role: SlotRole::LimitMin, at: 0.0 },
        Typed { role: SlotRole::LimitMax, at: 90.0 },
        Typed { role: SlotRole::Drive, at: 30.0 },
    ];
    for Typed { role, at } in typed {
        let key = ValueKey::Joint(JointValue { joint: turned, slot: turn, role });
        let _set = bench.run(&OpRequest::Value(ValueOp::SetValue(SetValue { key, input: ValueInput::Literal(at) })));
    }
    let gear = NewRelation {
        kind: RelationKind::Gear,
        first: RelationSlot { joint: driving, slot: turn },
        second: RelationSlot { joint: turned, slot: turn },
        ratio: ValueInput::Literal(1.0),
        sense: RelationSense::Same,
    };
    let made = bench.run(&OpRequest::Assembly(AssemblyOp::AddRelation(gear)));
    let gear = made.iter().find_map(|id| if let AnyId::Relation(r) = id { Some(*r) } else { None }).expect("a gear");
    let change = ChangeJoint { joint: turned, change: JointChange::Kind(JointKind::Slider) };
    let _changed = bench.run(&OpRequest::Assembly(AssemblyOp::ChangeJoint(change)));
    bench.settle();
    let read = bench.session.read();
    let kept = read.doc().joint(turned).expect("the joint").slots.get(turn).clone();
    let state = read.facts().rule_state(AnyId::Relation(gear));
    assert!(
        kept.drive.is_none() && kept.limits.min.is_none() && kept.limits.max.is_none(),
        "the slider kept its turn: {kept:?}"
    );
    assert!(matches!(state, RuleState::Fault(_)), "the gear on the slider's turn: {state:?}");
}

/// A CONNECTOR WHOSE GUIDE GIVES NO DIRECTION STANDS UNTURNED: a connector at the origin of a part, its secondary axis
/// laid along the centre of the round wall of a cylinder (a face whose centre gives no plane), joined to another part.
/// It is placed with the frame of its anchor, no fault at it, as the released program kept a frame its guide gave
/// nothing to. Red before: the connector was refused and its joint with it.
#[test]
fn a_connector_whose_guide_gives_no_direction_stands_unturned() {
    let mut bench = Bench::new("connector-guide-round");
    let first = bench.part();
    let sketch = bench.sketch();
    bench.circle(sketch, Circle { centre: Point2::ORIGIN, radius: 5.0 });
    let cylinder = bench.extrude(sketch, 10.0);
    bench.settle();
    let key = BodyKey::own(cylinder);
    let wall = {
        let read = bench.session.read();
        let body = read.derived().body(key).expect("the cylinder");
        body.built.faces().iter().find(|f| f.face.normal().is_none()).map(|f| f.name).expect("its wall")
    };
    let guide = bench.face_anchor(key, wall);
    let root = bench.session.read().doc().root();
    let new = NewComponent { parent: root, placement: Placement::IDENTITY };
    let second = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new)));
    assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::root())), Navigated::Moved);
    let guided = ConnectorPick::New(NewConnector {
        owner: first,
        anchor: ConnectorAnchor::Origin,
        point: AttachPoint::Middle,
        facing: ConnectorFacing::AsAnchor,
        secondary: SecondaryAxis::Along(guide),
        life: ConnectorLife::OfJoint,
    });
    let joint = NewJoint {
        kind: JointKind::Revolute,
        first: guided,
        second: at_origin(second),
        hold: JointHold::Align,
        scope: JointScope::Local,
        slide: Axis3::Z,
    };
    let made = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
    let joint = made.iter().find_map(|id| if let AnyId::Joint(j) = id { Some(*j) } else { None }).expect("a joint");
    bench.settle();
    let connector = bench.session.read().doc().joint(joint).expect("the joint").first;
    let rows = bench.session.faults();
    let refused = rows.iter().any(|r| r.source == FaultSource::Assembly { at: AnyId::Connector(connector) });
    assert!(!refused, "the connector with a round guide was refused: {rows:#?}");
}

/// The place of a connector: where on its anchor, which way it faces, its turn and its offset along X.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Placed {
    point: Option<AttachPoint>,
    facing: Option<ConnectorFacing>,
    turn: Option<f64>,
    offset: Option<f64>,
}

/// Where `connector` stands in the document now.
fn placed(bench: &Bench, connector: Id<qymcad_doc::ConnectorRec>) -> Placed {
    let read = bench.session.read();
    let rec = read.doc().connector(connector);
    let number = |field| {
        let key = ValueKey::Connector(ConnectorValue { connector, field });
        read.head().evaluation.number(&key).ok()
    };
    Placed {
        point: rec.map(|c| c.point),
        facing: rec.map(|c| c.facing),
        turn: number(ConnectorField::Turn),
        offset: number(ConnectorField::Offset(Axis3::X)),
    }
}

/// A CONNECTOR IS PLACED IN ONE STEP: its point, its facing, its turn and its offset set by one batch write one step,
/// with no record standing half changed: one undo gives back all four. A change of a connector gone with its joint is
/// refused, not taken as no change.
#[test]
fn a_connector_is_placed_in_one_step_and_a_change_of_one_gone_is_refused() {
    let mut bench = Bench::new("connector-one-step");
    let first = bench.part();
    let second = bench.new_part(Placement::IDENTITY);
    let joint = joined(&mut bench, JointKind::Revolute, Ends { first, second });
    let connector = bench.session.read().doc().joint(joint).expect("the joint").first;
    let before = placed(&bench, connector);
    let change = |change| BatchStep {
        at: None,
        does: StepDoes::Request(OpRequest::Assembly(AssemblyOp::ChangeConnector(ChangeConnector {
            connector,
            change,
        }))),
    };
    let value = |field, at: f64| BatchStep {
        at: None,
        does: StepDoes::Request(OpRequest::Value(ValueOp::SetValue(SetValue {
            key: ValueKey::Connector(ConnectorValue { connector, field }),
            input: ValueInput::Literal(at),
        }))),
    };
    let steps = vec![
        change(ConnectorChange::Point(AttachPoint::End)),
        change(ConnectorChange::Facing(ConnectorFacing::Reversed)),
        value(ConnectorField::Turn, 30.0),
        value(ConnectorField::Offset(Axis3::X), 7.0),
    ];
    let undo = bench.session.read().names().undo.len();
    let outcome = bench.session.run(&OpRequest::Batch(Batch { steps }));
    assert!(matches!(outcome, OpOutcome::Done { .. }), "the batch: {outcome:?}");
    bench.settle();
    let wanted = Placed {
        point: Some(AttachPoint::End),
        facing: Some(ConnectorFacing::Reversed),
        turn: Some(30.0),
        offset: Some(7.0),
    };
    assert_eq!(placed(&bench, connector), wanted, "the connector after the batch");
    assert_eq!(bench.session.read().names().undo.len(), undo + 1, "the batch wrote more than one step");
    let _undone = bench.session.undo();
    bench.settle();
    assert_eq!(placed(&bench, connector), before, "one undo left the connector half changed");
    let _gone = bench.run(&OpRequest::Assembly(AssemblyOp::DeleteJoint(joint)));
    let gone = OpRequest::Assembly(AssemblyOp::ChangeConnector(ChangeConnector {
        connector,
        change: ConnectorChange::Point(AttachPoint::Start),
    }));
    let outcome = bench.session.run(&gone);
    assert!(matches!(outcome, OpOutcome::Refused(_)), "a change of a connector gone: {outcome:?}");
}
