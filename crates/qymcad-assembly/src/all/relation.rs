//! The relation: the freedoms of two joints picked from the list tied by a named ratio (gear, rack and pinion,
//! linear), or the turn and the travel of one cylindrical joint (screw), with its sense; reopened from its row, what it
//! ties, how and which way changed with its ratio in one step. The one job owned here: the relation tool, its spec,
//! hooks and contract.

use std::collections::BTreeMap;

use qymcad_doc::{
    AnyId, Id, JointKind, JointRec, JointSlot, RatioMeaning, Refusal, RefusalPlace, RelationJoints, RelationKind,
    RelationMotion, RelationRec, RelationSense, RelationSlot, ValueKey,
};
use qymcad_ops::{AssemblyOp, ChangeRelation, NamedValue, NewRelation, OpRequest, SetValue, ValueOp, free_slot};
use qymcad_phrase::{Key, MessageKey, Phrase, key};
use qymcad_tool::{
    After, AfterApply, Aim, BoxLayout, BoxPlace, Condition, Derived, Editing, Ends, FieldAnchor, FieldCase,
    FieldDefault, FieldKey, FieldSpec, FieldValue, FixtureCase, Flow, FrameHooks, HitAnswer, IconId, Lit, Made,
    ModeCase, ModeGroup, ModeIs, ModeKey, ModeOutcome, NameReach, Naming, Need, OpField, OptionOf, OptionWords, Pick,
    PressAnswer, PressKey, PreviewKind, Product, Remember, ReopenTarget, Reopens, RowKind, Shown, SlotFill, SlotKey,
    SwitchCase, SwitchIs, SwitchKey, SwitchSpec, ToolRead, ToolSpec, ToolState, Wanted, usual,
};
use qymcad_tool::{ContractPoint, GroupPlace, Skip, SkipWhy};

use super::kit::{
    Asked, Basis, Built, Chosen, Counts, Done, Follows, Held, ONE, Recipe, Records, SlotDraft, Steps, Typed,
    assembly_and_values, choices, chosen, contract, counted, fixture, head, joint_anchors, joint_of, key_of, name_kept,
    no_press, nothing_derived, one_tool, put_down, refused, row_value, said, said_asked, said_done, slot,
};
use crate::common::{KitFault, ToolGroup, bench, builtin, tool_id};

/// The relation between joints.
pub(crate) const TOOL: &str = "relation";

/// The ratio of a fresh take: one turn for one turn, one millimetre for one.
const RATIO: f64 = 1.0;

impl Chosen for RelationKind {
    const ALL: &'static [RelationKind] =
        &[RelationKind::Gear, RelationKind::RackPinion, RelationKind::Screw, RelationKind::Linear];

    fn code(self) -> &'static str {
        match self {
            RelationKind::Gear => "gear",
            RelationKind::RackPinion => "rack-pinion",
            RelationKind::Screw => "screw",
            RelationKind::Linear => "linear",
        }
    }

    fn word(self) -> MessageKey {
        qymcad_doc::relation_kind_name(self).key
    }
}

/// The slot a relation of `motion` ties on a joint of `kind` ([`free_slot`]). No such freedom gives the first, for the
/// operation to refuse in words ("This mate has no free rotation").
fn moving(kind: JointKind, motion: RelationMotion) -> JointSlot {
    free_slot(kind, motion).unwrap_or(JointSlot::First)
}

/// The relation tool.
struct Relation {
    spec: ToolSpec,
    first: SlotKey,
    second: SlotKey,
    kind: ModeKey,
    ratio: FieldKey,
    reverse: SwitchKey,
}

