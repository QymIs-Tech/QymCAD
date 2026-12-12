//! The joint: two anchors picked on two parts (a face centre, an edge middle, the end of an edge by a vertex, the
//! origin of a component by its row, or a connector made before), its kind, where on the anchors the new connectors
//! stand, held as the parts stand or lining the connectors up, the values and limits of its slots and the turn and
//! offsets of each new connector typed at once, the freedoms its kind leaves said on the plate. Made, it is reopened
//! at once, as it is from its row: the roles swapped, the main axis flipped, the hold changed, the anchors picked
//! anew, each end's secondary axis picked or derived again or turned by a quarter, each end's turn, offsets and place
//! on its anchor, the value of each slot its kind moves locked or let go, each limit set or taken off, all of it one
//! Enter; a freedom with a range played over it and back until stopped. The first joint of an assembly grounds the
//! part of its first end, so the assembly has an anchor. The one job owned here: the joint tool, its
//! spec, hooks and contract; it reopens a joint.
//!
//! - `bar`: the codes of the bar and the box and when each part is shown.
//! - `change`: the request of a new joint and of a reopened one, the state of a reopen, the words of the plate.
//! - `play`: where a freedom playing stands and how a frame moves it.

mod bar;
mod change;
mod end_keys;
mod marks;
mod play;

use qymcad_doc::{Axis3, ComponentRec, Id, JointKind, JointRec, Refusal, RefusalPlace, RelationSlot, joint_kind_name};
use qymcad_math::Point3;
use qymcad_ops::{SweepAsk, drive_sweep, part_under};
use qymcad_phrase::{Arg, Key, MessageKey, Notice, Phrase, Tone, key};
use qymcad_raster::OverlayList;
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxPlace, ChoiceKey, Derived, Editing, Ends, FieldCase, FieldKey, Flow, Follow,
    Gesture, HitAnswer, Lit, Made, ModeCase, ModeIs, ModeOutcome, Moved, Pick, PressAnswer, PressKey, PreviewKind,
    Product, Remember, ReopenTarget, Reopens, SequenceCase, SequenceOutcome, SlotFill, SlotHeld, SlotValue, SwitchCase,
    SwitchIs, ToolRead, ToolSpec, ToolStart, ToolState, Wanted, usual,
};

use self::bar::{Keys, Parts};
use self::change::Edit;
use self::end_keys::EndKeys;
use self::play::Play;
use super::connector::quarter_more;
use super::kit::{
    Asked, BLOCK, Basis, Built, Chosen, Counts, Done, FIRST_EDGE, FIRST_FRONT, FIRST_TOP, Follows, Held, Outside,
    Recipe, Records, SECOND_TOP, anchor_of, assembly_and_values, choices, chosen, component_of, connector_of, contract,
    counted, elsewhere, held, hidden_skipped, key_of, level_of, missed_said, one_tool, refused, said_asked, said_done,
};
use crate::common::{KitFault, ToolGroup, bench, tool_id};
use qymcad_tool::Found;
use qymcad_tool::FrameHooks;

/// The joint.
pub(crate) const TOOL: &str = "joint";
/// The mode group of the joint's kind.
pub(crate) const KIND: &str = "kind";
/// The rigid kind: the preset of the key J.
pub(crate) const RIGID: &str = "rigid";
/// The mode group of the axis a slider travels along.
pub(crate) const SLIDE: &str = "slide";

/// The middle of the front top edge of the second block of the fixtures.
const SECOND_EDGE: Point3 = Point3 { x: 80.0, y: 0.0, z: 10.0 };
/// The flat face of the block of the fixture of a block and a shaft, seen from the front.
const BLOCK_FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 5.0 };
/// The round face of the shaft of that fixture.
const SHAFT_SIDE: Point3 = Point3 { x: 70.0, y: 10.0, z: 5.0 };
/// The name of the second block of that fixture as the tree shows it, by the program's own count of parts.
const SECOND_BLOCK: &str = "Part 2";

impl Chosen for JointKind {
    const ALL: &'static [JointKind] = &[
        JointKind::Rigid,
        JointKind::Revolute,
        JointKind::Slider,
        JointKind::Cylindrical,
        JointKind::Planar,
        JointKind::Ball,
        JointKind::PinSlot,
        JointKind::Parallel,
    ];

    fn code(self) -> &'static str {
        match self {
            JointKind::Rigid => RIGID,
            JointKind::Revolute => "revolute",
            JointKind::Slider => "slider",
            JointKind::Cylindrical => "cylindrical",
            JointKind::Planar => "planar",
            JointKind::Ball => "ball",
            JointKind::PinSlot => "pin-slot",
            JointKind::Parallel => "parallel",
        }
    }

    /// The name of the kind, by the document's one door for it, so the bar, the tree and a made name agree.
    fn word(self) -> MessageKey {
        joint_kind_name(self).key
    }
}

