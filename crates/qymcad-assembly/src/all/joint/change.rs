//! The requests of the joint tool and the state it is reopened with. A new joint is one step with its values and
//! limits and the numbers of the connectors it makes ([`qymcad_ops::StepDoes::MadeValue`] on the joint the first step
//! makes and on each of its new connectors by its place among them), and with the part of its first end grounded when
//! nothing standing in the assembly worked in is grounded yet; a reopened joint changes as one
//! step too, every difference of the bar from the joint in the order of the bar: the roles, the kind, the flip of the
//! main axis, the hold (made, taken again or let go), the drive from the root, the anchors, each end's place on its
//! anchor and secondary axis, each end's numbers, each slot's value (set, or let go by
//! [`qymcad_ops::ValueOp::ClearValue`]) and limits (set, or taken off). The one job owned here: what the bar of the
//! joint asks of the document, and what a joint gives back to the bar.

use qymcad_doc::{
    AnyId, AssemblyRule, ConnectorAnchor, ConnectorLife, ConnectorRec, ConnectorValue, Grounding, Id, JointHold,
    JointKind, JointRec, JointScope, JointSide, JointSlot, JointValue, Refusal, RelationSlot, SecondaryAxis,
    SideChoice, SideFacing, SlotRec, SlotRole, Value, ValueInput, ValueKey, display_name, joint_home,
};
use qymcad_math::Frame3;
use qymcad_notice::Notice;
use qymcad_ops::{
    AnchorAsk, AssemblyOp, ChangeConnector, ChangeJoint, ConnectorChange, ConnectorPick, JointChange, JointNumber,
    LevelAsk, MadeIndex, MadeNumber, NamedValue, NewJoint, OpRequest, Reanchored, SetGrounding, SideSeen, ValueField,
    WorldFrames, as_built_hold, joint_freedom, level_in, side_between, side_in_effect, side_reanchored, slot_frees,
    slot_takes,
};
use qymcad_phrase::{Arg, Key, Phrase, key};
use qymcad_tool::{
    Animates, Code, FieldKey, Lit, Previews, ReopenTarget, SlotFill, SlotKey, SlotName, SlotValue, SwitchKey, ToolRead,
    ToolState, Wanted, usual,
};

use super::super::connector::{Point, attach, new_connector, stored};
use super::super::kit::{
    MadeAt, Plate, Steps, Typed, anchor_of, connector_of, has_extent, key_of, name_kept, row_value, saying, values_only,
};
use super::Joint;
use super::bar::SlotKeys;
use super::end_keys::EndKeys;
use super::play::Play;
use crate::common::{Solved, assembly_worked_in, at_stop as stop_reached, slot_reading};
use qymcad_tool::{FieldSet, Found};

/// The frames of the two ends of a joint in the world, each when it is known.
struct Known {
    /// The first end.
    first: Option<Frame3>,
    /// The second end.
    second: Option<Frame3>,
}

/// The arrangement of the two ends as they stand, held as built, by the one rule of the operations
/// ([`as_built_hold`]); `None` when a frame is not known or the arrangement is not finite.
fn as_built(frames: &Known) -> Option<JointHold> {
    as_built_hold(WorldFrames { first: frames.first?.placement(), second: frames.second?.placement() })
}

/// THE SWITCH OF THE SIDE AS AN END PICKED ANEW LEAVES IT: lit when the reopened joint, with the end picked anew on
/// its new anchor (its connector's facing, offsets and turn kept, as the change of an anchor keeps them), meets face to
/// face, the side the operation decides at Enter ([`side_reanchored`]), so the switch shows at once the side it will
/// stand on, as the released switch did after a re-pick (`joint_side_flipped`, read after the re-anchor was written).
/// `None` while no end is picked anew or a frame is not known.
pub(super) fn side_after_pick(tool: &Joint, state: &ToolState, read: &ToolRead<'_>) -> Option<Lit> {
    let record = Joint::edited(state.editing, read)?;
    let inputs = usual::inputs(&tool.spec, state).ok()?;
    let ends = [
        EndAt { slot: &tool.keys.first, connector: record.first },
        EndAt { slot: &tool.keys.second, connector: record.second },
    ];
    let anew =
        ends.into_iter().find(|end| inputs.items(end.slot).first().and_then(connector_of) != Some(end.connector))?;
    let picked = pick(tool, inputs, anew.slot, read).ok()?;
    let seen = SideSeen { view: read.doc, facts: read.facts, evaluation: read.evaluation };
    let side = match &picked {
        ConnectorPick::New(made) => {
            let connector = read.doc.connector(anew.connector)?;
            side_reanchored(seen, record, Reanchored { connector, owner: made.owner, anchor: &made.anchor })?
        }
        // another connector taken for the end: both ends where the last solve left them
        ConnectorPick::Existing(other) => {
            let frame = |connector| read.facts.connector_frame(connector).map(Frame3::placement);
            let frames = if anew.connector == record.first {
                WorldFrames { first: frame(*other)?, second: frame(record.second)? }
            } else {
                WorldFrames { first: frame(record.first)?, second: frame(*other)? }
            };
            side_between(frames)
        }
    };
    Some(if side.facing == SideFacing::Turned { Lit::On } else { Lit::Off })
}

