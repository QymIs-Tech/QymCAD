//! The boolean of two bodies: body A (the base, of the part worked in, taken from the selection) and body B (the tool,
//! clicked with the tool in hand - of the part, or of another part seen while the person designs in context), cut,
//! united or intersected; the kind is a mode of the bar and is switched on reopen as well. Both bodies of the part are
//! used up by the node; a tool of another part stays in it, read where it stands. The one job owned here: the boolean
//! tool, its spec, hooks and contract.

use std::sync::Arc;

use qymcad_doc::{BodyBooleanFeature, BodyOp, FeatureCode, FeatureKind, Refusal};
use qymcad_math::Point3;
use qymcad_phrase::key;
use qymcad_tool::GroupPlace;
use qymcad_tool::{
    After, AfterApply, Aim, Back, BodiesOutcome, BoxKeyboard, ChoiceKey, Derived, Draft, EditingKind, Follow,
    HitAnswer, Made, ModeCase, ModeChoice, ModeGroup, ModeIs, ModeKey, ModeOutcome, OpKind, Outcome, Pick, PressAnswer,
    PressKey, ProductKind, ReopenTarget, Reopens, Shown, SlotFill, SlotKey, SlotValue, Tool, ToolContract, ToolRead,
    ToolSpec, ToolStart, ToolState, Upstream, UpstreamChange, Wanted, usual,
};

use super::{
    BOOLEAN, BUDGET, Built, Fixture, block, body_slot, body_value, command_spec, empty_click, from_origin, id,
    start_with_body,
};
use crate::common::BLOCK;
use crate::common::{PartFault, builtin, sketch_on};

/// The keys of the boolean's spec.
#[derive(Clone, Debug)]
struct Keys {
    /// Body A, the base.
    base: SlotKey,
    /// Body B, the tool.
    tool: SlotKey,
    /// The kind of the boolean.
    op: ModeKey,
    /// A minus B.
    cut: ChoiceKey,
    /// A and B united.
    union: ChoiceKey,
    /// What A and B have in common.
    intersect: ChoiceKey,
}

impl Keys {
    fn new() -> Result<Keys, PartFault> {
        Ok(Keys {
            base: SlotKey::new("base")?,
            tool: SlotKey::new("tool")?,
            op: ModeKey::new("op")?,
            cut: ChoiceKey::new("cut")?,
            union: ChoiceKey::new("union")?,
            intersect: ChoiceKey::new("intersect")?,
        })
    }

    /// The choice of a kind of boolean.
    fn choice(&self, op: BodyOp) -> ChoiceKey {
        match op {
            BodyOp::Cut => self.cut.clone(),
            BodyOp::Union => self.union.clone(),
            BodyOp::Intersect => self.intersect.clone(),
        }
    }

    /// The kind of boolean of a choice; the cut for any other.
    fn op(&self, choice: Option<&ChoiceKey>) -> BodyOp {
        if choice == Some(&self.union) {
            BodyOp::Union
        } else if choice == Some(&self.intersect) {
            BodyOp::Intersect
        } else {
            BodyOp::Cut
        }
    }
}

/// The boolean tool.
struct BooleanTool {
    spec: ToolSpec,
    keys: Keys,
}

impl BooleanTool {
    fn new() -> Result<BooleanTool, PartFault> {
        let keys = Keys::new()?;
        let mut spec = command_spec(
            id(BOOLEAN)?,
            crate::commands::head_of(BOOLEAN)?,
            ProductKind::Operation(OpKind::Feature(FeatureCode::BodyBoolean)),
        );
        // the body a boolean made is selected after it
        spec.after_apply = AfterApply::PutDown;
        spec.modes = vec![ModeGroup {
            place: GroupPlace::Row,
            key: keys.op.clone(),
            caption: Some(builtin(key!("f-operation"))),
            choices: vec![
                ModeChoice { key: keys.cut.clone(), word: builtin(key!("f-cut-ab")), icon: None, hint: None },
                ModeChoice { key: keys.union.clone(), word: builtin(key!("f-union")), icon: None, hint: None },
                ModeChoice { key: keys.intersect.clone(), word: builtin(key!("f-intersect")), icon: None, hint: None },
            ],
            default: keys.cut.clone(),
            shown: Shown::Always,
        }];
        // the tool may be a body of another part seen in context ([`crate::common::foreign_pick`]); the base is
        // a body of the part worked in
        let mut tool = body_slot(keys.tool.clone(), key!("tb-bool-pick-b"));
        tool.wants.scope = qymcad_pick::PickScope::AnyVisible;
        spec.slots = vec![body_slot(keys.base.clone(), key!("tb-pick-body-a-first")), tool];
        spec.reopens = vec![Reopens::Node(FeatureCode::BodyBoolean)];
        Ok(BooleanTool { spec, keys })
    }
}

