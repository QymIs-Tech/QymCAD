//! The group mate: two parts or more held in their current places, picked by a click each (a second click lets one
//! go), Enter makes the mate; reopened from its row, the parts it holds changed in one step. The one job owned here:
//! the group tool, its spec, hooks and contract.

use qymcad_doc::{AnyId, MateKind, Refusal, RefusalPlace};
use qymcad_ops::{GROUP_FEWEST, MateSpec};
use qymcad_phrase::{Key, Said, key};
use qymcad_pick::WantKind;
use qymcad_tool::{
    After, AfterApply, Aim, BoxLayout, BoxPlace, Derived, Ends, Flow, HitAnswer, IconId, Made, MateReopen, Need,
    OpKind, Pick, PressAnswer, PressKey, PreviewKind, Product, ProductKind, Remember, ReopenTarget, Reopens, RowKind,
    SequenceCase, SequenceOutcome, Shown, SlotFill, SlotHeld, SlotKey, Takes, ToolRead, ToolSpec, ToolState, Wanted,
    usual,
};

use super::kit::{
    Asked, Basis, Built, Counts, Done, FIRST_TOP, Follows, Held, Plate, Recipe, Records, SECOND_TOP, SlotDraft,
    contract, counted, elsewhere, head, level_of, mate_request, missed_said, no_press, one_tool, put_down, refused,
    row_value, said_asked, said_done, saying, slot,
};
use crate::common::{KitFault, ToolGroup, bench, tool_id};
use qymcad_tool::FrameHooks;

/// The group mate.
pub(crate) const TOOL: &str = "group";

/// The group tool.
struct Group {
    spec: ToolSpec,
    parts: SlotKey,
}

impl Group {
    fn new() -> Result<Group, KitFault> {
        let bench = bench()?;
        let parts = SlotKey::new("parts")?;
        let spec = ToolSpec {
            id: tool_id(&bench, TOOL)?,
            head: head(key!("j-group-made"), IconId::AssemblyGroup, "assembly/02-joints")?,
            flow: Flow::Command,
            modes: Vec::new(),
            switches: Vec::new(),
            presses: Vec::new(),
            slots: vec![slot(SlotDraft {
                key: parts.clone(),
                ask: key!("j-group-pick"),
                kinds: vec![WantKind::Body],
                rows: vec![RowKind::Component],
                takes: Takes::Many { max: None },
                need: Need::Required,
                shown: Shown::Always,
            })],
            fields: Vec::new(),
            handles: Vec::new(),
            ends: Ends::ApplyCancel,
            after_apply: AfterApply::PutDown,
            product: ProductKind::Operation(OpKind::Assembly),
            reopens: vec![Reopens::Mate(MateReopen::Group)],
            remembers: Remember::Nothing,
            box_place: BoxPlace::ByPicks,
            // the parts picked lit, nothing tried before Enter: a group holds parts where they stand, so nothing would
            // move, and the released group showed no preview (`group_pick_click` only counted the parts)
            preview: PreviewKind::InputsOnly,
            layout: BoxLayout::default(),
        };
        Ok(Group { spec, parts })
    }
}