/// An end of a reopened joint: the slot of its anchor and the connector it stood on.
#[derive(Clone, Copy)]
struct EndAt<'a> {
    slot: &'a SlotKey,
    connector: Id<ConnectorRec>,
}

/// Where the connector a pick names or makes stands in the world: a connector as the last solve left it, a new one
/// as its anchor gives it on the body as last built.
fn frame_of(pick: &ConnectorPick, read: &ToolRead<'_>) -> Option<Frame3> {
    match pick {
        ConnectorPick::Existing(connector) => read.facts.connector_frame(*connector),
        ConnectorPick::New(new) => read.facts.anchor_frame(AnchorAsk {
            owner: new.owner,
            anchor: &new.anchor,
            point: new.point,
            secondary: &new.secondary,
        }),
    }
}

/// The connector a pick names or makes: one picked by its row, or a new one of this joint alone.
fn pick(tool: &Joint, inputs: usual::Inputs<'_>, slot: &SlotKey, read: &ToolRead<'_>) -> Result<ConnectorPick, Wanted> {
    let wanted = || Wanted::Slot(slot.clone());
    let value = inputs.items(slot).first().ok_or_else(wanted)?;
    if let Some(connector) = connector_of(value) {
        return Ok(ConnectorPick::Existing(connector));
    }
    let point = attach(inputs, &tool.keys.point);
    // by origins the pick holds the part as a whole, whose connector stands at its own origin ([`super::by_sort`])
    let made = new_connector(value, point, ConnectorLife::OfJoint, read).ok_or_else(wanted)?;
    Ok(ConnectorPick::New(made))
}

/// The grounding a new joint brings: the component of the assembly worked in its first end stands on, fixed, when no
/// component standing in that assembly is fixed yet, so the joint has a part to hold the other against and the first
/// part of an assembly is its anchor. `None` when one is fixed already or the first end's component is not known.
fn grounding(first: &ConnectorPick, read: &ToolRead<'_>) -> Option<SetGrounding> {
    let home = assembly_worked_in(read.doc, read.path)?;
    if read.doc.components().children(home).any(|c| c.grounding == Grounding::Grounded) {
        return None;
    }
    let owner = match first {
        ConnectorPick::Existing(connector) => read.doc.connector(*connector)?.owner,
        ConnectorPick::New(new) => new.owner,
    };
    Some(SetGrounding { component: level_in(read.doc, LevelAsk { home, owner }), grounding: Grounding::Grounded })
}

/// The value and the limits of each slot a field of a new joint gives it: the number set on the joint the step
/// `joint` makes, and the name typed with it.
struct OfNew<'a> {
    /// The steps.
    steps: &'a mut Steps,
    /// The step that makes the joint.
    joint: qymcad_ops::StepIndex,
    /// The fields.
    inputs: usual::Inputs<'a>,
}

impl OfNew<'_> {
    /// The number of `field`, a `role` of `slot`, set when its switch is on.
    fn number(&mut self, switch: &SwitchKey, field: &FieldKey, number: JointNumber) {
        if self.inputs.lit(switch) == Lit::Off {
            return;
        }
        let Some(input) = self.inputs.input(field) else { return };
        let made = ValueField::Joint(number);
        self.steps.made(field.code(), MadeAt::first(self.joint), made, input);
        self.steps.name(field.code(), NamedValue::Made(MadeNumber::first(made)), self.inputs, field);
    }
}