/// The joint tool.
struct Joint {
    spec: ToolSpec,
    keys: Keys,
}

impl Joint {
    fn new() -> Result<Joint, KitFault> {
        let bench = bench()?;
        let keys = Keys::new()?;
        let Parts { modes, switches, presses, slots, fields } = bar::parts(&keys, choices::<JointKind>()?)?;
        let spec = ToolSpec {
            id: tool_id(&bench, TOOL)?,
            head: crate::commands::head_of(TOOL)?,
            flow: Flow::Command,
            modes,
            switches,
            presses,
            slots,
            fields,
            handles: Vec::new(),
            ends: Ends::ApplyCancel,
            // made at its second click the joint goes on in hand, edited ([`Recipe::after`]); Apply in the box of the
            // editing puts it down
            after_apply: AfterApply::Continue,
            product: assembly_and_values()?,
            reopens: vec![Reopens::Joint],
            remembers: Remember::Nothing,
            box_place: BoxPlace::BySlot(keys.second.clone()),
            // the joint laid in the document while it is edited and its freedom played, the assembly solved in each
            // frame, as the released joint console settled the mechanism in the frame (`joint_console_settle`); Enter
            // finishes the gesture, one step
            preview: PreviewKind::Gesture,
            layout: bar::layout(&keys),
        };
        Ok(Joint { spec, keys })
    }

    /// The kind the mode is set to.
    fn kind(choice: Option<&ChoiceKey>) -> JointKind {
        chosen(choice, JointKind::Rigid)
    }

    /// The axis a slider travels along, as the bar chose it.
    fn slide(choice: Option<&ChoiceKey>) -> Axis3 {
        chosen(choice, qymcad_doc::slide_default())
    }

    /// The joint the tool edits.
    fn editing(editing: Editing) -> Option<Id<JointRec>> {
        match editing {
            Editing::Joint(joint) => Some(joint),
            Editing::New
            | Editing::Node(_)
            | Editing::Relation(_)
            | Editing::SketchItem(_)
            | Editing::CompPattern(_)
            | Editing::Connector(_)
            | Editing::Param(_)
            | Editing::Mate(_)
            | Editing::AddOn(_) => None,
        }
    }

    /// The joint the tool edits and its record.
    fn edited<'a>(editing: Editing, read: &ToolRead<'a>) -> Option<&'a JointRec> {
        read.doc.joint(Joint::editing(editing)?)
    }

    /// The component a slot value of an anchor stands on: the owner of a connector picked by its row, or the
    /// component of the assembly worked in the geometry picked belongs to.
    fn owner(value: &SlotValue, read: &ToolRead<'_>) -> Option<Id<ComponentRec>> {
        match connector_of(value) {
            Some(connector) => read.doc.connector(connector).map(|c| c.owner),
            None => level_of(value, read),
        }
    }

    /// The part a slot value of an anchor stands on itself: the part under the anchor of a connector picked by its row
    /// (a connector of a joint is owned by the component of the assembly worked in, the subassembly holding the part),
    /// its owner for an anchor at an origin; the component the geometry picked belongs to.
    fn part(value: &SlotValue, read: &ToolRead<'_>) -> Option<Id<ComponentRec>> {
        match connector_of(value) {
            Some(connector) => {
                let record = read.doc.connector(connector)?;
                part_under(read.doc, &record.anchor).ok().flatten().or(Some(record.owner))
            }
            None => component_of(value, read.doc),
        }
    }

    /// The facts of a new joint: each end picked on geometry is made with the joint, so its numbers are shown; an end
    /// picked as a connector keeps its own.
    /// Each end picked on geometry offers in the box where on the anchor it stands (the middle or a face of its
    /// extent) and its secondary axis, as the released box of a joint just made did.
    fn with_ends(&self, mut state: ToolState, read: &ToolRead<'_>) -> ToolState {
        let keys = &self.keys;
        let mut mark = |end: &EndKeys, slot: &qymcad_tool::SlotKey| {
            let value = state.values(slot).first().copied();
            let fresh = value.as_ref().is_some_and(|value| connector_of(value).is_none());
            state.set_fact(&end.fresh, Found::from(fresh));
            if fresh && let Some(anchor) = value.as_ref().and_then(|value| anchor_of(value, read)) {
                state.set_fact(&end.extent, Found::from(crate::all::kit::has_extent(&anchor)));
            }
        };
        mark(&keys.end_a, &keys.first);
        mark(&keys.end_b, &keys.second);
        state
    }

    /// The state with the play stopped: the record of the tool emptied, the joint as the bar held it before.
    fn stopped(&self, state: &ToolState) -> ToolState {
        let mut next = state.clone();
        next.memo = qymcad_tool::Memo::empty();
        next.set_fact(&self.keys.playing, Found::Not);
        next
    }
}

