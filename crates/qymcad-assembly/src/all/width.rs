//! The width mate: a part midway between two walls. The walls are two faces facing the same way, or two connectors
//! made before; the part between them is a face, an edge, a vertex of it, its origin by its row, or a connector. A
//! face picked makes its connector in the same step as the mate, one of the mate alone. Reopened from its row, the
//! walls and the tab are its connectors, each picked anew in one step. The one job owned here: the width tool, its
//! spec, hooks and contract.

use qymcad_doc::{AnyId, AttachPoint, ConnectorLife, MateKind, Refusal, RefusalPlace};
use qymcad_math::{Point3, tol};
use qymcad_ops::{ConnectorPick, MateSpec, WidthPicks};
use qymcad_phrase::{Key, Phrase, key};
use qymcad_pick::WantKind;
use qymcad_tool::{
    After, AfterApply, Aim, BoxLayout, BoxPlace, Derived, Ends, Flow, HitAnswer, IconId, Made, MateReopen, Need,
    OpKind, Pick, PressAnswer, PressKey, PreviewKind, Product, ProductKind, Remember, ReopenTarget, Reopens, RowKind,
    SequenceCase, SequenceOutcome, Shown, SlotFill, SlotKey, SlotValue, Takes, ToolRead, ToolSpec, ToolState, Wanted,
    usual,
};

use super::connector::new_connector;
use super::kit::{
    Asked, Basis, Built, Counts, Done, Follows, Held, ONE, Recipe, Records, SlotDraft, anchor_of, connector_of,
    contract, counted, facing_of, head, mate_request, missed_said, no_press, nothing_derived, one_tool, put_down,
    refused, row_value, said, said_asked, said_done, slot,
};
use crate::common::{KitFault, ToolGroup, bench, tool_id};
use qymcad_tool::FrameHooks;

/// The width mate.
pub(crate) const TOOL: &str = "width";

/// The inner face of the first upright of the fixture (two uprights 10 mm thick and 40 mm high standing 40 mm apart
/// along X, a tab 20 x 30 x 10 between them).
const FIRST_WALL: Point3 = Point3 { x: 10.0, y: 15.0, z: 20.0 };
/// The outer face of the second upright, facing away from the first: its inner face faces away from the eye of the
/// home view and is hidden by the upright itself, so a person clicks the face the view shows.
const SECOND_WALL: Point3 = Point3 { x: 60.0, y: 15.0, z: 20.0 };
/// The top of the tab.
const TAB_TOP: Point3 = Point3 { x: 30.0, y: 15.0, z: 10.0 };

/// The width tool.
struct Width {
    spec: ToolSpec,
    walls: SlotKey,
    tab: SlotKey,
}

impl Width {
    fn new() -> Result<Width, KitFault> {
        let bench = bench()?;
        let walls = SlotKey::new("walls")?;
        let tab = SlotKey::new("tab")?;
        let spec = ToolSpec {
            id: tool_id(&bench, TOOL)?,
            head: head(key!("j-width-made"), IconId::AssemblyWidth, "assembly/02-joints")?,
            flow: Flow::Command,
            modes: Vec::new(),
            switches: Vec::new(),
            presses: Vec::new(),
            slots: vec![
                slot(SlotDraft {
                    key: walls.clone(),
                    ask: key!("j-width-pick"),
                    kinds: vec![WantKind::Face],
                    rows: vec![RowKind::Connector],
                    takes: Takes::Exactly { count: 2 },
                    need: Need::Required,
                    shown: Shown::Always,
                }),
                slot(SlotDraft {
                    key: tab.clone(),
                    ask: key!("j-width-pick"),
                    kinds: vec![WantKind::Face, WantKind::Edge, WantKind::Corner],
                    rows: vec![RowKind::Component, RowKind::Connector],
                    takes: ONE,
                    need: Need::Required,
                    shown: Shown::Always,
                }),
            ],
            fields: Vec::new(),
            handles: Vec::new(),
            ends: Ends::ApplyCancel,
            after_apply: AfterApply::PutDown,
            product: ProductKind::Operation(OpKind::Assembly),
            reopens: vec![Reopens::Mate(MateReopen::Width)],
            remembers: Remember::Nothing,
            box_place: BoxPlace::ByPicks,
            // laid in the document while in hand, the assembly solved in each frame, as the released window settled
            // the mechanism in the frame; Enter finishes the gesture, one step
            preview: PreviewKind::Gesture,
            layout: BoxLayout::default(),
        };
        Ok(Width { spec, walls, tab })
    }