/// A new joint: the joint of the kind between the two connectors, aligned or held as the parts stand, then each
/// value its kind moves and each limit of its freedoms, set on it, then the part of its first end grounded when nothing
/// of the assembly is ([`grounding`]), in one step.
///
/// # Errors
///
/// An anchor still wanted; the first anchor while the arrangement as it stands is asked and a connector's place is
/// not known yet (the plate says so).
pub(super) fn made(tool: &Joint, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<OpRequest, Wanted> {
    let keys = &tool.keys;
    let kind = Joint::kind(inputs.choice(&keys.kind));
    let slide = Joint::slide(inputs.choice(&keys.slide));
    let first = pick(tool, inputs, &keys.first, read)?;
    let second = pick(tool, inputs, &keys.second, read)?;
    let hold = match inputs.lit(&keys.as_built) {
        Lit::On => as_built(&Known { first: frame_of(&first, read), second: frame_of(&second, read) })
            .ok_or_else(|| Wanted::Slot(keys.first.clone()))?,
        Lit::Off => JointHold::Align,
    };
    let grounds = grounding(&first, read);
    let mut steps = Steps::default();
    let joint = steps.next();
    let made =
        [(&keys.end_a, matches!(first, ConnectorPick::New(_))), (&keys.end_b, matches!(second, ConnectorPick::New(_)))];
    let new = NewJoint { kind, first, second, hold, scope: JointScope::Local, slide };
    steps.push(None, OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(new))));
    let mut among = MadeIndex::FIRST;
    for (end, new) in made {
        if new {
            end_numbers(&mut steps, MadeAt { step: joint, among }, end, inputs);
            among = MadeIndex { index: among.index + 1 };
        }
    }
    let mut of_new = OfNew { steps: &mut steps, joint, inputs };
    for one in &keys.slots {
        let number = |role| JointNumber { slot: one.slot, role };
        // the limits before the drive: a plain number typed for the drive is judged against the limits typed with it
        if slot_takes(kind, one.slot, SlotRole::LimitMin) {
            of_new.number(&one.min_on, &one.min, number(SlotRole::LimitMin));
            of_new.number(&one.max_on, &one.max, number(SlotRole::LimitMax));
        }
        if slot_takes(kind, one.slot, SlotRole::Drive) {
            of_new.number(&one.lock, &one.drive, number(SlotRole::Drive));
        }
    }
    if let Some(ground) = grounds {
        steps.push(Some(keys.first.code()), OpRequest::Assembly(AssemblyOp::Ground(ground)));
    }
    steps.request().ok_or_else(|| Wanted::Slot(keys.first.clone()))
}

/// The numbers of an end of a new joint set on the connector the joint makes there, `made` its place among the two;
/// a number left at zero, the number a new connector holds, sets nothing. A name typed goes to the number of that
/// connector, found at the same place among the records made ([`MadeNumber::among`]), so a name typed on the second
/// end names the second connector's number.
fn end_numbers(steps: &mut Steps, made: MadeAt, end: &EndKeys, inputs: usual::Inputs<'_>) {
    for one in end.numbers() {
        let field = ValueField::Connector(one.field);
        if let Some(input) = inputs.input(one.key)
            && *input != ValueInput::Literal(0.0)
        {
            steps.made(one.key.code(), made, field, input);
        }
        let number = MadeNumber { field, among: made.among };
        steps.name(one.key.code(), NamedValue::Made(number), inputs, one.key);
    }
}

/// The changes of a reopened joint and the reading of its record they are worked out against.
struct OfRecord<'a> {
    /// The steps.
    steps: Steps,
    /// The joint.
    record: &'a JointRec,
    /// The fields.
    inputs: usual::Inputs<'a>,
    /// The document and the derived facts.
    read: &'a ToolRead<'a>,
    /// The freedom playing, whose drive the play stands at.
    play: Option<Play>,
}

impl OfRecord<'_> {
    /// A change of the joint, refused at `at`.
    fn joint(&mut self, at: &Code, change: JointChange) {
        let request = OpRequest::Assembly(AssemblyOp::ChangeJoint(ChangeJoint { joint: self.record.id, change }));
        self.steps.push(Some(at), request);
    }

    /// A stored value of the joint or a connector: set where the field differs, its name given where it is new.
    fn value(&mut self, field: &FieldKey, key: ValueKey, stored: Option<&Value>) {
        self.steps.set(Typed { at: field.code(), key: key.clone(), stored, input: self.inputs.input(field) });
        if !name_kept(self.read, &key, self.inputs, field) {
            self.steps.name(field.code(), NamedValue::Stored(key), self.inputs, field);
        }
    }

    /// A number of a slot: set while its switch is on, cleared while it is off.
    fn slot_number(&mut self, switch: &SwitchKey, field: &FieldKey, key: ValueKey, stored: Option<&Value>) {
        match self.inputs.lit(switch) {
            Lit::On => self.value(field, key, stored),
            Lit::Off => self.steps.clear(switch.code(), key, stored),
        }
    }

    /// The limits and the value of one slot, the limits first: a plain number typed for the drive is judged against
    /// the limits typed with it. A slot playing is driven where the play stands.
    fn slot(&mut self, one: &SlotKeys, kind: JointKind) {
        let stored: &SlotRec = self.record.slots.get(one.slot);
        let key = |role| ValueKey::Joint(JointValue { joint: self.record.id, slot: one.slot, role });
        if slot_takes(kind, one.slot, SlotRole::LimitMin) {
            self.slot_number(&one.min_on, &one.min, key(SlotRole::LimitMin), stored.limits.min.as_ref());
            self.slot_number(&one.max_on, &one.max, key(SlotRole::LimitMax), stored.limits.max.as_ref());
        }
        if let Some(play) = self.play.filter(|play| play.slot == one.slot) {
            let input = ValueInput::Literal(play.drive());
            let typed = Typed {
                at: one.drive.code(),
                key: key(SlotRole::Drive),
                stored: stored.drive.as_ref(),
                input: Some(&input),
            };
            self.steps.set(typed);
        } else if slot_takes(kind, one.slot, SlotRole::Drive) {
            self.slot_number(&one.lock, &one.drive, key(SlotRole::Drive), stored.drive.as_ref());
        }
    }

    /// Every part written where the last solve left it, in the step that lets a drive of the joint go
    /// ([`qymcad_ops::stay_where_solved`]).
    fn stay_where_solved(&mut self, lock: &SwitchKey) {
        if let Some(pull) = qymcad_ops::stay_where_solved(self.read.doc, self.read.facts) {
            self.steps.push(Some(lock.code()), OpRequest::Assembly(AssemblyOp::Pull(pull)));
        }
    }

    /// The changes of one end: the anchor picked anew, its secondary axis picked or derived again, where it stands on
    /// its anchor, its numbers.
    fn end(&mut self, keys: &EndKeys, slot: &SlotKey, connector: &ConnectorRec) {
        let mut anchored = false;
        if let Some(value) = self.inputs.items(slot).first()
            && connector_of(value) != Some(connector.id)
            && let Some(anchor) = anchor_of(value, self.read)
        {
            self.joint(slot.code(), JointChange::Anchor { end: keys.end, anchor });
            anchored = true;
        }
        // an end picked anew takes the secondary axis of its new anchor: one kept from the old anchor may stand on
        // geometry of the part the end leaves
        if !anchored {
            let along = self.inputs.items(&keys.axis).first().and_then(|value| anchor_of(value, self.read));
            if let Some(along) = along.map(SecondaryAxis::Along).filter(|along| *along != connector.secondary) {
                self.joint(keys.axis.code(), JointChange::Axis { end: keys.end, secondary: along });
            } else if self.inputs.lit(&keys.auto) == Lit::On && connector.secondary != SecondaryAxis::Derived {
                self.joint(keys.auto.code(), JointChange::Axis { end: keys.end, secondary: SecondaryAxis::Derived });
            }
        }
        let point = attach(self.inputs, &keys.point);
        if point != connector.point {
            let change = ChangeConnector { connector: connector.id, change: ConnectorChange::Point(point) };
            self.steps.push(Some(keys.point.code()), OpRequest::Assembly(AssemblyOp::ChangeConnector(change)));
        }
        for one in keys.numbers() {
            let key = ValueKey::Connector(ConnectorValue { connector: connector.id, field: one.field });
            self.value(one.key, key, Some(stored(connector, one.field)));
        }
    }
}