impl Recipe for Group {
    fn cancelled(&self, _state: &ToolState) -> Option<Key> {
        Some(key!("j-group-off"))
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

    /// How many parts the group holds; fewer than two, that a group needs two.
    fn derive(&self, state: &ToolState, _read: &ToolRead<'_>) -> Derived {
        let held = state.values(&self.parts).len();
        let parts = qymcad_value::count32(held);
        let said = if held > 0 && held < GROUP_FEWEST { vec![Plate::GroupNeedsTwo] } else { Vec::new() };
        // the parts picked are counted on the bar from none, as the released bar read them ("Parts picked for the
        // group: 0"), and while fewer than two are held what it needs stands after them
        let picked = qymcad_phrase::Phrase::new(key!("j-group-picked")).with("n", qymcad_phrase::Arg::count(parts));
        let words = usual::slot_words(state, &self.parts, picked).into_iter().collect();
        let bar_says = (held < GROUP_FEWEST).then(|| Plate::GroupNeedsTwo.phrase()).into_iter().collect();
        // the group made says how many parts it holds, as the released `group_pick_confirm` did
        let derived = said_done(Derived { words, bar_says, ..saying(&said) }, state, &Done::Group { parts });
        // a fresh take says what to click, as the released `start_group_pick_armed` did
        said_asked(derived, state, (held == 0).then_some(Asked::Group))
    }

    /// The components of the assembly worked in the clicks stand on, each once, in the order clicked; with fewer than
    /// two the tool waits for more, as the released group took its first part and said how many it held
    /// (`group_pick_click`), and Enter says the operation's refusal ([`Recipe::short`]). A group reopened holds them
    /// instead of what it held.
    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<Product, Wanted> {
        let mut members = Vec::new();
        for value in inputs.items(&self.parts) {
            let member = level_of(value, read).ok_or_else(|| Wanted::Slot(self.parts.clone()))?;
            if !members.contains(&member) {
                members.push(member);
            }
        }
        if members.len() < GROUP_FEWEST {
            return Err(Wanted::Slot(self.parts.clone()));
        }
        let request = mate_request(inputs.editing(), MateSpec::Group { members });
        Ok(Product::Operation(Box::new(request)))
    }

    /// The parts the group holds into the slot, each by its row.
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let mut state = usual::reopen_from_values(&self.spec, target, read)?;
        let ReopenTarget::Mate(mate) = *target else { return Ok(state) };
        let Some(MateKind::Group { members }) = read.doc.mate(mate).map(|m| &m.kind) else { return Ok(state) };
        let values = members.iter().map(|member| row_value(AnyId::Component(*member))).collect();
        state.slots.insert(self.parts.clone(), SlotFill::of(values));
        Ok(state)
    }

    fn after(&self, _state: &ToolState, _made: &Made, _read: &ToolRead<'_>) -> After {
        put_down()
    }

    fn frame(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for Group {
    /// A click on nothing is refused "Missed the part: click on its body", as the released group said.
    fn missed(&self, _state: &ToolState) -> Option<Refusal> {
        Some(refused(key!("j-body-miss")))
    }

    /// Enter with fewer than two parts says the released refusal: "A group needs at least two parts".
    fn short(&self, _state: &ToolState, _wanted: &Wanted, _read: &ToolRead<'_>) -> Option<Refusal> {
        Some(Refusal::said(Plate::GroupNeedsTwo.phrase(), RefusalPlace::Whole))
    }
}

/// The contract of the group: the two blocks of the fixture clicked, held together by one mate; no joint is counted.
/// A third click on the first block lets it go again. On three blocks, the three are one group.
fn built() -> Result<Built, KitFault> {
    let tool = Group::new()?;
    let mate = Records { mates: Some(1), connectors: Some(0), relations: Some(0) };
    let third = qymcad_math::Point3 { x: 140.0, y: 15.0, z: 10.0 };
    let mut contract = contract(Basis {
        tool: tool.spec.id.clone(),
        fixture: "two-blocks-in-assembly",
        picks: vec![Aim::Face(FIRST_TOP), Aim::Face(SECOND_TOP)],
        wrong: Vec::new(),
        typical: Vec::new(),
        reopened: Vec::new(),
        modes: Vec::new(),
        switches: Vec::new(),
        skips: Vec::new(),
        result: counted(&Counts { parts: 2, grounded: 0, joints: 0, assemblies: 0 }, mate),
        node: None,
        undo: Some(key!("j-group-made")),
        fixtures: vec![elsewhere(
            "three-blocks-in-assembly",
            vec![Aim::Face(FIRST_TOP), Aim::Face(SECOND_TOP), Aim::Face(third)],
            counted(&Counts { parts: 3, grounded: 0, joints: 0, assemblies: 0 }, mate),
        )?],
        sequences: vec![SequenceCase {
            fixture: None,
            mode: None,
            clicks: vec![Aim::Face(FIRST_TOP), Aim::Face(SECOND_TOP), Aim::Face(FIRST_TOP)],
            outcome: SequenceOutcome::Holds(vec![SlotHeld { slot: tool.parts.clone(), count: 1 }]),
            switch: None,
        }],
        follows: Follows::default(),
    })?;
    missed_said(&mut contract, key!("j-body-miss"));
    Ok(Built { tool: Held::tool(tool), contract })
}

/// The tools of the group and their contracts.
pub(crate) fn group() -> ToolGroup {
    one_tool(built())
}