impl Relation {
    fn new() -> Result<Relation, KitFault> {
        let bench = bench()?;
        let first = SlotKey::new("first")?;
        let second = SlotKey::new("second")?;
        let kind = ModeKey::new("kind")?;
        let ratio = FieldKey::new("ratio")?;
        let reverse = SwitchKey::new("reverse")?;
        let screw = key_of(RelationKind::Screw)?;
        let two_joints =
            Shown::When(Condition::Not(Box::new(Condition::Mode(ModeIs { group: kind.clone(), choice: screw }))));
        let joint = |key: &SlotKey, shown| {
            slot(SlotDraft {
                key: key.clone(),
                ask: key!("j-relation-pick-in-list"),
                kinds: Vec::new(),
                rows: vec![RowKind::Joint],
                takes: ONE,
                need: Need::Required,
                shown,
            })
        };
        let spec = ToolSpec {
            id: tool_id(&bench, TOOL)?,
            head: head(key!("j-relation-made"), IconId::AssemblyRelation, "assembly/07-relations")?,
            flow: Flow::Command,
            modes: vec![ModeGroup {
                // the kind names what the relation makes: first on the bar, as released
                place: GroupPlace::First,
                key: kind.clone(),
                caption: Some(builtin(key!("j-kind"))),
                choices: choices::<RelationKind>()?,
                default: key_of(RelationKind::Gear)?,
                shown: Shown::Always,
            }],
            switches: vec![SwitchSpec {
                look: qymcad_tool::SwitchLook::Tick,
                key: reverse.clone(),
                word: builtin(key!("j-relation-reverse")),
                default: Lit::Off,
                shown: Shown::Always,
                hint: None,
            }],
            presses: Vec::new(),
            slots: vec![joint(&first, Shown::Always), joint(&second, two_joints)],
            fields: vec![FieldSpec {
                key: ratio.clone(),
                caption: builtin(key!("j-relation-ratio")),
                value: FieldValue::Op(OpField::Relation),
                default: FieldDefault::Number(RATIO),
                anchor: FieldAnchor::InBox,
                naming: Naming::Nameable(NameReach::Number),
                shown: Shown::Always,
            }],
            handles: Vec::new(),
            ends: Ends::ApplyCancel,
            after_apply: AfterApply::PutDown,
            product: assembly_and_values()?,
            reopens: vec![Reopens::Relation],
            remembers: Remember::Nothing,
            box_place: BoxPlace::ViewCorner,
            // laid in the document while in hand, the assembly solved in each frame, as the released window settled
            // the mechanism in the frame; Enter finishes the gesture, one step
            preview: PreviewKind::Gesture,
            layout: BoxLayout::default(),
        };
        Ok(Relation { spec, first, second, kind, ratio, reverse })
    }

    /// The relation reopened: what it ties into the slots, its kind into the mode, its sense into the switch; its
    /// ratio is read back by its key.
    fn reopened(&self, id: Id<RelationRec>, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let mut state = usual::reopen_from_values(&self.spec, &ReopenTarget::Relation(id), read)?;
        let Some(record) = read.doc.relation(id) else { return Ok(state) };
        if let Ok(kind) = key_of(record.kind) {
            state.modes.insert(self.kind.clone(), kind);
        }
        let joint = |joint| SlotFill::of(vec![row_value(AnyId::Joint(joint))]);
        state.slots.insert(self.first.clone(), joint(record.first.joint));
        state.slots.insert(self.second.clone(), joint(record.second.joint));
        let reversed = if record.sense == RelationSense::Reversed { Lit::On } else { Lit::Off };
        state.switches.insert(self.reverse.clone(), reversed);
        Ok(state)
    }

    /// The kind the mode is set to.
    fn chosen(&self, inputs: usual::Inputs<'_>) -> RelationKind {
        chosen(inputs.choice(&self.kind), RelationKind::Gear)
    }

    /// The joint a slot holds.
    fn joint(inputs: usual::Inputs<'_>, slot: &SlotKey) -> Result<Id<JointRec>, Wanted> {
        inputs.items(slot).first().and_then(joint_of).ok_or_else(|| Wanted::Slot(slot.clone()))
    }
}

