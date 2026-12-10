//! The faults of an assembly the session lists: a part grounded inside a sub-assembly a joint moves, a relation the
//! solver leaves out.

use qymcad_doc::{
    AnyId, AttachPoint, ComponentRec, ConnectorAnchor, ConnectorFacing, ConnectorLife, Grounding, Id, JointHold,
    JointKind, JointRec, JointScope, JointSlot, JointValue, RelationKind, RelationMotion, RelationSense, RelationSlot,
    SecondaryAxis, SlotRole, ValueInput, ValueKey,
};
use qymcad_math::Placement;
use qymcad_notice::FaultSource;
use qymcad_ops::{
    AssemblyOp, Cascade, ChangeJoint, ConnectorPick, ContextPath, DeleteComponent, DerivedFacts, JointChange, LimitEnd,
    NewComponent, NewConnector, NewJoint, NewRelation, OpRequest, RuleState, SetGrounding, SetValue, ValueOp,
    limits_reached, reading_in_units, slot_motion,
};
use qymcad_phrase::Said;
use qymcad_session::{ContextChange, Navigated, OpOutcome};

use crate::bench::{Bench, connector_on};

pub(crate) mod anchors;
mod around;
mod axes;
mod clones_follow;
mod drives;
mod edges;
mod flip;
mod homes;
mod leads;
mod limits;
mod lost_body;
mod mirror_follows;
mod moves;
mod moving_anchor;
mod named;
mod nesting;
mod other_bodies;
mod pattern_axis;
mod patterns;
mod regroup;
mod relations;
mod seven_anchors;
mod sides;
mod turned;
mod width;

/// Where the joint of a row stands, and how the sub-assembly is held.
#[derive(Clone, Copy, Debug)]
enum Layout {
    /// A joint from a part of the root to the grounded part inside the free sub-assembly: the sub-assembly moves.
    JointFromOutside,
    /// The same, the sub-assembly grounded: it does not move.
    SubAssemblyGrounded,
    /// A joint between two parts inside the sub-assembly: the sub-assembly does not move in the root.
    JointInside,
    /// No joint.
    NoJoint,
}

/// A row: the layout and whether the grounded part is listed.
struct Row {
    layout: Layout,
    listed: bool,
}

/// A connector at the origin of `owner`, made with its joint.
pub(crate) fn at_origin(owner: Id<ComponentRec>) -> ConnectorPick {
    connector_on(owner, ConnectorAnchor::Origin)
}

/// Where the origin of a part stands, and where its X and Z axes point.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pose {
    pub(crate) origin: qymcad_math::Point3,
    pub(crate) x: qymcad_math::Vec3,
    pub(crate) z: qymcad_math::Vec3,
}

/// The pose of `part` as the assembly solve placed it.
pub(crate) fn pose(bench: &Bench, part: Id<ComponentRec>) -> Option<Pose> {
    let placed = *bench.session.read().derived().assembly().poses.get(&part)?;
    let origin = placed.point(qymcad_math::Point3::ORIGIN);
    Some(Pose {
        origin,
        x: placed.point(qymcad_math::Point3 { x: 1.0, y: 0.0, z: 0.0 }) - origin,
        z: placed.point(qymcad_math::Point3 { x: 0.0, y: 0.0, z: 1.0 }) - origin,
    })
}

/// A joint of `kind` between the origins of the two components of `ends`, made in one step.
pub(crate) fn joined(bench: &mut Bench, kind: JointKind, ends: Ends) -> Id<JointRec> {
    let joint = NewJoint {
        kind,
        first: at_origin(ends.first),
        second: at_origin(ends.second),
        hold: JointHold::Align,
        scope: JointScope::Local,
        slide: qymcad_doc::Axis3::Z,
    };
    let made = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
    made.iter().find_map(|id| if let AnyId::Joint(j) = id { Some(*j) } else { None }).expect("a joint")
}

/// The two components a joint joins, in its order.
#[derive(Clone, Copy)]
pub(crate) struct Ends {
    pub(crate) first: Id<ComponentRec>,
    pub(crate) second: Id<ComponentRec>,
}