/// The words a joint being edited leaves its editing with, at every door.
const EDIT_DONE: Key = key!("g-joint-edit-done");

impl Recipe for Joint {
    /// A joint being edited - reopened, or made by its two picks with its box up - says its editing is over, as the
    /// released `joint_edit_leave` said at every door; a joint not made yet is cancelled.
    fn cancelled(&self, state: &ToolState) -> Option<Key> {
        let both = !state.values(&self.keys.first).is_empty() && !state.values(&self.keys.second).is_empty();
        if Joint::editing(state.editing).is_some() || both { Some(EDIT_DONE) } else { Some(key!("j-cancelled")) }
    }

    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// A joint refuses a part outside the assembly worked in in its own words, as the released pick said.
    fn outside(&self) -> Outside {
        Outside::Refused(key!("j-outside-assembly-joint"))
    }

    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let mut state = usual::start_from_selection(&self.spec, start);
        state.set_fact(&self.keys.preset, Found::from(start.preset.is_some()));
        Ok(self.with_ends(state, read))
    }

    /// An anchor the last rebuild cannot tell yet is refused in words, as is a connector picked anew for a joint
    /// reopened (it is re-anchored on geometry, not moved onto another connector) and an anchor on the part of the
    /// other end: the tool waits for an anchor on the other part. A secondary axis is any face or edge. An anchor taken
    /// tells whether the joint makes the connector of its end.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        if let Some(end) = self.keys.ends().into_iter().find(|end| state.lit(&end.aim) == Lit::On) {
            return axis_aimed(state, end, pick, read);
        }
        let answer = usual::fill_by_wants(&self.spec, state, pick);
        let HitAnswer::Fill(put) = &answer else { return answer };
        let put = &by_sort(&self.keys, state, put, read);
        let keys = &self.keys;
        if put.slot != keys.first && put.slot != keys.second {
            if anchor_of(&put.value, read).is_none() {
                return HitAnswer::Refuse(refused(key!("j-axis-no-direction")));
            }
            return answer;
        }
        if let Some(refusal) = self.anchor_refused(state, put, read) {
            return HitAnswer::Refuse(refusal);
        }
        if let Some(answer) = self.against_other(state, put, read) {
            return answer;
        }
        self.anchor_taken(state, put, read)
    }

    /// The quarter turn of an end adds 90 deg to that end's turn; a play of a freedom starts it over the range of its
    /// drive, from its start; the stop ends it; a press of the hold sets it for Enter.
    fn pressed(&self, state: &ToolState, press: &PressKey, read: &ToolRead<'_>) -> PressAnswer {
        let keys = &self.keys;
        if let Some(end) = keys.ends().into_iter().find(|end| end.roll == *press) {
            let mut next = state.clone();
            next.fields.insert(end.turn.clone(), quarter_more(state, &end.turn));
            return PressAnswer::Replace(Box::new(next));
        }
        if *press == keys.stop {
            return PressAnswer::Replace(Box::new(self.stopped(state)));
        }
        if let Some(next) =
            change::turn_pressed(keys, state, press).or_else(|| change::hold_pressed(keys, state, press))
        {
            return PressAnswer::Replace(Box::new(next));
        }
        let Some(play) = keys.plays.iter().find(|play| play.press == *press) else { return PressAnswer::Pass };
        let Some(joint) = Joint::editing(state.editing) else { return PressAnswer::Pass };
        let slot = RelationSlot { joint, slot: play.slot };
        let ask = SweepAsk { view: read.doc, evaluation: read.evaluation, facts: read.facts, slot };
        let Some(sweep) = drive_sweep(ask) else { return PressAnswer::Refuse(refused(key!("j-anim-no-range"))) };
        let mut next = state.clone();
        next.memo = Play::started(play.slot, sweep).memo();
        next.set_fact(&keys.playing, Found::Holds);
        PressAnswer::Replace(Box::new(next))
    }

    /// A frame of the view moves a freedom playing along its range; anything else of the pointer leaves the joint as
    /// it is.
    fn pointer(&self, state: &ToolState, at: &Pick, _read: &ToolRead<'_>) -> Follow {
        let (Gesture::Frame { since }, Some(play)) = (at.gesture, Play::of(&state.memo)) else {
            return Follow::Nothing;
        };
        let mut next = state.clone();
        next.memo = play.stepped(since).memo();
        Follow::Moves(Box::new(Moved { state: next, ghost: OverlayList::default() }))
    }

    /// The words of the plate: the freedoms the kind leaves, a freedom standing at its limit, a hold as it stands
    /// asked where a connector's place is not known yet.
    /// A new joint with no anchor picked yet says once on the status line what to click, as the released take did:
    /// by its button the kind and a place on each part (`start_joint_pick`), by the key J the rigid joint's hint
    /// (`assembly_hotkey`); its first anchor held, that part B is next (`joint_pick_anchor_click`). A joint reopened
    /// says the kind chosen on its bar while it differs from the record's (`g-joint-kind-set`).
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let derived = self.editing_said(said_done(change::plate(self, state, read), state, &Done::Joint), state, read);
        let mut derived = said_asked(derived, state, self.asked(state));
        // the sort of anchor is inferred under the cursor, and the bar says so, as the released bar did
        derived.bar_says.push(super::kit::anchor_inferred());
        let kind = Joint::kind(state.choice(&self.keys.kind));
        // each value of the box is captioned by what it is for the kind, as the released box named it
        for one in &self.keys.slots {
            derived.words.push(qymcad_tool::OptionWords {
                of: qymcad_tool::OptionOf::Field(one.drive.clone()),
                word: Phrase::new(slot_caption(kind, one.slot)),
                hint: None,
            });
        }
        // each end of a reopened joint is described by what it stands on, "A: face - Block 2", as the released bar
        // read it (`anchor_desc`)
        derived.words.extend(change::ends_said(self, state, read));
        derived.words.extend(self.anchor_asks(state));
        // the lower limit of each slot captioned by what the slot is for the kind, the row holding no caption
        for one in &self.keys.slots {
            let what = Arg::Phrase(Box::new(Phrase::new(slot_caption(kind, one.slot))));
            derived.words.push(qymcad_tool::OptionWords {
                of: qymcad_tool::OptionOf::Switch(one.min_on.clone()),
                word: Phrase::new(key!("j-limit-of")).with("what", what),
                hint: None,
            });
        }
        if let Some(once) = self.stepped_back_said(state) {
            derived.said_once = Some(once);
        }
        // a joint reopened says the kind chosen once, as the released change of kind said it (`g-joint-kind-set`)
        match Joint::edited(state.editing, read) {
            Some(record) if record.kind != kind => {
                Derived { said_once: Some(Notice::of(&Asked::KindSet { kind })), ..derived }
            }
            Some(_) | None => derived,
        }
    }

    /// A new joint of the kind between the two connectors, held as asked, with the values, the limits and the numbers
    /// of its new connectors typed; a reopened one, every change of the bar in one step. A freedom playing is shown,
    /// not applied ([`change::plate`]): Enter writes the drive the bar holds, not the place the play stands at.
    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<Product, Wanted> {
        let request = match Joint::edited(inputs.editing(), read) {
            Some(record) => change::changed(self, &Edit { inputs, record, play: None }, read),
            None => change::made(self, inputs, read)?,
        };
        Ok(Product::Operation(Box::new(request)))
    }

    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        change::reopened(self, target, read)
    }

    /// A new joint made at its second click goes on in hand, edited as the joint it is now, marked made by this take
    /// so Esc takes it back. Apply in the box puts the joint down, as the released Apply in the box of a joint left
    /// nothing in hand (`AfterApply::Select`); its flip, roles and anchors are reached again by a double click on its
    /// row.
    fn after(&self, state: &ToolState, made: &Made, read: &ToolRead<'_>) -> After {
        if Joint::editing(state.editing).is_some() {
            return After::PutDown;
        }
        let joint =
            made.made.iter().find_map(|id| if let qymcad_doc::AnyId::Joint(joint) = id { Some(*joint) } else { None });
        let Some(joint) = joint else { return After::PutDown };
        match change::reopened(self, &ReopenTarget::Joint(joint), read) {
            Ok(mut editing) => {
                editing.set_fact(&self.keys.made_here, Found::Holds);
                After::Continue(Box::new(editing))
            }
            Err(_) => After::PutDown,
        }
    }

    /// Esc stops a freedom playing first, leaving the joint as the bar held it. A joint reopened then ends its editing,
    /// as the released step back of the editing did with no pick armed (`back`: nothing left): the anchors it was
    /// reopened with are the record's, not picks to let go. A new joint lets go of its last pick.
    fn back(&self, state: &ToolState) -> Back {
        if Play::of(&state.memo).is_some() {
            return Back::Replace(Box::new(self.stopped(state)));
        }
        if Joint::editing(state.editing).is_some() {
            return self.edit_back(state);
        }
        usual::release_every_pick(&self.spec, state)
    }

    fn frame(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

/// THE CAPTION OF THE VALUE OF A SLOT for a kind of joint, as the released box named it (`joint_slot_words`): the first
/// a turn; the second an angle X of a ball, an offset X of a planar, a gap of a rigid, else an offset; the third an
/// angle Y of a ball, else an offset Y.
pub(crate) fn slot_caption(kind: JointKind, slot: qymcad_doc::JointSlot) -> Key {
    use qymcad_doc::JointSlot::{First, Second, Third};
    match (slot, kind) {
        (First, _) => key!("j-row-angle"),
        (Second, JointKind::Ball) => key!("j-row-angle-x"),
        (Second, JointKind::Planar) => key!("j-row-offset-x"),
        (Second, JointKind::Rigid) => key!("j-row-gap"),
        (Second, _) => key!("j-row-offset"),
        (Third, JointKind::Ball) => key!("j-row-angle-y"),
        (Third, _) => key!("j-row-offset-y"),
    }
}

/// What the slot of an anchor asks in while it is empty.
struct AnchorAsk<'a> {
    slot: &'a qymcad_tool::SlotKey,
    words: Key,
}