    /// The connector a pick names or makes for the mate alone.
    fn pick(value: &SlotValue, read: &ToolRead<'_>) -> Option<ConnectorPick> {
        if let Some(connector) = connector_of(value) {
            return Some(ConnectorPick::Existing(connector));
        }
        new_connector(value, AttachPoint::Middle, ConnectorLife::OfJoint, read).map(ConnectorPick::New)
    }
}

/// The walls of a width mate: two.
const WALLS: usize = 2;

impl Width {
    /// The state with every pick let go and the click taken as the first wall, or the click's refusal.
    fn started_again(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let mut empty = state.clone();
        empty.slots.remove(&self.walls);
        empty.slots.remove(&self.tab);
        let answer = usual::fill_by_wants(&self.spec, &empty, pick);
        let (HitAnswer::Fill(put) | HitAnswer::Toggle(put)) = answer else { return answer };
        if connector_of(&put.value).is_none() && anchor_of(&put.value, read).is_none() {
            return HitAnswer::Refuse(refused(key!("j-geometry-missing")));
        }
        empty.slots.insert(put.slot, SlotFill::of(vec![put.value]));
        HitAnswer::Replace(Box::new(empty))
    }
}

impl Recipe for Width {
    fn cancelled(&self, _state: &ToolState) -> Option<Key> {
        Some(key!("j-width-off"))
    }

    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// A second wall that does not face the way the first faces, either side, is refused in words; so is a pick whose
    /// anchor or facing the last rebuild cannot tell yet.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        // a face picked clicked again is let go, as the released width let go a face picked a second time
        for slot in [&self.walls, &self.tab] {
            if let Some(off) = usual::let_go_again(&self.spec, state, pick, slot) {
                return off;
            }
        }
        // a fourth face starts the set again with it, as the released width cleared its three picks (`width_pick_click`)
        if state.values(&self.walls).len() == WALLS && !state.values(&self.tab).is_empty() {
            return self.started_again(state, pick, read);
        }
        let answer = usual::fill_by_wants(&self.spec, state, pick);
        let (HitAnswer::Fill(put) | HitAnswer::Toggle(put)) = &answer else { return answer };
        if connector_of(&put.value).is_none() && anchor_of(&put.value, read).is_none() {
            return HitAnswer::Refuse(refused(key!("j-geometry-missing")));
        }
        if put.slot != self.walls {
            return answer;
        }
        let held = state.values(&self.walls);
        let toggled_out = held.contains(&put.value);
        let Some(first) = held.first().filter(|_| !toggled_out) else { return answer };
        let aligned = match facing_of(first, read) {
            Some(one) => {
                facing_of(&put.value, read).is_some_and(|other| one.get().dot(other.get()).abs() >= tol::WALLS_ONE_WAY)
            }
            None => false,
        };
        if aligned { answer } else { HitAnswer::Refuse(refused(key!("j-width-walls-differ"))) }
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        no_press()
    }

    /// How many of its three picks the mate holds, on the bar.
    fn derive(&self, state: &ToolState, _read: &ToolRead<'_>) -> Derived {
        let picked = state.values(&self.walls).len() + state.values(&self.tab).len();
        // the anchors picked are counted on the bar, as the released bar read all three ("Anchors picked: n of
        // three"): by the slot of the walls, or by the slot of the part between them while no wall is held
        let picked_words = Phrase::new(key!("j-width-picked")).with("n", qymcad_phrase::Arg::count(picked));
        // from none, as the released bar counted them
        let walls_empty = state.values(&self.walls).is_empty();
        let count = usual::slot_said(state, &self.tab, picked_words.clone())
            .filter(|_| walls_empty)
            .or_else(|| usual::slot_words(state, &self.walls, picked_words));
        // while fewer than three are held what is missing stands after the count, in the released words
        let bar_says = (picked < 3).then(|| Phrase::new(key!("j-width-need-three"))).into_iter().collect();
        let said = Derived { words: count.into_iter().collect(), bar_says, ..nothing_derived() };
        // the width made says so, as the released `width_pick_confirm` did; a fresh take says what to click
        let derived = said_done(said, state, &Done::Width);
        said_asked(derived, state, (picked == 0).then_some(Asked::Width))
    }

    /// The two walls in the order picked, then the part between them, each a connector that exists or one made with
    /// the mate; the operation refuses one connector taken twice.
    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<Product, Wanted> {
        let wants_walls = || Wanted::Slot(self.walls.clone());
        let mut walls = inputs.items(&self.walls).iter().map(|value| Width::pick(value, read));
        let first_wall = walls.next().flatten().ok_or_else(wants_walls)?;
        let second_wall = walls.next().flatten().ok_or_else(wants_walls)?;
        let tab = inputs
            .items(&self.tab)
            .first()
            .and_then(|value| Width::pick(value, read))
            .ok_or_else(|| Wanted::Slot(self.tab.clone()))?;
        let kind = MateSpec::Width(Box::new(WidthPicks { first_wall, second_wall, tab }));
        Ok(Product::Operation(Box::new(mate_request(inputs.editing(), kind))))
    }

    /// The walls and the tab into their slots, each its connector by its row: a pick puts a face in its place, and the
    /// change takes the mate's own connectors again.
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let mut state = usual::reopen_from_values(&self.spec, target, read)?;
        let ReopenTarget::Mate(mate) = *target else { return Ok(state) };
        let Some(MateKind::Width(width)) = read.doc.mate(mate).map(|m| &m.kind) else { return Ok(state) };
        let row = |connector| row_value(AnyId::Connector(connector));
        let walls = vec![row(width.first_wall), row(width.second_wall)];
        state.slots.insert(self.walls.clone(), SlotFill::of(walls));
        state.slots.insert(self.tab.clone(), SlotFill::of(vec![row(width.tab)]));
        Ok(state)
    }

    fn after(&self, _state: &ToolState, _made: &Made, _read: &ToolRead<'_>) -> After {
        put_down()
    }

    fn frame(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for Width {
    /// A click on nothing is refused "Missed - click a face of the part (or press Esc)", as the released width said.
    fn missed(&self, _state: &ToolState) -> Option<Refusal> {
        Some(refused(key!("vp-miss-face")))
    }

    /// Enter with fewer than three picks says the released refusal: "Width needs two walls and the part between them"
    /// (`width_pick_confirm`, "j-width-need-three").
    fn short(&self, _state: &ToolState, _wanted: &Wanted, _read: &ToolRead<'_>) -> Option<Refusal> {
        Some(Refusal::said(Phrase::new(key!("j-width-need-three")), RefusalPlace::Whole))
    }
}

/// The contract of the width: the inner faces of the two uprights of the fixture, then the top of the tab between
/// them: one mate and its three connectors. The top of the tab picked as the second wall does not face the way the
/// first wall faces and is refused.
fn built() -> Result<Built, KitFault> {
    let tool = Width::new()?;
    let mut contract = contract(Basis {
        tool: tool.spec.id.clone(),
        fixture: "two-walls-and-a-tab",
        picks: vec![Aim::Face(FIRST_WALL), Aim::Face(SECOND_WALL), Aim::Face(TAB_TOP)],
        wrong: Vec::new(),
        typical: Vec::new(),
        reopened: Vec::new(),
        modes: Vec::new(),
        switches: Vec::new(),
        skips: Vec::new(),
        result: counted(
            &Counts { parts: 3, grounded: 0, joints: 0, assemblies: 0 },
            Records { mates: Some(1), connectors: Some(3), relations: Some(0) },
        ),
        node: None,
        undo: Some(key!("j-width-made")),
        fixtures: Vec::new(),
        sequences: vec![SequenceCase {
            fixture: None,
            mode: None,
            clicks: vec![Aim::Face(FIRST_WALL), Aim::Face(TAB_TOP)],
            outcome: SequenceOutcome::Refuses(said(key!("j-width-walls-differ"))),
            switch: None,
        }],
        follows: Follows::default(),
    })?;
    missed_said(&mut contract, key!("vp-miss-face"));
    Ok(Built { tool: Held::tool(tool), contract })
}

/// The tools of the group and their contracts.
pub(crate) fn group() -> ToolGroup {
    one_tool(built())
}