/// The slot a slider travels in.
pub(crate) fn slider_travel() -> JointSlot {
    JointSlot::ALL
        .into_iter()
        .find(|slot| slot_motion(JointKind::Slider, *slot) == Some(RelationMotion::Travel))
        .expect("a slider travels")
}

/// The freedoms of `joint` a hand may move, with their axes as the gizmo lays them.
pub(crate) fn handles(bench: &Bench, joint: Id<JointRec>) -> Vec<qymcad_ops::HandSlot> {
    let read = bench.session.read();
    let evaluation = qymcad_doc::evaluate(read.doc().doc(), &qymcad_ops::Specs);
    let facts = read.facts();
    qymcad_ops::hand_slots(&qymcad_ops::HandAsk { view: read.doc(), evaluation: &evaluation, facts: &facts, joint })
}

/// The first travel of `joint` a hand may move.
pub(crate) fn first_travel(bench: &Bench, joint: Id<JointRec>) -> Option<qymcad_ops::HandSlot> {
    handles(bench, joint).into_iter().find(|h| h.motion == RelationMotion::Travel)
}

/// The turn of a hinge, the one slot it turns in.
pub(crate) fn hinge_turn() -> JointSlot {
    JointSlot::ALL
        .into_iter()
        .find(|slot| slot_motion(JointKind::Revolute, *slot) == Some(RelationMotion::Turn))
        .expect("a hinge turns")
}

/// The component a request made.
pub(crate) fn made(bench: &mut Bench, request: &OpRequest) -> Id<ComponentRec> {
    let made = bench.run(request);
    made.iter().find_map(|id| if let AnyId::Component(c) = id { Some(*c) } else { None }).expect("a component")
}

/// A new component of `parent` made by `make`, the request of a part or of a subassembly.
pub(crate) fn component_in(
    bench: &mut Bench,
    parent: Id<ComponentRec>,
    make: fn(NewComponent) -> AssemblyOp,
) -> Id<ComponentRec> {
    made(bench, &OpRequest::Assembly(make(NewComponent { parent, placement: Placement::IDENTITY })))
}

/// Over every layout: the grounded part inside the sub-assembly is listed as a warning exactly when a joint of the
/// root moves the free sub-assembly.
#[test]
fn a_part_grounded_inside_a_sub_assembly_a_joint_moves_is_listed() {
    let rows = [
        Row { layout: Layout::JointFromOutside, listed: true },
        Row { layout: Layout::SubAssemblyGrounded, listed: false },
        Row { layout: Layout::JointInside, listed: false },
        Row { layout: Layout::NoJoint, listed: false },
    ];
    for row in rows {
        let mut bench = Bench::new(&format!("grounded-{:?}", row.layout));
        let outside = bench.part();
        let root = bench.session.read().doc().root();
        let new = |parent| NewComponent { parent, placement: Placement::IDENTITY };
        let sub = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewAssembly(new(root))));
        let held = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(sub))));
        let beside = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(sub))));
        let ground =
            |component, grounding| OpRequest::Assembly(AssemblyOp::Ground(SetGrounding { component, grounding }));
        let _ground = bench.session.run(&ground(held, Grounding::Grounded));
        let sub_grounding = match row.layout {
            Layout::SubAssemblyGrounded => Grounding::Grounded,
            Layout::JointFromOutside | Layout::JointInside | Layout::NoJoint => Grounding::Free,
        };
        let _sub = bench.session.run(&ground(sub, sub_grounding));
        let ends = match row.layout {
            Layout::JointFromOutside | Layout::SubAssemblyGrounded => Some([outside, held]),
            Layout::JointInside => Some([beside, held]),
            Layout::NoJoint => None,
        };
        if let Some([first, second]) = ends {
            let home = match row.layout {
                Layout::JointInside => ContextPath::through(vec![sub]),
                Layout::JointFromOutside | Layout::SubAssemblyGrounded | Layout::NoJoint => ContextPath::root(),
            };
            assert_eq!(bench.session.navigate(ContextChange::To(home)), Navigated::Moved);
            let joint = NewJoint {
                kind: JointKind::Slider,
                first: at_origin(first),
                second: at_origin(second),
                hold: JointHold::Align,
                scope: JointScope::Local,
                slide: qymcad_doc::Axis3::Z,
            };
            let _joined = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
        }
        bench.settle();
        let rows = bench.session.faults();
        let listed = rows.iter().any(|r| {
            r.source == FaultSource::Assembly { at: AnyId::Component(held) }
                && format!("{:?}", r.notice.phrase.key).contains("asm-grounded-inside-moving")
        });
        assert_eq!(listed, row.listed, "{:?}: {rows:?}", row.layout);
    }
}