impl Joint {
    /// An anchor refused in words: no connector and no geometry the last rebuild can tell, or a connector picked anew
    /// for an end of a reopened joint (it is re-anchored on geometry, not moved onto another connector).
    fn anchor_refused(&self, state: &ToolState, put: &qymcad_tool::SlotPut, read: &ToolRead<'_>) -> Option<Refusal> {
        let picked_connector = connector_of(&put.value);
        if picked_connector.is_none() && anchor_of(&put.value, read).is_none() {
            return Some(refused(key!("j-geometry-missing")));
        }
        let record = Joint::edited(state.editing, read)?;
        let now = if put.slot == self.keys.first { record.first } else { record.second };
        picked_connector.is_some_and(|picked| picked != now).then(|| refused(key!("j-conn-pick")))
    }

    /// An anchor met against the one the other end holds: the same place again lets the other anchor go and the
    /// joint asks for it anew, as the released second click on the place of anchor A did, saying `jt-click-a` (the
    /// fact `let_go`, read by the derive); by origins the pick is the part as a whole, so a second click on the same
    /// part is no place clicked again. One part waits for an anchor on the other, said as information; two parts of
    /// one subassembly are refused: their joint is made inside it, as the released click said.
    fn against_other(&self, state: &ToolState, put: &qymcad_tool::SlotPut, read: &ToolRead<'_>) -> Option<HitAnswer> {
        let keys = &self.keys;
        let other = if put.slot == keys.second { &keys.first } else { &keys.second };
        let held = held(state, other)?;
        if *held == put.value && state.lit(&keys.origin) == Lit::Off {
            let mut next = state.clone();
            next.slots.remove(other);
            next.set_fact(&keys.let_go, Found::Holds);
            return Some(HitAnswer::Replace(Box::new(self.with_ends(next, read))));
        }
        let level = Joint::owner(held, read)?;
        if Joint::owner(&put.value, read) != Some(level) {
            return None;
        }
        if Joint::part(held, read) != Joint::part(&put.value, read) {
            return Some(HitAnswer::Refuse(refused(key!("j-same-subassembly"))));
        }
        // a reopened joint refuses an anchor on the part of its other end, as the released re-pick did
        if Joint::editing(state.editing).is_some() {
            return Some(HitAnswer::Refuse(refused(key!("j-same-part"))));
        }
        let told = Phrase::new(key!("j-pick-other-part"));
        Some(HitAnswer::Refuse(Refusal::informed(told, RefusalPlace::Whole)))
    }

