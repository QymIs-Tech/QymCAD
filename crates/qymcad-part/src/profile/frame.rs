//! What every profile tool is built from: the one [`Tool`] wrapper over the hooks a tool writes itself, the builders
//! of its slots, fields and modes, the refusals it says, and the pieces its contract is written with. The one job
//! owned here: the parts of a profile tool that are the same for all of them stand in one place, so a tool file holds
//! only what makes it that tool.

use qymcad_doc::{Combine, Refusal, Target};
use qymcad_math::{Point2, Point3};
use qymcad_phrase::{Key, key};
use qymcad_pick::WantKind;
use qymcad_tool::{
    After, Back, BoxKeyboard, ChoiceKey, Derived, Draft, FieldAnchor, FieldDefault, FieldKey, FieldSpec, FieldValue,
    Follow, HitAnswer, Made, ModeCase, ModeChoice, ModeGroup, ModeIs, ModeKey, ModeOutcome, NameReach, Naming, OpField,
    Outcome, Pick, PressAnswer, PressKey, RefusalKind, ReopenTarget, Reset, Shown, SlotKey, SlotSpec, Tool, ToolRead,
    ToolSpec, ToolStart, ToolState, usual,
};

use super::{COMBINE, CUT};
pub(super) use crate::common::{
    BLOCK, BUDGET, Corners, NOWHERE, Size, SlotWords, body, choice, command_spec, fixture, mode_is, modes, refused,
};
use crate::common::{PartFault, builtin, captioned};
use qymcad_tool::FrameHooks;

/// The hooks a profile tool writes itself; the rest of its [`Tool`] is the same for every profile tool ([`Framed`]).
pub(super) trait Hooks: Send + Sync {
    /// The state the tool is taken with.
    ///
    /// # Errors
    ///
    /// Why the tool cannot be taken.
    fn start(&self, spec: &ToolSpec, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal>;

    /// What the tool does with a pick.
    fn hit(&self, spec: &ToolSpec, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer;

    /// The request the tool would apply now, or what it waits for.
    fn request(&self, spec: &ToolSpec, state: &ToolState, read: &ToolRead<'_>) -> Draft;

    /// The state the tool is reopened with on a record it made.
    ///
    /// # Errors
    ///
    /// Why the record cannot be reopened.
    fn reopen(&self, spec: &ToolSpec, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal>;

    /// What a one-shot button of the bar does; a tool with no button passes.
    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    /// What the tool works out for drawing (its handles, the view it borrows, its words); nothing for a tool that
    /// draws only its inputs.
    fn derive(&self, _state: &ToolState, _read: &ToolRead<'_>) -> Derived {
        Derived::default()
    }

    /// The hooks the frame asks with an answer by default ([`FrameHooks`]); `None`, as most tools answer: every
    /// default.
    fn frame(&self) -> Option<&dyn FrameHooks> {
        None
    }

    /// What follows the pointer; nothing for a tool that draws only its inputs.
    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }
}

/// A profile tool: its spec and its own hooks. No profile tool has a rubber band or a chain: those hooks answer the
/// same for all of them here.
pub(super) struct Framed<H: Hooks> {
    /// The spec.
    pub(super) spec: ToolSpec,
    /// The hooks the tool writes itself.
    pub(super) hooks: H,
}

impl<H: Hooks> Framed<H> {
    /// The tool about its own hooks, with the spec `spec` builds from them.
    ///
    /// # Errors
    ///
    /// The fault of the spec.
    pub(super) fn keyed(hooks: H, spec: fn(&H) -> Result<ToolSpec, PartFault>) -> Result<Framed<H>, PartFault> {
        Ok(Framed { spec: spec(&hooks)?, hooks })
    }
}

impl<H: Hooks> Tool for Framed<H> {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    // a command of the Part opens with the keyboard in its first field, once
    fn keyboard_at_box(&self) -> BoxKeyboard {
        BoxKeyboard::FirstFieldOnce
    }

    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        self.hooks.start(&self.spec, start, read)
    }

    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        self.hooks.hit(&self.spec, state, pick, read)
    }

    fn pressed(&self, state: &ToolState, press: &PressKey, read: &ToolRead<'_>) -> PressAnswer {
        self.hooks.pressed(state, press, read)
    }

    fn pointer(&self, state: &ToolState, at: &Pick, read: &ToolRead<'_>) -> Follow {
        self.hooks.pointer(state, at, read)
    }

    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        crate::common::command_words(&self.spec, state, self.hooks.derive(state, read))
    }

    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        self.hooks.request(&self.spec, state, read)
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        self.hooks.reopen(&self.spec, target, read)
    }

    fn hooks(&self) -> Option<&dyn FrameHooks> {
        self.hooks.frame()
    }
}

/// A slot of a profile tool: the Part's one slot ([`crate::common::slot`]) with no reset offered - the sketch, the
/// face, the axis of a profile are picked again by a click, never emptied by a button. A tool changes what differs
/// with the struct update syntax.
pub(super) fn slot(key: SlotKey, words: SlotWords, kinds: Vec<WantKind>) -> SlotSpec {
    SlotSpec { reset: Reset::Never, ..crate::common::slot(key, words, kinds) }
}