/// A drive and the limits the slot is read at after the solve.
struct Drive {
    at: f64,
    reached: Vec<LimitEnd>,
}

/// A slider between a grounded part and a free one, its travel limited to 0..10 mm.
struct Limited {
    bench: Bench,
    joint: Id<JointRec>,
    slot: JointSlot,
}

impl Limited {
    fn new(name: &str) -> Limited {
        let mut bench = Bench::new(name);
        let first = bench.part();
        let root = bench.session.read().doc().root();
        let second = made(
            &mut bench,
            &OpRequest::Assembly(AssemblyOp::NewPart(NewComponent { parent: root, placement: Placement::IDENTITY })),
        );
        assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::root())), Navigated::Moved);
        bench.ground(first);
        let joint = NewJoint {
            kind: JointKind::Slider,
            first: at_origin(first),
            second: at_origin(second),
            hold: JointHold::Align,
            scope: JointScope::Local,
            slide: qymcad_doc::Axis3::Z,
        };
        let made = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
        let joint = made.iter().find_map(|id| if let AnyId::Joint(j) = id { Some(*j) } else { None }).expect("a joint");
        let slot = slider_travel();
        let mut limited = Limited { bench, joint, slot };
        limited.set(SlotRole::LimitMin, 0.0);
        limited.set(SlotRole::LimitMax, 10.0);
        limited
    }

    /// The number of a value of the slot typed in, as the panel of joints sets it.
    fn set(&mut self, role: SlotRole, at: f64) {
        let outcome = self.typed(role, ValueInput::Literal(at));
        assert!(matches!(outcome, OpOutcome::Done { .. }), "{role:?} {at}: {outcome:?}");
    }

    /// What the edit door answers to `input` typed for a value of the slot, the derived data settled after it.
    fn typed(&mut self, role: SlotRole, input: ValueInput) -> OpOutcome {
        let key = ValueKey::Joint(JointValue { joint: self.joint, slot: self.slot, role });
        let outcome = self.bench.session.run(&OpRequest::Value(ValueOp::SetValue(SetValue { key, input })));
        self.bench.settle();
        outcome
    }

    /// The limits the slot stands at and its reading, mm, as the last solve left them.
    fn read(&self) -> Stands {
        let read = self.bench.session.read();
        let record = read.doc().joint(self.joint).expect("the joint").clone();
        let reached = limits_reached(&read.state().evaluation, &read.facts(), &record);
        let ends = reached.iter().filter(|r| r.slot == self.slot).map(|r| r.end).collect();
        let reading =
            reading_in_units(&read.facts(), JointKind::Slider, RelationSlot { joint: self.joint, slot: self.slot });
        Stands { ends, reading }
    }
}

/// The limits a slot stands at and its reading, mm.
#[derive(Debug)]
struct Stands {
    ends: Vec<LimitEnd>,
    reading: Option<f64>,
}

/// The first face of the block `node`, as a connector stands on it.
pub(crate) fn face_of(bench: &Bench, node: Id<qymcad_doc::Node>) -> ConnectorAnchor {
    let key = qymcad_rebuild::BodyKey::own(node);
    let face = bench.session.read().derived().body(key).and_then(|body| body.built.faces().first().map(|f| f.name));
    bench.face_anchor(key, face.expect("a face"))
}