/// One end of a joint as the bar holds it: its codes, its anchor slot, the connector it stands on.
struct EndOf<'a> {
    /// Its codes.
    keys: &'a EndKeys,
    /// Its anchor slot.
    slot: &'a SlotKey,
    /// The connector of the record.
    connector: Id<ConnectorRec>,
}

/// The two ends of a joint, first then second.
fn ends_of<'a>(tool: &'a Joint, record: &JointRec) -> Vec<EndOf<'a>> {
    let keys = &tool.keys;
    vec![
        EndOf { keys: &keys.end_a, slot: &keys.first, connector: record.first },
        EndOf { keys: &keys.end_b, slot: &keys.second, connector: record.second },
    ]
}

/// The switches of the bar that turn a joint over: the side it is to stand on and the flip of the main axis of its
/// first end.
#[derive(Clone, Copy)]
struct SideSwitches {
    /// Lit: turned face to face.
    facing: Lit,
    /// Lit: turned over once more.
    flip: Lit,
}

/// The side a joint is left on by the bar: the facing the switch of the side holds, turned over once more by the flip;
/// the roll kept.
fn laid_side(now: SideChoice, switches: SideSwitches) -> JointSide {
    let turned = (switches.facing == Lit::On) != (switches.flip == Lit::On);
    let facing = if turned { SideFacing::Turned } else { SideFacing::Kept };
    JointSide::Decided(SideChoice { facing, roll: now.roll })
}

/// The side the bar asks for, `None` when that is the facing the joint stands on (`now`, [`side_in_effect`]).
fn side_asked(now: SideChoice, switches: SideSwitches) -> Option<JointSide> {
    let laid = laid_side(now, switches);
    (laid != JointSide::Decided(now)).then_some(laid)
}

/// Whether both connectors of a joint stand on face centres: a rigid joint of two faces has a side to take.
fn on_faces(record: &JointRec, doc: qymcad_doc::DocView<'_>) -> bool {
    let on_face =
        |connector| doc.connector(connector).is_some_and(|c| matches!(c.anchor, ConnectorAnchor::FaceCentre { .. }));
    on_face(record.first) && on_face(record.second)
}

/// The state after a press of the swap of roles or the flip of the axis of a reopened joint: its switch turned over,
/// written at Enter as the switch was. `None` for another press.
pub(super) fn turn_pressed(
    keys: &super::bar::Keys,
    state: &ToolState,
    press: &qymcad_tool::PressKey,
) -> Option<ToolState> {
    let turned = [&keys.swap, &keys.flip].into_iter().find(|turned| turned.press == *press)?;
    let mut next = state.clone();
    next.switches.insert(turned.switch.clone(), state.lit(&turned.switch).flipped());
    Some(next)
}