    /// An anchor taken into its slot. An end of a reopened joint picked anew shows the side the joint will stand on
    /// at once; the second end of a new joint makes it, and the take goes on editing it, as the released second click
    /// made the joint and opened it ("Editing: Revolute 1"): its freedoms play, its side turns, at once.
    fn anchor_taken(&self, state: &ToolState, put: &qymcad_tool::SlotPut, read: &ToolRead<'_>) -> HitAnswer {
        let keys = &self.keys;
        let mut next = state.clone();
        next.slots.insert(put.slot.clone(), SlotFill::of(vec![put.value]));
        next.set_fact(&keys.let_go, Found::Not);
        next.set_fact(&keys.axis_off, Found::Not);
        next.set_fact(&keys.end_back, Found::Not);
        if Joint::editing(state.editing).is_some()
            && let Some(lit) = change::side_after_pick(self, &next, read)
        {
            next.switches.insert(keys.side.clone(), lit);
        }
        let next = self.with_ends(next, read);
        if Joint::editing(state.editing).is_none()
            && held(&next, &keys.first).is_some()
            && held(&next, &keys.second).is_some()
        {
            return HitAnswer::Finish(Box::new(next));
        }
        HitAnswer::Replace(Box::new(next))
    }

    /// A joint reopened: the range of every bounded freedom and its axis drawn while it is edited, as released; its
    /// editing said over at Apply too, a change applied or none, as the released `exit_joint_edit` said, reached at
    /// Apply through `joint_edit_keep`; a joint made by this take said made at its Apply, and taken back at Esc.
    fn editing_said(&self, mut derived: Derived, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        if let Some(joint) = Joint::editing(state.editing).and_then(|joint| read.doc.joint(joint)) {
            derived.inputs.items.extend(marks::marks(joint, read));
        }
        if Joint::editing(state.editing).is_some() {
            let over = if state.facts.contains(&self.keys.made_here) {
                derived.takes_back = qymcad_tool::TakesBack::MadeStep;
                Notice::of(&Done::Joint)
            } else {
                Notice { tone: Tone::Info, phrase: Phrase::new(EDIT_DONE) }
            };
            derived.said_done = Some(over.clone());
            derived.said_unchanged = Some(over);
        }
        derived
    }