/// A part of the root and a subassembly of two parts, each a block 20 x 20 x 5: the first grounded, the second to be
/// moved inside the subassembly; the context left in the root.
pub(crate) struct TwoInSub {
    pub(crate) outside: Id<ComponentRec>,
    pub(crate) sub: Id<ComponentRec>,
    pub(crate) still: Id<ComponentRec>,
    pub(crate) moving: Id<ComponentRec>,
    pub(crate) still_block: Id<qymcad_doc::Node>,
    pub(crate) moving_block: Id<qymcad_doc::Node>,
}

pub(crate) fn two_in_sub(bench: &mut Bench) -> TwoInSub {
    let outside = bench.part();
    let root = bench.session.read().doc().root();
    let new = |parent| NewComponent { parent, placement: Placement::IDENTITY };
    let sub = made(bench, &OpRequest::Assembly(AssemblyOp::NewAssembly(new(root))));
    let still = made(bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(sub))));
    let moving = made(bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(sub))));
    let mut blocks = Vec::new();
    for part in [still, moving] {
        assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::through(vec![sub, part]))), Navigated::Moved);
        blocks.push(bench.block(qymcad_math::Vec3 { x: 20.0, y: 20.0, z: 5.0 }));
    }
    let [still_block, moving_block] = blocks[..] else { panic!("two blocks") };
    bench.ground(still);
    assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::root())), Navigated::Moved);
    TwoInSub { outside, sub, still, moving, still_block, moving_block }
}

/// A slider inside the subassembly between its still part and its moving one, laid from inside it; the context left
/// in the root.
pub(crate) fn slide(bench: &mut Bench, parts: &TwoInSub) {
    assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::through(vec![parts.sub]))), Navigated::Moved);
    let slider = NewJoint {
        kind: JointKind::Slider,
        first: at_origin(parts.still),
        second: at_origin(parts.moving),
        hold: JointHold::Align,
        scope: JointScope::Local,
        slide: qymcad_doc::Axis3::Z,
    };
    let _slid = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(slider))));
    bench.settle();
    assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::root())), Navigated::Moved);
}

/// AN ANCHOR ON A PART THAT TRAVELS INSIDE THE SUB-ASSEMBLY IS REFUSED: a joint of the root from a part to the
/// sub-assembly, its end on a face of the part a slider moves inside the sub-assembly, is refused "This geometry belongs
/// to a part that travels inside the chosen assembly" and writes nothing, as the released joint refused the click
/// (`anchor_sits_on_moving_part`: 60 mm of drift per solve without end); on a face of the grounded part of the
/// sub-assembly it is made, and that end moved over to the moving part, or its connector, is refused the same.
#[test]
fn an_anchor_on_a_part_moving_inside_the_sub_assembly_is_refused() {
    let mut bench = Bench::new("anchor-on-moving");
    let parts = two_in_sub(&mut bench);
    slide(&mut bench, &parts);
    let TwoInSub { outside, sub, still_block, moving_block, .. } = parts;
    let joint = |anchor| NewJoint {
        kind: JointKind::Rigid,
        first: at_origin(outside),
        second: connector_on(sub, anchor),
        hold: JointHold::Align,
        scope: JointScope::Local,
        slide: qymcad_doc::Axis3::Z,
    };
    let steps = bench.session.read().names().undo.len();
    let refused =
        bench.session.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint(face_of(&bench, moving_block))))));
    let said = match &refused {
        OpOutcome::Refused(refusal) => format!("{:?}", refusal.phrase()),
        other @ (OpOutcome::Done { .. } | OpOutcome::Unchanged | OpOutcome::Pending | OpOutcome::Busy) => {
            format!("not refused: {other:?}")
        }
    };
    let written = bench.session.read().names().undo.len() != steps;
    let taken =
        bench.session.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint(face_of(&bench, still_block))))));
    // the end of the joint made moved over to the moving part is refused the same
    let made = match &taken {
        OpOutcome::Done { made, .. } => {
            made.iter().find_map(|id| if let AnyId::Joint(j) = id { Some(*j) } else { None })
        }
        OpOutcome::Refused(_) | OpOutcome::Unchanged | OpOutcome::Pending | OpOutcome::Busy => None,
    };
    let moved = made.map(|joint| {
        let anchor = face_of(&bench, moving_block);
        let change = ChangeJoint { joint, change: JointChange::Anchor { end: qymcad_ops::JointEnd::Second, anchor } };
        bench.session.run(&OpRequest::Assembly(AssemblyOp::ChangeJoint(change)))
    });
    let moved_said = match &moved {
        Some(OpOutcome::Refused(refusal)) => format!("{:?}", refusal.phrase()),
        other => format!("not refused: {other:?}"),
    };
    // and the connector of that end moved over, the joint standing on it, the same
    let end = made.and_then(|joint| bench.session.read().doc().joint(joint).map(|record| record.second));
    let reanchored = end.map(|connector| {
        let change = qymcad_ops::ChangeConnector {
            connector,
            change: qymcad_ops::ConnectorChange::Anchor(face_of(&bench, moving_block)),
        };
        bench.session.run(&OpRequest::Assembly(AssemblyOp::ChangeConnector(change)))
    });
    let reanchored_said = match &reanchored {
        Some(OpOutcome::Refused(refusal)) => format!("{:?}", refusal.phrase()),
        other => format!("not refused: {other:?}"),
    };
    assert!(
        said.contains("j-anchor-on-moving-part-refused")
            && !written
            && matches!(taken, OpOutcome::Done { .. })
            && moved_said.contains("j-anchor-on-moving-part-refused")
            && reanchored_said.contains("j-anchor-on-moving-part-refused"),
        "on the moving part: {said}, a step written {written}; on the still part: {taken:?}; moved over: {moved_said}; \
         its connector moved over: {reanchored_said}"
    );
}