/// The state after a press of the hold of a reopened joint, written at Enter as the switches were: hold as it stands
/// and take it again hold the arrangement (the second takes it anew), line up lets it go. `None` for another press.
pub(super) fn hold_pressed(
    keys: &super::bar::Keys,
    state: &ToolState,
    press: &qymcad_tool::PressKey,
) -> Option<ToolState> {
    let holds = &keys.holds;
    if ![&holds.hold, &holds.again, &holds.line_up].contains(&press) {
        return None;
    }
    let held = if *press == holds.line_up { Lit::Off } else { Lit::On };
    let again = if *press == holds.again { Lit::On } else { Lit::Off };
    let mut next = state.clone();
    next.switches.insert(keys.as_built.clone(), held);
    next.switches.insert(keys.again.clone(), again);
    Some(next)
}

/// A reopened joint as the bar holds it: the fields, the record and the freedom playing.
#[derive(Clone, Copy)]
pub(super) struct Edit<'a> {
    /// The fields.
    pub(super) inputs: usual::Inputs<'a>,
    /// The joint.
    pub(super) record: &'a JointRec,
    /// The freedom playing, if one is.
    pub(super) play: Option<Play>,
}

/// Every change the bar makes to a reopened joint, in one step; nothing changed reads as the side written as it
/// stands, the one change of a joint that decides nothing again (the kind kept would take the side again from where
/// the bodies stand, undoing a flip asked before).
pub(super) fn changed(tool: &Joint, edit: &Edit<'_>, read: &ToolRead<'_>) -> OpRequest {
    let Edit { inputs, record, play } = *edit;
    let keys = &tool.keys;
    let mut of = OfRecord { steps: Steps::default(), record, inputs, read, play };
    if inputs.lit(&keys.swap.switch) == Lit::On {
        of.joint(keys.swap.switch.code(), JointChange::SwapRoles);
    }
    let kind = Joint::kind(inputs.choice(&keys.kind));
    if kind != record.kind {
        of.joint(keys.kind.code(), JointChange::Kind(kind));
    }
    let slide = Joint::slide(inputs.choice(&keys.slide));
    if slide != record.slide {
        of.joint(keys.slide.code(), JointChange::Slide(slide));
    }
    of.hold(keys);
    let scope = match inputs.lit(&keys.global) {
        Lit::On => JointScope::Global,
        Lit::Off => JointScope::Local,
    };
    if scope != record.scope {
        of.joint(keys.global.code(), JointChange::Scope(scope));
    }
    of.ends_and_slots(tool, kind);
    of.side(keys, kind);
    let kept = || {
        OpRequest::Assembly(AssemblyOp::ChangeJoint(ChangeJoint {
            joint: record.id,
            change: JointChange::Side(record.side),
        }))
    };
    of.steps.request().unwrap_or_else(kept)
}

impl OfRecord<'_> {
    /// The hold of the bar against the joint's: held as it stands from where the bodies stand now (taken again on
    /// the press of again), or let go to line up.
    fn hold(&mut self, keys: &super::bar::Keys) {
        let Self { record, inputs, read, .. } = *self;
        let built_now = matches!(record.hold, JointHold::AsBuilt { .. });
        let take = match (inputs.lit(&keys.as_built), built_now) {
            (Lit::On, false) => Some(&keys.as_built),
            (Lit::On, true) => (inputs.lit(&keys.again) == Lit::On).then_some(&keys.again),
            (Lit::Off, true) => {
                self.joint(keys.as_built.code(), JointChange::Hold(JointHold::Align));
                None
            }
            (Lit::Off, false) => None,
        };
        let Some(at) = take else { return };
        let frame = |connector| read.facts.connector_frame(connector);
        let taken = match inputs.lit(&keys.swap.switch) {
            Lit::On => as_built(&Known { first: frame(record.second), second: frame(record.first) }),
            Lit::Off => as_built(&Known { first: frame(record.first), second: frame(record.second) }),
        };
        if let Some(hold) = taken {
            self.joint(at.code(), JointChange::Hold(hold));
        }
    }

    /// The ends picked anew and the slots of `kind`; a drive whose lock was let go stays where it was solved.
    fn ends_and_slots(&mut self, tool: &Joint, kind: JointKind) {
        let Self { record, inputs, read, .. } = *self;
        let keys = &tool.keys;
        for end in ends_of(tool, record) {
            if let Some(connector) = read.doc.connector(end.connector) {
                self.end(end.keys, end.slot, connector);
            }
        }
        for one in &keys.slots {
            self.slot(one, kind);
        }
        let let_go = keys.slots.iter().find(|one| {
            slot_takes(kind, one.slot, SlotRole::Drive)
                && record.slots.get(one.slot).drive.is_some()
                && inputs.lit(&one.lock) == Lit::Off
        });
        if let Some(one) = let_go {
            self.stay_where_solved(&one.lock);
        }
    }

    /// THE SIDE LAST: a change of the kind, the hold, the roles or an end decides the side again. While the switch of
    /// the side is on the bar (a rigid joint between two faces, not held as it stands) the side it shows, turned over
    /// once more by the flip, is laid over whatever they decided, so the joint stands on the side the bar showed;
    /// with no other step, only when it differs from the side the joint stands on. Without the switch, the flip alone
    /// turns the side in effect - but not over a hold as it stands written in the same Enter, which has no side.
    fn side(&mut self, keys: &super::bar::Keys, kind: JointKind) {
        let Self { record, inputs, read, .. } = *self;
        let now = side_in_effect(record, read.facts);
        let shown = kind == JointKind::Rigid && inputs.lit(&keys.as_built) == Lit::Off && on_faces(record, read.doc);
        let facing = match (shown, now.facing) {
            (true, _) => inputs.lit(&keys.side),
            (false, SideFacing::Turned) => Lit::On,
            (false, SideFacing::Kept) => Lit::Off,
        };
        let switches = SideSwitches { facing, flip: inputs.lit(&keys.flip.switch) };
        let others = self.steps.next().index > 0;
        let held = inputs.lit(&keys.as_built) == Lit::On;
        let asked = if held && others { None } else { side_asked(now, switches) };
        if let Some(side) = asked.or_else(|| (shown && others).then(|| laid_side(now, switches))) {
            let by = if switches.flip == Lit::On { &keys.flip.switch } else { &keys.side };
            self.joint(by.code(), JointChange::Side(side));
        }
    }
}