    /// What the status line asks for by the anchors held: the kind and a place on each part, the rigid joint's hint
    /// by the key J, part B once anchor A is held; both held, the line of messages says so, not that part B is still
    /// wanted.
    fn asked(&self, state: &ToolState) -> Option<Asked> {
        match (held(state, &self.keys.first), held(state, &self.keys.second)) {
            (None, None) if state.facts.contains(&self.keys.preset) => Some(Asked::RigidJoint),
            (None, None) => Some(Asked::Joint { kind: Joint::kind(state.choice(&self.keys.kind)) }),
            (Some(_), None) => Some(Asked::AnchorAPicked),
            (Some(_), Some(_)) => Some(Asked::BothPicked),
            (None, Some(_)) => None,
        }
    }

    /// The anchors asked for as the released bar asked: a place on the part, or the part by its origin, on part A,
    /// then on part B (`jt-click-a`, `jt-click-b`).
    fn anchor_asks(&self, state: &ToolState) -> Vec<qymcad_tool::OptionWords> {
        let what = Arg::Phrase(Box::new(Phrase::new(self.anchor_target(state))));
        let asks = [
            AnchorAsk { slot: &self.keys.first, words: key!("jt-click-a") },
            AnchorAsk { slot: &self.keys.second, words: key!("jt-click-b") },
        ];
        asks.iter()
            .filter_map(|ask| usual::slot_asks(state, ask.slot, Phrase::new(ask.words).with("what", what.clone())))
            .collect()
    }

    /// What an anchor is by the switch of origins: the part by its origin, or a place on it.
    fn anchor_target(&self, state: &ToolState) -> Key {
        match state.lit(&self.keys.origin) {
            Lit::On => key!("j-origin-lower"),
            Lit::Off => key!("j-place-lower"),
        }
    }

    /// A step back said once, as the released step back said it: anchor A let go by a second click on its place,
    /// else an end picked anew put back, else the pick of an axis put away by Esc.
    fn stepped_back_said(&self, state: &ToolState) -> Option<Notice> {
        let info = |phrase| Some(Notice { tone: Tone::Info, phrase });
        if state.facts.contains(&self.keys.let_go) && held(state, &self.keys.first).is_none() {
            let what = Arg::Phrase(Box::new(Phrase::new(self.anchor_target(state))));
            return info(Phrase::new(key!("jt-click-a")).with("what", what));
        }
        if state.facts.contains(&self.keys.end_back) {
            return info(Phrase::new(key!("in-anchor-swap-cancelled")));
        }
        if state.facts.contains(&self.keys.axis_off) {
            return info(Phrase::new(key!("in-axis-pick-cancelled")));
        }
        None
    }

    /// Esc on a reopened joint steps back as the released editing did: the pick of an axis armed is put away ("Picking
    /// the axis is cancelled"), then an end picked anew is put back on the connector it stood on ("Swapping the anchor
    /// is cancelled"), then the editing ends.
    fn edit_back(&self, state: &ToolState) -> Back {
        let keys = &self.keys;
        if let Some(end) = keys.ends().into_iter().find(|end| state.lit(&end.aim) == Lit::On) {
            let mut next = state.clone();
            next.switches.insert(end.aim.clone(), Lit::Off);
            next.set_fact(&keys.axis_off, Found::Holds);
            return Back::Replace(Box::new(next));
        }
        let ends = [EndSlot { slot: &keys.first, end: &keys.end_a }, EndSlot { slot: &keys.second, end: &keys.end_b }];
        for one in ends {
            let was = state.values(&one.end.was);
            if !was.is_empty() && state.values(one.slot) != was {
                let mut next = state.clone();
                next.slots.insert(one.slot.clone(), SlotFill::of(was.to_vec()));
                next.set_fact(&keys.end_back, Found::Holds);
                // the side shown goes back with the end, to the side the joint stood on when reopened
                let side = if state.facts.contains(&keys.side_was) { Lit::On } else { Lit::Off };
                next.switches.insert(keys.side.clone(), side);
                return Back::Replace(Box::new(next));
            }
        }
        Back::Nothing
    }
}

