//! The tangent mate: a round face laid onto another face, at the distance of its radius; two faces picked, one on
//! each part, the round part shown resting on the other until Enter keeps it and Esc takes it away. Two flat faces are
//! refused: a tangency holds a distance equal to a radius, and two planes have none (they coincide, which is the
//! planar joint's work). Reopened from its row, its two faces stand in their slots and either is picked anew in one
//! step. The one job owned here: the tangent tool, its spec, hooks and contract.

use qymcad_doc::{MateKind, Refusal, TangentMate, TangentSurface};
use qymcad_math::Point3;
use qymcad_ops::{FaceAxis, MateSpec};
use qymcad_phrase::{Key, key};
use qymcad_pick::WantKind;
use qymcad_select::Picked;
use qymcad_tool::{
    After, AfterApply, Aim, BoxLayout, BoxPlace, Derived, Ends, Flow, HitAnswer, IconId, Made, MateReopen, ModeOutcome,
    Need, OpKind, Pick, PressAnswer, PressKey, PreviewKind, Product, ProductKind, Remember, ReopenTarget, Reopens,
    SequenceCase, SequenceOutcome, Shown, SlotFill, SlotKey, SlotValue, ToolRead, ToolSpec, ToolState, Wanted, usual,
};

use qymcad_tool::FrameHooks;

use super::kit::{
    Asked, Basis, Built, Counts, Done, FIRST_TOP, Follows, Held, ONE, Recipe, Records, SECOND_TOP, SlotDraft,
    anchor_of, anchor_values, contract, counted, elsewhere, fixture, head, held, level_of, mate_request, missed_said,
    no_press, nothing_derived, one_tool, put_down, refused, said, said_asked, said_done, slot, topo,
};
use crate::common::{KitFault, ToolGroup, bench, tool_id};

/// The tangent mate.
pub(crate) const TOOL: &str = "tangent";

/// The flat face of the block of the fixture, seen from the front.
const BLOCK_FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 5.0 };
/// The round face of the shaft of the fixture.
const SHAFT_SIDE: Point3 = Point3 { x: 70.0, y: 10.0, z: 5.0 };

/// The tangent tool.
struct Tangent {
    spec: ToolSpec,
    first: SlotKey,
    second: SlotKey,
}

impl Tangent {
    fn new() -> Result<Tangent, KitFault> {
        let bench = bench()?;
        let first = SlotKey::new("first")?;
        let second = SlotKey::new("second")?;
        let face = |key: &SlotKey, ask| {
            slot(SlotDraft {
                key: key.clone(),
                ask,
                kinds: vec![WantKind::Face],
                rows: Vec::new(),
                takes: ONE,
                need: Need::Required,
                shown: Shown::Always,
            })
        };
        let spec = ToolSpec {
            id: tool_id(&bench, TOOL)?,
            head: head(key!("j-tangent-made"), IconId::AssemblyTangent, "assembly/02-joints")?,
            flow: Flow::Command,
            modes: Vec::new(),
            switches: Vec::new(),
            presses: Vec::new(),
            slots: vec![face(&first, key!("j-tangent-pick")), face(&second, key!("j-tangent-second"))],
            fields: Vec::new(),
            handles: Vec::new(),
            ends: Ends::ApplyCancel,
            after_apply: AfterApply::PutDown,
            product: ProductKind::Operation(OpKind::Assembly),
            reopens: vec![Reopens::Mate(MateReopen::Tangent)],
            remembers: Remember::Nothing,
            box_place: BoxPlace::ByPicks,
            // laid in the document while in hand, the assembly solved in each frame, as the released window settled
            // the mechanism in the frame; Enter finishes the gesture, one step
            preview: PreviewKind::Gesture,
            layout: BoxLayout::default(),
        };
        Ok(Tangent { spec, first, second })
    }

    /// A surface of the mate: the face picked and the component of the assembly worked in it stands on.
    fn surface(value: Option<&SlotValue>, slot: &SlotKey, read: &ToolRead<'_>) -> Result<TangentSurface, Wanted> {
        let wanted = || Wanted::Slot(slot.clone());
        let value = value.ok_or_else(wanted)?;
        Ok(TangentSurface {
            owner: level_of(value, read).ok_or_else(wanted)?,
            surface: anchor_of(value, read).ok_or_else(wanted)?,
        })
    }
}