/// The words of each end of a reopened joint on its slot: "A: " or "B: " and what the end stands on - the origin, a
/// base plane, a face, an edge or a vertex of the part named - as the released bar read the anchors
/// (`anchor_desc`), for the connector the record holds or the geometry picked anew.
pub(super) fn ends_said(tool: &Joint, state: &ToolState, read: &ToolRead<'_>) -> Vec<qymcad_tool::OptionWords> {
    end_tags(tool)
        .into_iter()
        .filter_map(|end| {
            let value = state.values(end.slot).first()?;
            let what = anchor_words(value, read)?;
            let words = Phrase::new(key!("j-anchor-tagged"))
                .with("tag", Arg::Phrase(Box::new(Phrase::new(end.tag))))
                .with("what", Arg::Phrase(Box::new(what)));
            usual::slot_said(state, end.slot, words)
        })
        .collect()
}

/// A slot of an end of a joint, and the letter it is told by.
struct EndTag<'k> {
    slot: &'k SlotKey,
    tag: Key,
}

/// The two ends of the joint tool, A then B, each by its slot and its letter: the one place they are told apart.
fn end_tags(tool: &Joint) -> [EndTag<'_>; 2] {
    [EndTag { slot: &tool.keys.first, tag: key!("j-tag-a") }, EndTag { slot: &tool.keys.second, tag: key!("j-tag-b") }]
}

/// What an end stands on, in words: the anchor of the connector a slot holds, or the anchor a value picked anew
/// gives ([`anchor_of`]: an element of a body, or a part by its origin).
fn anchor_words(value: &SlotValue, read: &ToolRead<'_>) -> Option<Phrase> {
    let part = Joint::part(value, read).map(|part| qymcad_doc::display_name_arg(&read.doc, AnyId::Component(part)));
    let on = |words| Some(Phrase::new(words).with("what", part.clone()?));
    let held = connector_of(value).and_then(|connector| read.doc.connector(connector)).map(|c| c.anchor.clone());
    match held.or_else(|| anchor_of(value, read))? {
        ConnectorAnchor::Origin => Some(Phrase::new(key!("anchor-origin"))),
        ConnectorAnchor::BasePlane(_) => Some(Phrase::new(key!("anchor-base-plane"))),
        ConnectorAnchor::FaceCentre { .. } => on(key!("anchor-face")),
        ConnectorAnchor::EdgeMiddle { .. } => on(key!("anchor-edge")),
        ConnectorAnchor::Vertex { .. } => on(key!("anchor-vertex")),
    }
}

/// The reading of a slot of a joint as the last solve left it, in the units of its values.
fn reading(joint: Id<JointRec>, slot: JointSlot, kind: JointKind, read: &ToolRead<'_>) -> Option<f64> {
    slot_reading(Solved { facts: read.facts, evaluation: read.evaluation }, joint, slot, kind)
}