/// A pick while the axis of `end` is armed goes to that axis: an edge or a face with a direction, the arm put away
/// as the released pick did once the axis was set; geometry with no direction is refused.
fn axis_aimed(state: &ToolState, end: &EndKeys, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
    // an edge or a face, the kinds the axis of an end takes, as the released axis pick took them
    if !matches!(pick.on.kind(), qymcad_pick::WantKind::Edge | qymcad_pick::WantKind::Face) {
        return HitAnswer::Refuse(refused(key!("j-axis-no-direction")));
    }
    let Some(picked) = pick.on.picked() else { return HitAnswer::Refuse(refused(key!("j-axis-miss"))) };
    let value = SlotValue::Item(picked);
    if anchor_of(&value, read).is_none() {
        return HitAnswer::Refuse(refused(key!("j-axis-no-direction")));
    }
    let mut next = state.clone();
    next.slots.insert(end.axis.clone(), SlotFill::of(vec![value]));
    next.switches.insert(end.aim.clone(), Lit::Off);
    HitAnswer::Replace(Box::new(next))
}

/// An end of a joint: the slot of its anchor and the codes of the end.
#[derive(Clone, Copy)]
struct EndSlot<'a> {
    slot: &'a qymcad_tool::SlotKey,
    end: &'a EndKeys,
}

/// The anchor a pick of an end gives, of the sort the bar asks now: by origins, the part the click is on as a whole,
/// whose anchor is its origin ([`anchor_of`]), so the sort is held by the pick and another kind chosen after does not
/// move it; by a place, the place clicked.
fn by_sort(keys: &Keys, state: &ToolState, put: &qymcad_tool::SlotPut, read: &ToolRead<'_>) -> qymcad_tool::SlotPut {
    let end = put.slot == keys.first || put.slot == keys.second;
    let part = component_of(&put.value, read.doc).filter(|_| end && state.lit(&keys.origin) == Lit::On);
    match part {
        Some(part) => qymcad_tool::SlotPut {
            slot: put.slot.clone(),
            value: SlotValue::Item(qymcad_select::Picked::whole(qymcad_doc::ItemRef::Record(
                qymcad_doc::AnyId::Component(part),
            ))),
        },
        None => put.clone(),
    }
}

impl FrameHooks for Joint {
    /// The pick of the axis armed on one end lets the other's go: one end at a time, as the released `axis_pick` held
    /// one connector.
    fn switched(&self, state: &ToolState, switch: &SwitchIs, _read: &ToolRead<'_>) -> Option<ToolState> {
        let armed = self.keys.ends().into_iter().find(|end| end.aim == switch.key && switch.is == Lit::On)?;
        let mut next = state.clone();
        for end in self.keys.ends().into_iter().filter(|end| end.aim != armed.aim) {
            next.switches.insert(end.aim.clone(), Lit::Off);
        }
        Some(next)
    }

    /// A value typed for a freedom pins it: its lock closes, as the released box pinned a degree typed into its field
    /// (`popup.rs`: "typed, the degree is pinned").
    fn typed(&self, state: &ToolState, field: &FieldKey) -> Option<ToolState> {
        let one = self.keys.slots.iter().find(|one| one.drive == *field && state.lit(&one.lock) == Lit::Off)?;
        let mut next = state.clone();
        let _was = next.switches.insert(one.lock.clone(), Lit::On);
        Some(next)
    }

    /// ANOTHER KIND CHOSEN TAKES THE ANCHORS BY THEIR PLACE AGAIN: a change of kind does not carry the sort of anchor
    /// over, as the released joint set the sort back to a place on the part (`anchor_mode = 0`) with a new kind; an
    /// anchor held keeps its own sort, held by its pick ([`by_sort`]).
    fn chose(&self, state: &ToolState, mode: &ModeIs, _read: &ToolRead<'_>) -> Option<ToolState> {
        if mode.group != self.keys.kind || state.lit(&self.keys.origin) == Lit::Off {
            return None;
        }
        let mut next = state.clone();
        let _was = next.switches.insert(self.keys.origin.clone(), Lit::Off);
        Some(next)
    }