/// The first joint of an assembly with nothing grounded grounds the component of its first end, in the same step; with
/// a component grounded already, a joint grounds nothing.
#[test]
fn the_first_joint_of_an_assembly_with_nothing_grounded_grounds_its_first_end() {
    for already in [None, Some(Grounding::Grounded)] {
        let mut bench = Bench::new(&format!("first-ground-{already:?}"));
        let first = bench.part();
        let root = bench.session.read().doc().root();
        let new = NewComponent { parent: root, placement: Placement::IDENTITY };
        let second = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new.clone())));
        let third = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new)));
        if let Some(grounding) = already {
            let _held =
                bench.run(&OpRequest::Assembly(AssemblyOp::Ground(SetGrounding { component: third, grounding })));
        }
        assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::root())), Navigated::Moved);
        let steps = bench.session.read().names().undo.len();
        let joint = NewJoint {
            kind: JointKind::Revolute,
            first: at_origin(first),
            second: at_origin(second),
            hold: JointHold::Align,
            scope: JointScope::Local,
            slide: qymcad_doc::Axis3::Z,
        };
        let _joined = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
        let read = bench.session.read();
        let grounding = |c| read.doc().component(c).expect("a component").grounding;
        let expected = if already.is_some() { Grounding::Free } else { Grounding::Grounded };
        assert_eq!(grounding(first), expected, "{already:?}");
        assert_eq!(grounding(second), Grounding::Free, "{already:?}");
        assert_eq!(read.names().undo.len(), steps + 1, "one step");
    }
}

/// Which joint of a relation stops having the slot it ties.
#[derive(Clone, Copy, Debug)]
enum Turned {
    /// The joint whose slot drives.
    First,
    /// The joint whose slot is driven.
    Second,
}