impl Recipe for Relation {
    fn cancelled(&self, _state: &ToolState) -> Option<Key> {
        Some(key!("j-relation-off"))
    }

    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// A joint taken and clicked again is let go; a joint with no freedom of the motion its pick ties ([`free_slot`]) is
    /// refused at the click: the turn of the first and the second of a gear, the turn then the travel of a rack and
    /// pinion, the travel of both of a linear one, the turn and the travel of the one joint of a screw.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        for slot in [&self.first, &self.second] {
            if let Some(off) = usual::let_go_again(&self.spec, state, pick, slot) {
                return off;
            }
        }
        let answer = usual::fill_by_wants(&self.spec, state, pick);
        let HitAnswer::Fill(put) = &answer else { return answer };
        let Some(joint) = joint_of(&put.value).and_then(|joint| read.doc.joint(joint)) else { return answer };
        let kind = chosen(state.choice(&self.kind), RelationKind::Gear);
        let motions = kind.motions();
        let wanted = match (kind, put.slot == self.first) {
            (RelationKind::Screw, _) => vec![motions.first, motions.second],
            (_, true) => vec![motions.first],
            (_, false) => vec![motions.second],
        };
        match wanted.into_iter().find(|motion| free_slot(joint.kind, *motion).is_none()) {
            Some(RelationMotion::Turn) => HitAnswer::Refuse(refused(key!("j-relation-need-turn"))),
            Some(RelationMotion::Travel) => HitAnswer::Refuse(refused(key!("j-relation-need-travel"))),
            None => answer,
        }
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        no_press()
    }

    /// A new relation says once on the status line what to click while nothing is picked, then how many of the joints
    /// its kind needs it holds, and that it is made once it is applied, in the released words; the bar counts them.
    /// The faces both ends of every joint it holds stand on are lit in the view, as the released relation lit the
    /// anchors of the mates it had taken.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let mut derived = said_done(nothing_derived(), state, &Done::Relation);
        for joint in state.values(&self.first).iter().chain(state.values(&self.second)).filter_map(joint_of) {
            let Some(joint) = read.doc.joint(joint) else { continue };
            derived.inputs.items.extend(joint_anchors(joint, read));
        }
        let (slots, need) = match chosen(state.choice(&self.kind), RelationKind::Gear).joints() {
            RelationJoints::One => (vec![&self.first], 1),
            RelationJoints::Two => (vec![&self.first, &self.second], 2),
        };
        let held = slots.into_iter().filter(|slot| !state.values(slot).is_empty()).count();
        let asked = match u32::try_from(held) {
            Ok(0) | Err(_) => Asked::Relation,
            Ok(held) => Asked::RelationPicks { held, need },
        };
        // the bar counts the joints held against those the kind needs, as the released bar did ("Mates picked: n of
        // need"): by the slot of the first joint, its ask while it is empty, its readout once it holds one
        let picked = Phrase::new(key!("j-relation-picked"))
            .with("n", qymcad_phrase::Arg::count(held))
            .with("need", qymcad_phrase::Arg::count(need));
        let count = usual::slot_words(state, &self.first, picked);
        // the number reads as a travel per turn for a rack and a screw, as the released bar captioned it
        let kind = chosen(state.choice(&self.kind), RelationKind::Gear);
        let caption = match kind.ratio_meaning() {
            RatioMeaning::PerTurn => Some(OptionWords {
                of: OptionOf::Field(self.ratio.clone()),
                word: Phrase::new(key!("j-relation-per-turn")),
                hint: None,
            }),
            RatioMeaning::Plain => None,
        };
        let words = count.into_iter().chain(caption).collect();
        said_asked(Derived { words, ..derived }, state, Some(asked))
    }

    /// The freedoms the kind ties: of the first and the second joint, or the turn and the travel of the one joint of
    /// a screw; the ratio as typed; reversed when the switch is on. A relation reopened is changed by what it ties, how
    /// and which way, and its ratio set, in one step.
    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<Product, Wanted> {
        let kind = self.chosen(inputs);
        let first = Relation::joint(inputs, &self.first)?;
        let second = if kind == RelationKind::Screw { first } else { Relation::joint(inputs, &self.second)? };
        let kind_of = |joint: Id<JointRec>| read.doc.joint(joint).map_or(JointKind::Rigid, |j| j.kind);
        let motions = kind.motions();
        let ratio = inputs.input(&self.ratio).cloned().ok_or_else(|| Wanted::Field(self.ratio.clone()))?;
        let sense = match inputs.lit(&self.reverse) {
            Lit::On => RelationSense::Reversed,
            Lit::Off => RelationSense::Same,
        };
        let first = RelationSlot { joint: first, slot: moving(kind_of(first), motions.first) };
        let second = RelationSlot { joint: second, slot: moving(kind_of(second), motions.second) };
        let request = match inputs.editing() {
            Editing::Relation(relation) => match read.doc.relation(relation) {
                Some(record) => self.changed(inputs, record, &Tied { kind, first, second, sense }, read),
                None => return Err(Wanted::Slot(self.first.clone())),
            },
            Editing::New
            | Editing::Node(_)
            | Editing::Joint(_)
            | Editing::SketchItem(_)
            | Editing::CompPattern(_)
            | Editing::Connector(_)
            | Editing::Param(_)
            | Editing::Mate(_)
            | Editing::AddOn(_) => OpRequest::Assembly(AssemblyOp::AddRelation(NewRelation {
                kind,
                first,
                second,
                ratio: ratio.clone(),
                sense,
            })),
        };
        Ok(Product::Operation(Box::new(request)))
    }

    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        match *target {
            ReopenTarget::Relation(id) => self.reopened(id, read),
            ReopenTarget::Node(_)
            | ReopenTarget::Joint(_)
            | ReopenTarget::SketchItem(_)
            | ReopenTarget::CompPattern(_)
            | ReopenTarget::Connector(_)
            | ReopenTarget::Mate(_)
            | ReopenTarget::AddOn(_) => usual::reopen_from_values(&self.spec, target, read),
        }
    }

    fn after(&self, _state: &ToolState, _made: &Made, _read: &ToolRead<'_>) -> After {
        put_down()
    }

    fn frame(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for Relation {
    /// ANOTHER KIND CHOSEN LETS THE JOINTS PICKED GO: they were of the sort of freedom the kind before tied, and kept
    /// they would tie the wrong ones; the kind in force chosen again keeps them, and the ratio typed stays, as the
    /// released relation set its kind (`RelationPick::set`). The frame tells only a choice that changes the kind.
    fn chose(&self, state: &ToolState, mode: &ModeIs, _read: &ToolRead<'_>) -> Option<ToolState> {
        (mode.group == self.kind).then(|| ToolState { slots: BTreeMap::new(), ..state.clone() })
    }

    /// The joints are picked in the list: a click in the view, on nothing or on a part, is told so, as the released
    /// relation said (`j-relation-pick-in-list`), not refused as a pick the tool does not take.
    fn missed(&self, _state: &ToolState) -> Option<Refusal> {
        Some(Refusal::informed(Phrase::new(key!("j-relation-pick-in-list")), RefusalPlace::Whole))
    }
}

/// What a relation ties, how and which way, as the bar holds it.
struct Tied {
    /// What it ties.
    kind: RelationKind,
    /// The first freedom.
    first: RelationSlot,
    /// The second freedom.
    second: RelationSlot,
    /// Which way the second runs.
    sense: RelationSense,
}

impl Relation {
    /// The change of a reopened relation: what it ties, how and which way, when the bar differs from it, then its
    /// ratio where the field differs; nothing changed reads as its ratio written as it stands, a step that leaves it as
    /// it is (a change of what it ties would take its phase again from where the mechanism stands).
    fn changed(&self, inputs: usual::Inputs<'_>, record: &RelationRec, tied: &Tied, read: &ToolRead<'_>) -> OpRequest {
        let change = ChangeRelation {
            relation: record.id,
            kind: tied.kind,
            first: tied.first,
            second: tied.second,
            sense: tied.sense,
        };
        let same = record.kind == tied.kind
            && record.first == tied.first
            && record.second == tied.second
            && record.sense == tied.sense;
        let mut steps = Steps::default();
        if !same {
            steps.push(Some(self.kind.code()), OpRequest::Assembly(AssemblyOp::ChangeRelation(change)));
        }
        let key = ValueKey::Relation(record.id);
        steps.set(Typed {
            at: self.ratio.code(),
            key: key.clone(),
            stored: Some(&record.ratio),
            input: inputs.input(&self.ratio),
        });
        if !name_kept(read, &key, inputs, &self.ratio) {
            steps.name(self.ratio.code(), NamedValue::Stored(key.clone()), inputs, &self.ratio);
        }
        let kept = || OpRequest::Value(ValueOp::SetValue(SetValue { key, input: record.ratio.input().clone() }));
        steps.request().unwrap_or_else(kept)
    }
}

/// The row of the first hinge of the fixtures in the list of joints: its name, the kind and parts weak beside it.
const FIRST_HINGE: &str = "Revolute 1";
/// The row of the second hinge of `two-hinges-in-assembly`.
const SECOND_HINGE: &str = "Revolute 2";
/// The row of the slider of `hinge-and-slider-in-assembly`: the joints of every kind are counted as one, so the slider
/// made after the hinge is the second.
const SLIDER: &str = "Slider 2";

/// The contract of the relation: the two revolute joints of the fixture picked from the list, geared one to one, make
/// one relation; the kinds that tie a travel refuse a hinge at its click, the hinges having no travel; on the fixture
/// of a hinge and a slider the gear, the kind of a fresh take, refuses the slider at its click, the slider having no
/// turn.
fn built() -> Result<Built, KitFault> {
    let tool = Relation::new()?;
    // the rows of the list of joints, each named by its joint, its kind and its parts
    let first = || Aim::Named(FIRST_HINGE.to_owned());
    let second = Aim::Named(SECOND_HINGE.to_owned());
    let records = Records { mates: Some(0), connectors: None, relations: Some(1) };
    let made = counted(&Counts { parts: 3, grounded: 1, joints: 2, assemblies: 0 }, records);
    let contract = contract(Basis {
        tool: tool.spec.id.clone(),
        fixture: "two-hinges-in-assembly",
        picks: vec![first(), second],
        wrong: Vec::new(),
        typical: vec![FieldCase { field: tool.ratio.clone(), typical: 2.0, outcome: made.clone() }],
        reopened: vec![FieldCase { field: tool.ratio.clone(), typical: 3.0, outcome: made.clone() }],
        switches: vec![SwitchCase {
            mode: None,
            switch: SwitchIs { key: tool.reverse.clone(), is: Lit::On },
            outcome: ModeOutcome::Builds(made.clone()),
        }],
        // the list of mates widens the panel to hold the row of the relation made, as released
        skips: vec![
            Skip { point: ContractPoint::BarStays, why: SkipWhy::ListWidensPanel },
            Skip { point: ContractPoint::WrongPicks, why: SkipWhy::ToldNotRefused },
        ],
        // every kind that moves a travel is refused on two hinges, which have none
        modes: [RelationKind::Linear, RelationKind::RackPinion, RelationKind::Screw]
            .into_iter()
            .map(|kind| {
                Ok(ModeCase {
                    mode: ModeIs { group: tool.kind.clone(), choice: key_of(kind)? },
                    outcome: ModeOutcome::Refuses(said(key!("j-relation-need-travel"))),
                })
            })
            .collect::<Result<_, KitFault>>()?,
        result: made,
        node: None,
        undo: Some(key!("j-relation-made")),
        fixtures: vec![FixtureCase {
            fixture: fixture("hinge-and-slider-in-assembly")?,
            picks: vec![first(), Aim::Named(SLIDER.to_owned())],
            outcome: ModeOutcome::Refuses(said(key!("j-relation-need-turn"))),
            mode: None,
            setup: qymcad_tool::FixtureSetup::default(),
        }],
        sequences: Vec::new(),
        follows: Follows::default(),
    })?;
    Ok(Built { tool: Held::tool(tool), contract })
}

/// The tools of the group and their contracts.
pub(crate) fn group() -> ToolGroup {
    one_tool(built())
}