impl Recipe for Tangent {
    fn cancelled(&self, _state: &ToolState) -> Option<Key> {
        Some(key!("j-tangent-off"))
    }

    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// A second face on the part of the first is refused in words, and the tool waits for a face of the other part; a
    /// flat face after a flat face is refused in words too.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        // the two faces picked, the mate waits for Enter or Esc and a further click adds nothing, as released
        if held(state, &self.first).is_some() && held(state, &self.second).is_some() {
            return HitAnswer::Pass;
        }
        // the face picked clicked again is let go, as the released tangent let go the same face by its index
        for slot in [&self.first, &self.second] {
            if let Some(off) = usual::let_go_again(&self.spec, state, pick, slot) {
                return off;
            }
        }
        let answer = usual::fill_by_wants(&self.spec, state, pick);
        let HitAnswer::Fill(put) = &answer else { return answer };
        let other = if put.slot == self.second { &self.first } else { &self.second };
        let Some(held) = held(state, other) else { return answer };
        // two flat faces are refused first, on one part or two, in the released words (`tangent_pick_click`)
        if flat(held, read) && flat(&put.value, read) {
            return HitAnswer::Refuse(refused(key!("j-tangent-need-cylinder")));
        }
        if level_of(held, read) == level_of(&put.value, read) {
            return HitAnswer::Refuse(refused(key!("j-pick-other-part")));
        }
        answer
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        no_press()
    }

    /// A new mate says what to click at a fresh take, what the second face must be once the first is held, and that it
    /// is made once it is applied, in the released words (`start_tangent_pick_armed`, `tangent_pick_click`).
    fn derive(&self, state: &ToolState, _read: &ToolRead<'_>) -> Derived {
        let derived = said_done(nothing_derived(), state, &Done::Tangent);
        let picked = [&self.first, &self.second].into_iter().filter(|slot| held(state, slot).is_some()).count();
        let asked = match picked {
            0 => Some(Asked::Tangent),
            1 => Some(Asked::TangentSecond),
            _ => None,
        };
        said_asked(derived, state, asked)
    }

    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<Product, Wanted> {
        let first = Tangent::surface(inputs.items(&self.first).first(), &self.first, read)?;
        let second = Tangent::surface(inputs.items(&self.second).first(), &self.second, read)?;
        let kind = MateSpec::Tangent(TangentMate { first, second });
        Ok(Product::Operation(Box::new(mate_request(inputs.editing(), kind))))
    }

    /// The two faces the mate holds into their slots, as they were picked.
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let mut state = usual::reopen_from_values(&self.spec, target, read)?;
        let ReopenTarget::Mate(mate) = *target else { return Ok(state) };
        let Some(MateKind::Tangent(tangent)) = read.doc.mate(mate).map(|m| &m.kind) else { return Ok(state) };
        state.slots.insert(self.first.clone(), SlotFill::of(anchor_values(&tangent.first.surface)));
        state.slots.insert(self.second.clone(), SlotFill::of(anchor_values(&tangent.second.surface)));
        Ok(state)
    }

    fn after(&self, _state: &ToolState, _made: &Made, _read: &ToolRead<'_>) -> After {
        put_down()
    }

    fn frame(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for Tangent {
    /// A click on nothing is refused "Missed - click a face of the part (or press Esc)", as the released tangent said.
    fn missed(&self, _state: &ToolState) -> Option<Refusal> {
        Some(refused(key!("vp-miss-face")))
    }
}

/// Whether a face picked is flat as it was last built: a face with no axis. A face the rebuild has not built is not
/// taken as flat, so the operation judges it.
fn flat(value: &SlotValue, read: &ToolRead<'_>) -> bool {
    let SlotValue::Item(Picked { item: _, sub: Some(sub) }) = value else { return false };
    let Some(body) = sub.body() else { return false };
    read.facts.face_facts(body, &topo(sub.name())).is_some_and(|facts| matches!(facts.axis, FaceAxis::NoAxis))
}

/// The contract of the tangent: the front face of the block, then the round face of the shaft; the top of the block
/// after its front is refused as a second flat face; one mate, no connector. The round face first and the flat face
/// second make the same mate; on two blocks, the top of one and the top of the other are two flat faces and are
/// refused.
fn built() -> Result<Built, KitFault> {
    let tool = Tangent::new()?;
    let made = counted(
        &Counts { parts: 2, grounded: 0, joints: 0, assemblies: 0 },
        Records { mates: Some(1), connectors: Some(0), relations: Some(0) },
    );
    let mut contract = contract(Basis {
        tool: tool.spec.id.clone(),
        fixture: "block-and-shaft-in-assembly",
        picks: vec![Aim::Face(BLOCK_FRONT), Aim::Face(SHAFT_SIDE)],
        wrong: Vec::new(),
        typical: Vec::new(),
        reopened: Vec::new(),
        modes: Vec::new(),
        switches: Vec::new(),
        skips: Vec::new(),
        result: made.clone(),
        node: None,
        undo: Some(key!("j-tangent-made")),
        fixtures: vec![
            elsewhere("block-and-shaft-in-assembly", vec![Aim::Face(SHAFT_SIDE), Aim::Face(BLOCK_FRONT)], made)?,
            qymcad_tool::FixtureCase {
                fixture: fixture("two-blocks-in-assembly")?,
                picks: vec![Aim::Face(FIRST_TOP), Aim::Face(SECOND_TOP)],
                outcome: ModeOutcome::Refuses(said(key!("j-tangent-need-cylinder"))),
                mode: None,
                setup: qymcad_tool::FixtureSetup::default(),
            },
        ],
        // the front of the block taken, its top - a second flat face - is refused, as the released tangent refused
        // a flat face after a flat one
        sequences: vec![SequenceCase {
            fixture: None,
            mode: None,
            clicks: vec![Aim::Face(BLOCK_FRONT), Aim::Face(FIRST_TOP)],
            outcome: SequenceOutcome::Refuses(said(key!("j-tangent-need-cylinder"))),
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