/// The state of a joint reopened: its values and limits read back by their keys (a free slot shows where the part
/// ended up, [`drive_defaults`]); the kind into its mode; the two connectors into their slots; a lock on for every
/// value the joint holds, a limit's switch on for every limit it holds; the hold; each end's place on its anchor and
/// its numbers.
///
/// # Errors
///
/// The joint is gone.
pub(super) fn reopened(tool: &Joint, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
    let mut state = values_only(&tool.spec, target, read)?;
    let ReopenTarget::Joint(id) = *target else { return Ok(state) };
    let Some(record) = read.doc.joint(id) else { return Ok(state) };
    let keys = &tool.keys;
    if let Ok(kind) = key_of(record.kind) {
        state.modes.insert(keys.kind.clone(), kind);
    }
    if let Ok(slide) = key_of(record.slide) {
        state.modes.insert(keys.slide.clone(), slide);
    }
    state.slots.insert(keys.first.clone(), SlotFill { values: vec![row_value(AnyId::Connector(record.first))] });
    state.slots.insert(keys.second.clone(), SlotFill { values: vec![row_value(AnyId::Connector(record.second))] });
    // the ends as reopened, what Esc puts back on an end picked anew
    state.slots.insert(keys.end_a.was.clone(), SlotFill { values: vec![row_value(AnyId::Connector(record.first))] });
    state.slots.insert(keys.end_b.was.clone(), SlotFill { values: vec![row_value(AnyId::Connector(record.second))] });
    let lit = |held: bool| if held { Lit::On } else { Lit::Off };
    for one in &keys.slots {
        let stored = record.slots.get(one.slot);
        state.switches.insert(one.lock.clone(), lit(stored.drive.is_some()));
        state.switches.insert(one.min_on.clone(), lit(stored.limits.min.is_some()));
        state.switches.insert(one.max_on.clone(), lit(stored.limits.max.is_some()));
    }
    state.switches.insert(keys.as_built.clone(), lit(matches!(record.hold, JointHold::AsBuilt { .. })));
    state.switches.insert(keys.global.clone(), lit(record.scope == JointScope::Global));
    let turned = side_in_effect(record, read.facts).facing == SideFacing::Turned;
    state.switches.insert(keys.side.clone(), lit(turned));
    state.set_fact(&keys.side_was, Found::from(turned));
    state.set_fact(&keys.faces, Found::from(on_faces(record, read.doc)));
    let nested = joint_home(read.doc, record).is_some_and(|home| home != read.doc.root());
    state.set_fact(&keys.nested, Found::from(nested));
    for end in ends_of(tool, record) {
        let Some(connector) = read.doc.connector(end.connector) else { continue };
        state.set_fact(&end.keys.extent, Found::from(has_extent(&connector.anchor)));
        state.set_fact(&end.keys.along, Found::from(matches!(connector.secondary, SecondaryAxis::Along(_))));
        if let Ok(point) = key_of(Point::of(connector.point)) {
            state.modes.insert(end.keys.point.clone(), point);
        }
        for one in end.keys.numbers() {
            let key = ValueKey::Connector(ConnectorValue { connector: connector.id, field: one.field });
            if let Some(entry) = usual::reopened_field(&read.doc, &key) {
                state.fields.insert(one.key.clone(), entry);
            }
        }
    }
    Ok(state)
}

/// Whether the reading of a slot stands at one of its limits ([`crate::common::at_stop`]).
fn at_stop(at: f64, slot: RelationSlot, read: &ToolRead<'_>) -> bool {
    stop_reached(Solved { facts: read.facts, evaluation: read.evaluation }, at, slot)
}