impl Tool for BooleanTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    // a command of the Part opens with the keyboard in its first field, once
    fn keyboard_at_box(&self) -> BoxKeyboard {
        BoxKeyboard::FirstFieldOnce
    }

    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        start_with_body(&self.spec, start, read)
    }

    /// A body of another part clicked as the tool is taken while the person designs in context, refused in words
    /// outside it.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        // only the tool reaches past the part worked in: the base is a body of its own
        let answer = usual::fill_by_wants(&self.spec, state, pick);
        crate::common::foreign_refused(&answer, read, crate::common::Foreign::Body).unwrap_or(answer)
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    /// Put down by Esc or Cancel it says the boolean is cancelled while it was being made, "Cancelled" while one was
    /// edited, as the released bar said (`in-bool-cancelled`, `msg-cancelled`).
    /// The bodies taken named on the bar, each in its own place ("A = name", "B = name"), as the released bar named
    /// them.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let made = (state.editing.kind() == EditingKind::New).then(|| qymcad_notice::Notice {
            tone: qymcad_phrase::Tone::Info,
            phrase: qymcad_phrase::Phrase::new(key!("in-bool-cancelled")),
        });
        let a = super::body_readout(read, state, &self.keys.base, key!("bool-body-a"));
        let b = super::body_readout(read, state, &self.keys.tool, key!("bool-body-b"));
        let words = a.into_iter().chain(b).collect();
        crate::common::command_words(self.spec(), state, Derived { said_cancelled: made, words, ..Derived::default() })
    }

    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let inputs = match usual::inputs(&self.spec, state) {
            Ok(inputs) => inputs,
            Err(wanted) => return Draft::Waiting(wanted),
        };
        let body = |slot: &SlotKey| inputs.items(slot).first().and_then(SlotValue::body);
        let Some(base) = body(&self.keys.base) else {
            return Draft::Waiting(Wanted::Slot(self.keys.base.clone()));
        };
        let Some(tool) = body(&self.keys.tool) else {
            return Draft::Waiting(Wanted::Slot(self.keys.tool.clone()));
        };
        let op = self.keys.op(inputs.choice(&self.keys.op));
        let kind = FeatureKind::BodyBoolean(BodyBooleanFeature { base, tool, op, met: qymcad_doc::ToolMet::InPart });
        crate::common::node_draft(inputs, read, kind)
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let mut state = usual::reopen_from_values(&self.spec, target, read)?;
        if let ReopenTarget::Node(node) = target
            && let Some(node) = read.doc.node(*node)
            && let FeatureKind::BodyBoolean(boolean) = &node.kind
        {
            state.slots.insert(self.keys.base.clone(), SlotFill::of(vec![body_value(boolean.base)]));
            state.slots.insert(self.keys.tool.clone(), SlotFill::of(vec![body_value(boolean.tool)]));
            state.modes.insert(self.keys.op.clone(), self.keys.choice(boolean.op));
        }
        Ok(state)
    }
}

/// One body of the part as the contract measures it: its volume, which is also the largest.
fn one_body(volume: f64) -> Outcome {
    Outcome::Bodies(BodiesOutcome { count: 1, volume, largest: volume })
}

/// The contract: body A, the upper half of the split block, picked before; body B, the lower half grown by a boss
/// reaching 1000 mm^3 into A, clicked. A minus B is A with the boss's pocket, 5000 mm^3; united they are the whole
/// block again, its faces merged across the seam; their common part is the 1000 mm^3 where the boss runs into A. A
/// first dimension of the sketch 50 in place of 40 makes A 7500 mm^3, 6500 with the pocket.
fn contract(spec: &ToolSpec, keys: &Keys) -> Result<ToolContract, PartFault> {
    let mode = |choice: ChoiceKey, outcome: Outcome| ModeCase {
        mode: ModeIs { group: keys.op.clone(), choice },
        outcome: ModeOutcome::Builds(outcome),
    };
    let whole = block(12000.0, from_origin(Point3 { x: 40.0, y: 30.0, z: 10.0 }));
    Ok(ToolContract {
        taken: qymcad_tool::TakenBy::Command,
        fixtures: Vec::new(),
        items: Vec::new(),
        sequences: Vec::new(),
        reopened: Vec::new(),
        switches: Vec::new(),
        tool: spec.id.clone(),
        fixture: Fixture::PiecesUpperPicked.of()?,
        picks: vec![Aim::Face(Point3 { x: 20.0, y: 0.0, z: 2.5 })],
        wrong: vec![empty_click()],
        typical: Vec::new(),
        words: Vec::new(),
        modes: vec![
            mode(keys.cut.clone(), one_body(5000.0)),
            mode(keys.union.clone(), whole),
            mode(keys.intersect.clone(), one_body(1000.0)),
        ],
        result: one_body(5000.0),
        node: Some(FeatureCode::BodyBoolean),
        undo: Some(builtin(key!("f-operation"))),
        undo_steps: 1,
        kernel_refusal: None,
        upstream: Some(Upstream { change: UpstreamChange::SketchDimension { to: 50.0 }, outcome: one_body(6500.0) }),
        dependency: Some(sketch_on(BLOCK.top())?.making(one_body(5000.0))),
        contexts: Vec::new(),
        curves: Vec::new(),
        budget: BUDGET,
        skips: Vec::new(),
    })
}

/// The boolean tool and its contract.
pub(super) fn built() -> Result<Built, PartFault> {
    let tool = BooleanTool::new()?;
    let contract = contract(&tool.spec, &tool.keys)?;
    Ok(Built { tool: Arc::new(tool), contract })
}