/// A RELATION TO A SLOT NO JOINT SOLVES IS SAID, NOT HELD: two sliders in a chain of three parts tied by a linear
/// relation of their travels, then one slider made a revolute joint, which has no travel. The relation is left out of
/// the solve, and it stands as a fault with the solver's words beside it, whichever joint was changed. Measured before:
/// it stood as holding, the solver having left it out without a word.
#[test]
fn a_relation_to_a_slot_no_joint_solves_is_said_not_held() {
    for turned in [Turned::First, Turned::Second] {
        let mut bench = Bench::new(&format!("loose-relation-{turned:?}"));
        let first = bench.part();
        let root = bench.session.read().doc().root();
        let new = NewComponent { parent: root, placement: Placement::IDENTITY };
        let second = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new.clone())));
        let third = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new)));
        assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::root())), Navigated::Moved);
        let slider = |bench: &mut Bench, ends: [Id<ComponentRec>; 2]| {
            let [from, to] = ends;
            let joint = NewJoint {
                kind: JointKind::Slider,
                first: at_origin(from),
                second: at_origin(to),
                hold: JointHold::Align,
                scope: JointScope::Local,
                slide: qymcad_doc::Axis3::Z,
            };
            let made = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
            made.iter().find_map(|id| if let AnyId::Joint(j) = id { Some(*j) } else { None }).expect("a joint")
        };
        let driving = slider(&mut bench, [first, second]);
        let driven = slider(&mut bench, [second, third]);
        let travel = slider_travel();
        let relation = NewRelation {
            kind: RelationKind::Linear,
            first: RelationSlot { joint: driving, slot: travel },
            second: RelationSlot { joint: driven, slot: travel },
            ratio: ValueInput::Literal(1.0),
            sense: RelationSense::Same,
        };
        let made = bench.run(&OpRequest::Assembly(AssemblyOp::AddRelation(relation)));
        let relation =
            made.iter().find_map(|id| if let AnyId::Relation(r) = id { Some(*r) } else { None }).expect("a relation");
        bench.settle();
        let state = |bench: &Bench| bench.session.read().facts().rule_state(AnyId::Relation(relation));
        assert_eq!(state(&bench), RuleState::Holds, "{turned:?}: the relation holds while both slide");
        let joint = match turned {
            Turned::First => driving,
            Turned::Second => driven,
        };
        let change = ChangeJoint { joint, change: JointChange::Kind(JointKind::Revolute) };
        let _changed = bench.run(&OpRequest::Assembly(AssemblyOp::ChangeJoint(change)));
        bench.settle();
        let said = match state(&bench) {
            RuleState::Fault(refusal) => format!("{:?}", refusal.cause),
            other @ (RuleState::Holds | RuleState::Conflict | RuleState::NotDerived) => {
                format!("not a fault: {other:?}")
            }
        };
        assert!(said.contains("assembly-refused-loose-relation"), "{turned:?}: {said}");
    }
}

