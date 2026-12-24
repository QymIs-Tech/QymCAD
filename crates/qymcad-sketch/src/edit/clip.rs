//! Copy and cut of sketch geometry to the clipboard: the curves picked or selected (Shift+click adds more), then a click
//! on the base point the geometry is taken by, and the tool is put down with the geometry on the clipboard; the insert
//! lays it again by that point. A cut takes the originals out only when the insert lands, so a cut that is never
//! inserted changes nothing. The one job owned here: the two tools, their specs, hooks and contracts; the request is
//! the clipboard's ([`ClipRequest`]), judged by its own check.

use qymcad_doc::SketchRec;
use qymcad_math::{Point2, Vec2};
use qymcad_notice::Notice;
use qymcad_ops::{ClipHow, ClipRequest, GeomPick};
use qymcad_phrase::{Key, Phrase, key};
use qymcad_pick::SketchKind;
use qymcad_tool::{
    AfterApply, Aim, Condition, ContractPoint, Draft, Flow, Follow, HitAnswer, Outcome, Pick, Product, ProductKind,
    SequenceCase, SequenceOutcome, Shown, Skip, SkipWhy, SlotFill, SlotKey, SlotPut, SlotValue, ToolRead, ToolSpec,
    ToolState, Wanted, code, usual,
};

use super::kit::{Built, EditHooks, SlotShape, base_contract, base_spec, built, curve_at, place_of, slot};
use crate::common::{EmptySheet, curves, fixture, sheet_point, sheet_wants, told};
use crate::ghost;
use crate::names::SketchTool;
use qymcad_tool::kit::KitFault;

/// What is taken.
const ITEMS: SlotKey = SlotKey::of(code!("items"));
/// The base point it is taken by.
const BASE: SlotKey = SlotKey::of(code!("base"));

/// The fixture: a line from (10, 5) to (30, 25), picked, and an upright line from (0, -20) to (0, 20).
const LINE_AND_AXIS: &str = "line-and-axis-picked";

/// Copy or cut.
struct Clip {
    spec: ToolSpec,
    how: ClipHow,
}

impl EditHooks for Clip {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// Esc or Cancel lets the copy waiting for its base point go in words.
    fn cancelled(&self) -> Option<Notice> {
        Some(told(Phrase::new(key!("in-copy-cancelled"))))
    }

    /// With nothing taken, or with Shift held, a curve goes into what is taken or out of it; otherwise the click is the
    /// base point, snapped to what stands under it, and it puts the geometry on the clipboard.
    fn hit(&self, state: &ToolState, pick: &Pick, sketch: &SketchRec) -> HitAnswer {
        if state.values(&ITEMS).is_empty() || pick.modifiers.adds() {
            return match curve_at(pick, sketch) {
                Some(value) => HitAnswer::Toggle(SlotPut { slot: ITEMS, value }),
                None => usual::fill_by_wants(&self.spec, state, pick),
            };
        }
        match sheet_point(pick, sketch).map(SlotValue::Sheet) {
            Some(value) => {
                let mut next = state.clone();
                next.slots.insert(BASE, SlotFill::of(vec![value]));
                HitAnswer::Finish(Box::new(next))
            }
            None => usual::fill_by_wants(&self.spec, state, pick),
        }
    }

    /// While the copy waits for its base point, the curves it holds are drawn over themselves in the colour of the
    /// clipboard, and a cross stands at the point a click would take, snapped as the click snaps it.
    fn pointer(&self, state: &ToolState, at: &Pick, sketch: &SketchRec, _read: &ToolRead<'_>) -> Follow {
        let held = curves(state.values(&ITEMS));
        if held.is_empty() {
            return Follow::Nothing;
        }
        let taken = held.iter().filter_map(|curve| sketch.entities.get(*curve));
        let mut drawn = ghost::shifted(
            sketch.id,
            taken.filter_map(|entity| sketch.curve(entity)),
            Vec2::ZERO,
            ghost::Ghost::ClipHeld,
        );
        // the cross stands where a click would take the base point; off the sheet the curves held are drawn alone
        drawn.items.extend(sheet_point(at, sketch).map(|point| ghost::base_cross(sketch.id, point.at)));
        Follow::Ghost(drawn)
    }

    fn request(&self, state: &ToolState, sketch: &SketchRec, _read: &ToolRead<'_>) -> Draft {
        let entities = curves(state.values(&ITEMS));
        if entities.is_empty() {
            return Draft::Waiting(Wanted::Slot(ITEMS));
        }
        let Some(base) = state.values(&BASE).first().and_then(|value| place_of(value, sketch)) else {
            return Draft::Waiting(Wanted::Slot(BASE));
        };
        let pick = GeomPick { sketch: sketch.id, entities, base, how: self.how };
        Draft::Ready(Product::Clip(Box::new(ClipRequest::Geometry(pick))))
    }
}

/// The names of copy or cut: the tool and what the base point is asked with.
struct Named {
    tool: SketchTool,
    ask: Key,
}

/// Copy or cut: what is taken, then the click of the base point; the tool is put down.
fn clip(how: ClipHow) -> Result<Built, KitFault> {
    let named = match how {
        ClipHow::Copy => Named { tool: SketchTool::ClipCopy, ask: key!("g-copy-base-point") },
        ClipHow::Move => Named { tool: SketchTool::ClipCut, ask: key!("g-cut-base-point") },
    };
    let mut spec = base_spec(named.tool)?;
    spec.flow = Flow::Command;
    spec.product = ProductKind::Clip;
    spec.after_apply = AfterApply::PutDown;
    let kinds = [SketchKind::Point, SketchKind::Curve, SketchKind::Midpoint, SketchKind::Quadrant];
    let mut base = slot(BASE, named.ask, sheet_wants(&kinds, EmptySheet::Taken), SlotShape::ONE_CLICKED);
    base.shown = Shown::When(Condition::Filled(ITEMS));
    spec.slots = vec![
        slot(
            ITEMS,
            key!("g-pick-for-op"),
            sheet_wants(&[SketchKind::Curve], EmptySheet::Refused),
            SlotShape::MANY_SELECTED,
        ),
        base,
    ];
    // the picked line taken by its first end: the clipboard holds it, the sketch is as it was - a cut too, whose
    // originals go only when the insert lands
    let mut contract = base_contract(&spec, fixture(LINE_AND_AXIS)?, key!("op-paste-geometry"));
    contract.undo = None;
    contract.undo_steps = 0;
    contract.picks = vec![Aim::Sheet(Point2 { x: 10.0, y: 5.0 })];
    // with the curves taken every click is the base point, a place of the sheet, as move and
    // copy take their points
    contract.skips.push(Skip { point: ContractPoint::WrongPicks, why: SkipWhy::TakesEveryClick });
    // with the line taken, a click on the upright line is the base point, not more to take
    contract.sequences = vec![SequenceCase {
        fixture: None,
        mode: None,
        clicks: vec![Aim::Sheet(Point2 { x: 0.0, y: 10.0 })],
        outcome: SequenceOutcome::Builds(Outcome::Unchanged),
        switch: None,
    }];
    contract.result = Outcome::Unchanged;
    Ok(built(Clip { spec, how }, contract))
}

/// The two tools of the module.
pub(super) fn tools() -> Vec<Result<Built, KitFault>> {
    vec![clip(ClipHow::Copy), clip(ClipHow::Move)]
}