    /// A click on nothing is refused "Missed - click a face of the part (or press Esc to cancel)", as the released
    /// pick of an anchor said (`joint_pick_inferred_click`); by origins, "Missed the part: click on its body", as the
    /// released pick of an origin said.
    fn missed(&self, state: &ToolState) -> Option<Refusal> {
        // the pick of an axis armed and the click on nothing, as the released axis pick said
        if self.keys.ends().into_iter().any(|end| state.lit(&end.aim) == Lit::On) {
            return Some(refused(key!("j-axis-miss")));
        }
        let by_origins = state.lit(&self.keys.origin) == Lit::On;
        Some(refused(if by_origins { key!("j-body-miss") } else { key!("vp-miss-face-cancel") }))
    }
}

/// The contract of the joint: a face of each block of the fixture make one joint and its two connectors, the first
/// block grounded as nothing of the fixture is, its first value typed 30 too; the revolute
/// kind makes one joint too, as does the joint held as it stands and the first value locked; the numbers of each end
/// made typed at once, and typed on the reopened joint, keep it one. On two edges, on the rows of the two blocks (their
/// origins) and on the flat face of a block and the round face of a shaft, one joint each. A second pick on the part
/// of the first is refused.
fn built() -> Result<Built, KitFault> {
    let tool = Joint::new()?;
    let records = Records { mates: Some(0), connectors: Some(2), relations: Some(0) };
    let made = counted(&Counts { parts: 2, grounded: 1, joints: 1, assemblies: 0 }, records);
    let keys = &tool.keys;
    let builds = || ModeOutcome::Builds(made.clone());
    let on = |key: &qymcad_tool::SwitchKey| SwitchCase {
        mode: None,
        switch: SwitchIs { key: key.clone(), is: Lit::On },
        outcome: builds(),
    };
    let mut reopened = Vec::new();
    for end in keys.ends() {
        for one in end.numbers() {
            reopened.push(FieldCase { field: one.key.clone(), typical: 5.0, outcome: made.clone() });
        }
    }
    let first = keys.slots.first().map(|one| &one.lock);
    let twice = |a: Aim, b: Aim| elsewhere("two-blocks-in-assembly", vec![a, b], made.clone());
    let mut contract = contract(Basis {
        tool: tool.spec.id.clone(),
        fixture: "two-blocks-in-assembly",
        picks: vec![Aim::Face(FIRST_TOP), Aim::Face(SECOND_TOP)],
        wrong: Vec::new(),
        // the value of the first slot, the turn of the rigid kind a fresh take opens on: hidden until both ends are
        // picked, shown by the ordinary clicks and typed then, its range swept as every value of a tool is
        typical: keys
            .slots
            .first()
            .map(|one| FieldCase { field: one.drive.clone(), typical: 30.0, outcome: made.clone() })
            .into_iter()
            .collect(),
        reopened,
        // every kind but the rigid one a fresh take starts with makes one joint on the two tops
        modes: <JointKind as Chosen>::ALL
            .iter()
            .filter(|kind| **kind != JointKind::Rigid)
            .map(|kind| {
                Ok(ModeCase { mode: ModeIs { group: keys.kind.clone(), choice: key_of(*kind)? }, outcome: builds() })
            })
            .collect::<Result<_, KitFault>>()?,
        switches: [Some(&keys.as_built), first].into_iter().flatten().map(on).collect(),
        skips: hidden_skipped(),
        result: made.clone(),
        node: None,
        undo: Some(key!("jt-joint-btn")),
        fixtures: vec![
            twice(Aim::Edge(FIRST_EDGE), Aim::Edge(SECOND_EDGE))?,
            twice(Aim::Named(BLOCK.to_owned()), Aim::Named(SECOND_BLOCK.to_owned()))?,
            elsewhere("block-and-shaft-in-assembly", vec![Aim::Face(BLOCK_FRONT), Aim::Face(SHAFT_SIDE)], made)?,
        ],
        sequences: vec![SequenceCase {
            fixture: None,
            mode: None,
            clicks: vec![Aim::Face(FIRST_TOP), Aim::Face(FIRST_FRONT)],
            // the second anchor on the part of the first is not taken: the joint waits for the other part
            outcome: SequenceOutcome::Holds(vec![SlotHeld { slot: keys.first.clone(), count: 1 }]),
            switch: None,
        }],
        follows: Follows::default(),
    })?;
    missed_said(&mut contract, key!("vp-miss-face-cancel"));
    Ok(Built { tool: Held::tool(tool), contract })
}

/// The tools of the group and their contracts.
pub(crate) fn group() -> ToolGroup {
    one_tool(built())
}