/// A JOINT WHOSE KIND CHANGES DROPS THE VALUES OF A SLOT THE NEW KIND DOES NOT HAVE, in the same step: a cylindrical
/// joint with a turn and a travel driven and the travel limited, made a hinge, keeps its turn and holds nothing for
/// the travel; undo gives back the cylindrical joint with its travel. The released program kept such values unseen,
/// and the panel of joints shows no row for that slot to clear them by.
#[test]
fn a_joint_whose_kind_changes_drops_the_values_of_a_slot_it_no_longer_has() {
    let mut bench = Bench::new("kind-changed");
    let first = bench.part();
    let root = bench.session.read().doc().root();
    let stands = Placement::shift(qymcad_math::Vec3 { x: 60.0, y: 0.0, z: 0.0 });
    let second =
        made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(NewComponent { parent: root, placement: stands })));
    assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::root())), Navigated::Moved);
    let joint = NewJoint {
        kind: JointKind::Cylindrical,
        first: at_origin(first),
        second: at_origin(second),
        hold: JointHold::Align,
        scope: JointScope::Local,
        slide: qymcad_doc::Axis3::Z,
    };
    let made_joint = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
    let joint =
        made_joint.iter().find_map(|id| if let AnyId::Joint(j) = id { Some(*j) } else { None }).expect("a joint");
    let slot_of = |motion| {
        JointSlot::ALL
            .into_iter()
            .find(|slot| slot_motion(JointKind::Cylindrical, *slot) == Some(motion))
            .expect("a cylindrical joint turns and travels")
    };
    let (turn, travel) = (slot_of(RelationMotion::Turn), slot_of(RelationMotion::Travel));
    let set = |bench: &mut Bench, slot, role, at: f64| {
        let key = ValueKey::Joint(JointValue { joint, slot, role });
        let _set = bench.run(&OpRequest::Value(ValueOp::SetValue(SetValue { key, input: ValueInput::Literal(at) })));
    };
    set(&mut bench, turn, SlotRole::Drive, 30.0);
    set(&mut bench, travel, SlotRole::Drive, 10.0);
    set(&mut bench, travel, SlotRole::LimitMax, 20.0);
    let before = bench.session.read().doc().joint(joint).expect("the joint").clone();
    let steps = bench.session.read().names().undo.len();
    let change = ChangeJoint { joint, change: JointChange::Kind(JointKind::Revolute) };
    let _changed = bench.run(&OpRequest::Assembly(AssemblyOp::ChangeJoint(change)));
    let mut failures = Vec::new();
    {
        let read = bench.session.read();
        let after = read.doc().joint(joint).expect("the joint");
        for slot in JointSlot::ALL {
            let values = after.slots.get(slot);
            let held = values.drive.is_some() || values.limits.min.is_some() || values.limits.max.is_some();
            let has = slot_motion(JointKind::Revolute, slot).is_some();
            if !has && held {
                failures.push(format!("a hinge holds values for {slot:?}, a slot it does not have: {values:?}"));
            }
            if has && values != before.slots.get(slot) {
                failures.push(format!("{slot:?} of the hinge changed: {values:?}"));
            }
        }
        if read.names().undo.len() != steps + 1 {
            failures.push(format!("the change took {} steps", read.names().undo.len() - steps));
        }
    }
    let _undone = bench.session.undo();
    if bench.session.read().doc().joint(joint) != Some(&before) {
        failures.push(format!("undo gave back {:?}, not {before:?}", bench.session.read().doc().joint(joint)));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A RELATION AND A JOINT WHOSE VALUES DO NOT READ ARE SAID SO beside their records: the ratio of a relation and the
/// drive of a joint read `1 / k`, and `k` is set to 0. The solve leaves out what does not read; left out unsaid, the
/// relation and the joint stood as holding while the solver held neither ratio nor drive.
#[test]
fn a_relation_and_a_joint_whose_values_do_not_read_are_said_not_held() {
    let mut bench = Bench::new("unread-values");
    let first = bench.part();
    let root = bench.session.read().doc().root();
    let new = NewComponent { parent: root, placement: Placement::IDENTITY };
    let second = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new.clone())));
    let third = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new)));
    assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::root())), Navigated::Moved);
    let name = qymcad_value::Ident::new("k").expect("a name");
    let added =
        bench.run(&OpRequest::Value(ValueOp::AddParam(qymcad_ops::NewParam { name, value: ValueInput::Literal(2.0) })));
    let k = added.iter().find_map(|id| if let AnyId::Param(p) = id { Some(*p) } else { None }).expect("a parameter");
    let slider = |bench: &mut Bench, ends: [Id<ComponentRec>; 2]| {
        let [from, to] = ends;
        let joint = NewJoint {
            kind: JointKind::Slider,
            first: at_origin(from),
            second: at_origin(to),
            hold: JointHold::Align,
            scope: JointScope::Local,
            slide: qymcad_doc::Axis3::Z,
        };
        let made = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
        made.iter().find_map(|id| if let AnyId::Joint(j) = id { Some(*j) } else { None }).expect("a joint")
    };
    let driving = slider(&mut bench, [first, second]);
    let driven = slider(&mut bench, [second, third]);
    let travel = slider_travel();
    let over_k = || ValueInput::Formula(qymcad_value::Formula::parse("1 / k").expect("a formula"));
    let relation = NewRelation {
        kind: RelationKind::Linear,
        first: RelationSlot { joint: driving, slot: travel },
        second: RelationSlot { joint: driven, slot: travel },
        ratio: over_k(),
        sense: RelationSense::Same,
    };
    let made = bench.run(&OpRequest::Assembly(AssemblyOp::AddRelation(relation)));
    let relation =
        made.iter().find_map(|id| if let AnyId::Relation(r) = id { Some(*r) } else { None }).expect("a relation");
    let drive = ValueKey::Joint(JointValue { joint: driving, slot: travel, role: SlotRole::Drive });
    let _driven = bench.run(&OpRequest::Value(ValueOp::SetValue(SetValue { key: drive, input: over_k() })));
    bench.settle();
    let state = |bench: &Bench, rule: AnyId| bench.session.read().facts().rule_state(rule);
    assert_eq!(state(&bench, AnyId::Relation(relation)), RuleState::Holds, "the relation holds while k reads");
    assert_eq!(state(&bench, AnyId::Joint(driving)), RuleState::Holds, "the joint holds while k reads");
    let zero = SetValue { key: ValueKey::Param(k), input: ValueInput::Literal(0.0) };
    let _zero = bench.run(&OpRequest::Value(ValueOp::SetValue(zero)));
    bench.settle();
    let mut failures = Vec::new();
    for rule in [AnyId::Relation(relation), AnyId::Joint(driving)] {
        match state(&bench, rule) {
            RuleState::Fault(_) => {}
            other @ (RuleState::Holds | RuleState::Conflict | RuleState::NotDerived) => {
                failures.push(format!("{rule:?}: {other:?} with a value that does not read"));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Where the person works after each move of the history over a new part, and the warnings said on the way.
#[derive(Debug, PartialEq)]
struct Worked {
    after_undo: Option<Id<ComponentRec>>,
    after_redo: Option<Id<ComponentRec>>,
    warned: Vec<String>,
}

/// UNDO AND REDO PUT BACK THE COMPONENT WORKED IN, as the released step kept it with the state it put again: a new
/// part of the assembly made and stepped into, undo works in the assembly again without a word, redo works in the
/// part again. Red before: undo trimmed the context with the warning that the assembly being edited was gone, and redo
/// left the root worked in.
#[test]
fn undo_and_redo_put_back_the_component_worked_in() {
    let mut bench = Bench::new("context-stood");
    let _first = bench.part();
    assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::root())), Navigated::Moved);
    let root = bench.session.read().doc().root();
    let part = made(
        &mut bench,
        &OpRequest::Assembly(AssemblyOp::NewPart(NewComponent { parent: root, placement: Placement::IDENTITY })),
    );
    let into = ContextPath::to_component(bench.session.read().doc(), part);
    assert_eq!(bench.session.navigate(ContextChange::To(into)), Navigated::Moved);
    let said = bench.said().len();
    let _undone = bench.session.undo();
    let after_undo = bench.session.read().context().active();
    let _redone = bench.session.redo();
    let after_redo = bench.session.read().context().active();
    let warned = bench.said().into_iter().skip(said).filter(|told| told.starts_with("Warning")).collect();
    assert_eq!(
        Worked { after_undo, after_redo, warned },
        Worked { after_undo: None, after_redo: Some(part), warned: Vec::new() }
    );
}