/// A field of a number the operation stores, in the box, nameable, always shown, starting at `default`.
pub(super) fn field(key: FieldKey, caption: Key, value: OpField, default: f64) -> FieldSpec {
    FieldSpec {
        key,
        caption: builtin(caption),
        value: FieldValue::Op(value),
        default: FieldDefault::Number(default),
        anchor: FieldAnchor::InBox,
        naming: Naming::Nameable(NameReach::Number),
        shown: Shown::Always,
    }
}

/// A box of `width` x `depth` standing on the base plane XY from its origin corner, from `z0` up to `z1`: the block
/// of the fixtures (40 x 30 from the origin) and what an extrusion of its rectangle makes.
pub(super) fn slab(plan: Plan, rise: Rise) -> Outcome {
    slab_at(plan, rise, Point2::ORIGIN)
}

/// The slab of [`slab`] with its least corner on the table at `corner`: the block moved with its sketch.
pub(super) fn slab_at(plan: Plan, rise: Rise, corner: Point2) -> Outcome {
    let height = rise.top - rise.bottom;
    body(
        Size { volume: plan.width * plan.depth * height, faces: 6, edges: 12 },
        Corners {
            low: Point3 { x: corner.x, y: corner.y, z: rise.bottom },
            high: Point3 { x: corner.x + plan.width, y: corner.y + plan.depth, z: rise.top },
        },
    )
}

/// The plan of a slab: its sides along X and Y.
#[derive(Clone, Copy, Debug)]
pub(super) struct Plan {
    /// Along X.
    pub(super) width: f64,
    /// Along Y.
    pub(super) depth: f64,
}

/// How high a slab stands: from its bottom to its top, along Z.
#[derive(Clone, Copy, Debug)]
pub(super) struct Rise {
    /// The bottom.
    pub(super) bottom: f64,
    /// The top.
    pub(super) top: f64,
}

/// The rectangle of the fixtures ([`BLOCK`] seen from above).
pub(super) const RECTANGLE: Plan = Plan { width: BLOCK.width, depth: BLOCK.depth };

/// The rectangle of the fixtures with its first side dimensioned to [`crate::common::WIDER`]: what a change upstream
/// makes of it.
pub(super) const WIDER: Plan = Plan { width: crate::common::WIDER, depth: BLOCK.depth };

/// The block of the fixtures: the rectangle extruded up by the block's height.
pub(super) fn block() -> Outcome {
    slab(RECTANGLE, Rise { bottom: 0.0, top: BLOCK.height })
}

/// The mode group of how a shape made from a sketch meets the body of its part: added to it, cut out of it,
/// intersected with it. The extrusion, the revolution and the sweep hold it alike, the loft with a surface beside it;
/// the Cut command presets its cut ([`CUT`]).
#[derive(Clone, Debug)]
pub(super) struct Combines {
    /// The group.
    pub(super) group: ModeKey,
    /// Added to the body.
    pub(super) add: ChoiceKey,
    /// Cut out of it.
    pub(super) cut: ChoiceKey,
    /// Intersected with it.
    pub(super) intersect: ChoiceKey,
}

impl Combines {
    /// The keys of the group and its choices.
    pub(super) fn new() -> Result<Combines, PartFault> {
        Ok(Combines {
            group: ModeKey::new(COMBINE)?,
            add: ChoiceKey::new("add")?,
            cut: ChoiceKey::new(CUT)?,
            intersect: ChoiceKey::new("intersect")?,
        })
    }

    /// The three choices, in the order of the bar.
    pub(super) fn choices(&self) -> Vec<ModeChoice> {
        vec![
            choice(&self.add, builtin(key!("cmd-add"))),
            choice(&self.cut, builtin(key!("cmd-cut"))),
            choice(&self.intersect, builtin(key!("cmd-intersect"))),
        ]
    }

    /// The group as the bar shows it, starting on adding.
    pub(super) fn modes(&self) -> ModeGroup {
        captioned(key!("cmd-operation"), modes(&self.group, &self.add, self.choices()))
    }

    /// How the shape meets the body of the part, as a choice of the group says; adding for any other.
    pub(super) fn combine(&self, choice: Option<&ChoiceKey>) -> Combine {
        match choice {
            Some(c) if *c == self.cut => Combine::Cut(Target::PartBody),
            Some(c) if *c == self.intersect => Combine::Intersect(Target::PartBody),
            Some(_) | None => Combine::Add(Target::PartBody),
        }
    }

    /// The choice a combine stored by a node is: a new body is an addition.
    pub(super) fn choice(&self, combine: Combine) -> &ChoiceKey {
        match combine {
            Combine::Cut(_) => &self.cut,
            Combine::Intersect(_) => &self.intersect,
            Combine::NewBody | Combine::Add(_) => &self.add,
        }
    }

    /// The cases of the group in a part with no body: adding builds `added`, a cut and an intersection have nothing
    /// to work on and are refused (`cmd-cut-needs-body`).
    pub(super) fn cases(&self, added: &Outcome) -> Vec<ModeCase> {
        let no_body = || ModeOutcome::Refuses(RefusalKind::Said(builtin(key!("cmd-cut-needs-body"))));
        let mode = |choice: &ChoiceKey| ModeIs { group: self.group.clone(), choice: choice.clone() };
        vec![
            ModeCase { mode: mode(&self.add), outcome: ModeOutcome::Builds(added.clone()) },
            ModeCase { mode: mode(&self.cut), outcome: no_body() },
            ModeCase { mode: mode(&self.intersect), outcome: no_body() },
        ]
    }
}
