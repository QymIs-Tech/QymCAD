//! Grounding: a click on a part fixes it, a click on a fixed part frees it; the tool stays in hand for the next click,
//! its bar naming every component the clicks have grounded; no node. The one job owned here: the ground tool, its
//! spec, hooks and contract.

use qymcad_doc::{AnyId, ComponentRec, DocView, Grounding, Id, Refusal};
use qymcad_ops::{AssemblyOp, OpRequest, SetGrounding};
use qymcad_phrase::{Arg, Key, Phrase, key};
use qymcad_pick::WantKind;
use qymcad_tool::{
    After, AfterApply, Aim, BoxLayout, BoxPlace, Derived, Ends, Flow, HitAnswer, Made, Need, OpKind, Pick, PressAnswer,
    PressKey, PreviewKind, Product, ProductKind, Remember, ReopenTarget, RowKind, Shown, SlotKey, ToolRead, ToolSpec,
    ToolState, Wanted, usual,
};

use qymcad_tool::FrameHooks;

use super::kit::{
    Basis, Built, Counts, Done, FIRST_TOP, Follows, Held, ONE, Recipe, SECOND_TOP, SlotDraft, contract, elsewhere,
    level_of, missed_said, no_press, nothing_derived, one_tool, parts, put_down, refused, slot,
};
use crate::common::{KitFault, ToolGroup, bench, grounded_names, tool_id};
use qymcad_notice::Notice;

/// The grounding of a part.
pub(crate) const TOOL: &str = "ground";

/// A component's grounding turned over: the change and the words it says, "Part 2: grounded (click again to release
/// it)" or "Part 2: released".
pub struct GroundingTurned {
    /// The change.
    pub request: OpRequest,
    /// What it says once applied.
    pub said: Notice,
}

/// THE GROUNDING OF A COMPONENT TURNED OVER - fixed when free, freed when fixed - with its words: the one door of the
/// ground tool, of the list of grounding of the panel and of the tick of the card of a component, so a part fixed by
/// any of them is fixed and said alike. `None` for a component the document does not hold.
#[must_use]
pub fn grounding_turned(doc: DocView<'_>, component: Id<ComponentRec>) -> Option<GroundingTurned> {
    let record = doc.component(component)?;
    let part = qymcad_doc::display_name_arg(&doc, AnyId::Component(component));
    let said = match record.grounding {
        Grounding::Free => Done::Grounded { part },
        Grounding::Grounded => Done::Freed { part },
    };
    let grounding = match record.grounding {
        Grounding::Free => Grounding::Grounded,
        Grounding::Grounded => Grounding::Free,
    };
    let request = OpRequest::Assembly(AssemblyOp::Ground(SetGrounding { component, grounding }));
    Some(GroundingTurned { request, said: Notice::of(&said) })
}

/// The ground tool.
struct Ground {
    spec: ToolSpec,
    part: SlotKey,
}

impl Ground {
    fn new() -> Result<Ground, KitFault> {
        let bench = bench()?;
        let part = SlotKey::new("part")?;
        let spec = ToolSpec {
            id: tool_id(&bench, TOOL)?,
            head: crate::commands::head_of(TOOL)?,
            flow: Flow::Action,
            modes: Vec::new(),
            switches: Vec::new(),
            presses: Vec::new(),
            slots: vec![slot(SlotDraft {
                key: part.clone(),
                // the released bar's ask
                ask: key!("j-ground-click"),
                kinds: vec![WantKind::Body],
                rows: vec![RowKind::Component],
                takes: ONE,
                need: Need::Required,
                shown: Shown::Always,
            })],
            fields: Vec::new(),
            handles: Vec::new(),
            ends: Ends::Close,
            after_apply: AfterApply::Fresh,
            product: ProductKind::Operation(OpKind::Assembly),
            reopens: Vec::new(),
            remembers: Remember::Nothing,
            box_place: BoxPlace::ByPicks,
            preview: PreviewKind::InputsOnly,
            layout: BoxLayout::default(),
        };
        Ok(Ground { spec, part })
    }
}

impl Recipe for Ground {
    fn cancelled(&self, _state: &ToolState) -> Option<Key> {
        Some(key!("j-ground-off"))
    }

    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn hit(&self, state: &ToolState, pick: &Pick, _read: &ToolRead<'_>) -> HitAnswer {
        usual::fill_by_wants(&self.spec, state, pick)
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        no_press()
    }

    /// The components of the document standing grounded, by name, so what the clicks have grounded is read on the
    /// bar and not only in the tree; nothing while none is.
    /// The part clicked says, once the click is applied, whether it was grounded or let go, by its name, as the
    /// released click said (`joint_pick_ground_click`).
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let grounded = grounded_names(read.doc);
        // the components grounded are read on the bar, as the released bar listed them beside its ask
        let listed =
            (!grounded.is_empty()).then(|| Phrase::new(key!("j-grounded-list")).with("names", Arg::names(grounded)));
        let derived = Derived { bar_says: listed.into_iter().collect(), ..nothing_derived() };
        let clicked = state.values(&self.part).first().and_then(|value| level_of(value, read));
        let Some(turned) = clicked.and_then(|component| grounding_turned(read.doc, component)) else { return derived };
        Derived { said_done: Some(turned.said), ..derived }
    }

    /// The component of the assembly worked in the click stands on, fixed when it is free and freed when it is fixed.
    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<Product, Wanted> {
        let wanted = || Wanted::Slot(self.part.clone());
        let component = inputs.items(&self.part).first().and_then(|v| level_of(v, read)).ok_or_else(wanted)?;
        let turned = grounding_turned(read.doc, component).ok_or_else(wanted)?;
        Ok(Product::Operation(Box::new(turned.request)))
    }

    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        usual::reopen_from_values(&self.spec, target, read)
    }

    fn after(&self, _state: &ToolState, _made: &Made, _read: &ToolRead<'_>) -> After {
        put_down()
    }

    fn frame(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for Ground {
    /// A click on nothing is refused "Missed - click a part to ground it (Esc leaves)", as the released grounding said.
    fn missed(&self, _state: &ToolState) -> Option<Refusal> {
        Some(refused(key!("vp-miss-part-ground")))
    }
}

/// The contract of the grounding: a click on the block grounds it; on the fixture of two blocks, the second grounds
/// the second.
fn built() -> Result<Built, KitFault> {
    let tool = Ground::new()?;
    let mut contract = contract(Basis {
        tool: tool.spec.id.clone(),
        fixture: "block-in-assembly",
        picks: vec![Aim::Face(FIRST_TOP)],
        wrong: Vec::new(),
        typical: Vec::new(),
        reopened: Vec::new(),
        modes: Vec::new(),
        switches: Vec::new(),
        skips: Vec::new(),
        result: parts(&Counts { parts: 1, grounded: 1, joints: 0, assemblies: 0 }),
        node: None,
        undo: Some(key!("jt-ground-btn")),
        fixtures: vec![elsewhere(
            "two-blocks-in-assembly",
            vec![Aim::Face(SECOND_TOP)],
            parts(&Counts { parts: 2, grounded: 1, joints: 0, assemblies: 0 }),
        )?],
        sequences: Vec::new(),
        follows: Follows::default(),
    })?;
    missed_said(&mut contract, key!("vp-miss-part-ground"));
    Ok(Built { tool: Held::tool(tool), contract })
}

/// The tools of the group and their contracts.
pub(crate) fn group() -> ToolGroup {
    one_tool(built())
}