/// THE COMPONENT WORKED IN DELETED IS NAMED BY ITS KIND in the warning that work goes on above it, a part or a
/// subassembly: a new part and a new subassembly of the assembly, each stepped into and deleted from inside - the
/// warning names a part, then a subassembly. Red before: both were said in the one set of words.
#[test]
fn the_component_worked_in_deleted_is_named_by_its_kind() {
    let mut bench = Bench::new("context-left-kind");
    let _first = bench.part();
    assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::root())), Navigated::Moved);
    let root = bench.session.read().doc().root();
    let new = NewComponent { parent: root, placement: Placement::IDENTITY };
    let part = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new.clone())));
    let sub = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewAssembly(new)));
    let mut warned = Vec::new();
    for component in [part, sub] {
        let into = ContextPath::to_component(bench.session.read().doc(), component);
        assert_eq!(bench.session.navigate(ContextChange::To(into)), Navigated::Moved);
        let said = bench.said().len();
        let _deleted = bench
            .run(&OpRequest::Assembly(AssemblyOp::Delete(DeleteComponent { component, dependents: Cascade::Alone })));
        warned.extend(bench.said().into_iter().skip(said).filter(|told| told.starts_with("Warning")));
    }
    let words = |key: &str| format!("Warning Builtin(Key({key:?}))");
    assert_eq!(warned, [words("session-context-left-part"), words("session-context-left")]);
}