/// The words of the plate of the joint tool: the freedoms the kind chosen leaves; a freedom of the reopened joint
/// standing at a limit set for it; an axis picked for an end of it, an end of it anchored anew; the arrangement as it
/// stands asked (for a new joint, or taken on a reopened one) while a connector's place is not known yet, so Enter
/// would hold nothing; on a reopened joint, the hold taken or taken again, and the hold let go, as Enter will write
/// them. A freedom playing asks every frame.
pub(super) fn plate(tool: &Joint, state: &ToolState, read: &ToolRead<'_>) -> qymcad_tool::Derived {
    let mut said = vec![Plate::Freedoms { count: joint_freedom(Joint::kind(state.choice(&tool.keys.kind))) }];
    match Joint::edited(state.editing, read) {
        Some(record) => {
            let stopped = tool.keys.slots.iter().any(|one| {
                let slot = RelationSlot { joint: record.id, slot: one.slot };
                slot_frees(record.kind, one.slot)
                    && reading(record.id, one.slot, record.kind, read).is_some_and(|at| at_stop(at, slot, read))
            });
            if stopped {
                said.push(Plate::AtStop);
            }
            // an axis picked for an end is said as the released axis pick said it, while the bar holds it
            if tool.keys.ends().iter().any(|end| !state.values(&end.axis).is_empty()) {
                said.push(Plate::AxisSet);
            }
            // an end picked anew is said as the released re-pick said it, while the bar holds it
            for end in end_tags(tool) {
                let connector = if end.slot == &tool.keys.first { record.first } else { record.second };
                let stored = row_value(AnyId::Connector(connector));
                if state.values(end.slot).first().is_some_and(|value| *value != stored) {
                    said.push(Plate::AnchorReplaced { end: end.tag });
                }
            }
            let built_now = matches!(record.hold, JointHold::AsBuilt { .. });
            let asked =
                state.lit(&tool.keys.as_built) == Lit::On && (!built_now || state.lit(&tool.keys.again) == Lit::On);
            let frame = |connector| read.facts.connector_frame(connector);
            let known = as_built(&Known { first: frame(record.first), second: frame(record.second) }).is_some();
            // what the change of the hold comes to at Enter, said while the bar holds it, as the released switch said
            // it at once (`set_joint_as_built`, `clear_joint_as_built`)
            if asked && !known {
                said.push(Plate::AsBuiltUnknown);
            } else if asked {
                said.push(Plate::AsBuiltSet);
            } else if built_now && state.lit(&tool.keys.as_built) != Lit::On {
                said.push(Plate::AsBuiltCleared);
            }
        }
        None => {
            if state.lit(&tool.keys.as_built) == Lit::On
                && let Ok(inputs) = usual::inputs(&tool.spec, state)
                && let (Ok(first), Ok(second)) =
                    (pick(tool, inputs, &tool.keys.first, read), pick(tool, inputs, &tool.keys.second, read))
                && as_built(&Known { first: frame_of(&first, read), second: frame_of(&second, read) }).is_none()
            {
                said.push(Plate::AsBuiltUnknown);
            }
        }
    }
    let mut derived = saying(&said);
    // a joint reopened that could not enter the solve says why first, in red, with what to do, as the released bar did
    // from the one source its row in the panel speaks from (`joint_faults`)
    if let Some(record) = Joint::edited(state.editing, read)
        && let Some(fault) = crate::panel::fault_said(read.doc, read.facts, AssemblyRule::Joint(record.id))
    {
        // the reason and what to do on one line, as the released bar said them (`format!("{} {}", why, hint)`)
        let said = match fault.hint {
            Some(hint) => Notice {
                tone: fault.notice.tone,
                phrase: Phrase::new(key!("j-fault-said"))
                    .with("said", Arg::Phrase(Box::new(fault.notice.phrase)))
                    .with("hint", Arg::Phrase(Box::new(hint))),
            },
            None => fault.notice,
        };
        derived.says.insert(0, said);
    }
    if let Some(play) = Play::of(&state.memo) {
        derived.animates = Animates::EveryFrame;
        // the play is shown through the preview, a gesture of the session that lands nothing: the draft keeps the
        // drive the bar holds, so Enter writes the value chosen and the stop leaves the joint as it stood
        if let (Ok(inputs), Some(record)) = (usual::inputs(&tool.spec, state), Joint::edited(state.editing, read)) {
            let shown = changed(tool, &Edit { inputs, record, play: Some(play) }, read);
            derived.previews = Previews::Request(Box::new(shown));
        }
    }
    derived.names = part_names(tool, state, read);
    derived.defaults = drive_defaults(tool, state, read);
    derived
}

/// THE VALUE THE FIELD OF A DRIVE SHOWS while nobody typed into it: where the last solve left the slot of the reopened
/// joint, so the field follows a solve and a play as the released field followed them (`joint_slot_drag` read the
/// joint every frame), and the lock taken holds the part where it stands; 0 on a new joint and where no solve read it.
fn drive_defaults(tool: &Joint, state: &ToolState, read: &ToolRead<'_>) -> Vec<FieldSet> {
    let record = Joint::edited(state.editing, read);
    tool.keys
        .slots
        .iter()
        .map(|one| {
            let at = record.and_then(|record| reading(record.id, one.slot, record.kind, read));
            FieldSet { field: one.drive.clone(), input: ValueInput::Literal(at.unwrap_or(0.0)) }
        })
        .collect()
}

/// THE NAMES OF THE PARTS THE TWO ENDS STAND ON, for the titles of the sections of the box ("Part A: Bracket"): of a
/// reopened joint the owners of its connectors, of a new one the owners of what each anchor slot holds; an end not
/// picked yet is named by nothing.
fn part_names(tool: &Joint, state: &ToolState, read: &ToolRead<'_>) -> Vec<SlotName> {
    let edited = Joint::edited(state.editing, read);
    let inputs = usual::inputs(&tool.spec, state).ok();
    let owner_of = |connector| read.doc.connector(connector).map(|rec| rec.owner);
    let mut names = Vec::new();
    for slot in [&tool.keys.first, &tool.keys.second] {
        let owner = match (&edited, inputs) {
            (Some(record), _) if *slot == tool.keys.first => owner_of(record.first),
            (Some(record), _) => owner_of(record.second),
            (None, Some(inputs)) => match pick(tool, inputs, slot, read) {
                Ok(ConnectorPick::Existing(connector)) => owner_of(connector),
                Ok(ConnectorPick::New(new)) => Some(new.owner),
                Err(_) => None,
            },
            (None, None) => None,
        };
        if let Some(owner) = owner {
            names.push(SlotName { slot: slot.clone(), name: display_name(&read.doc, AnyId::Component(owner)) });
        }
    }
    names
}
