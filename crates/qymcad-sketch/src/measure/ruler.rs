//! The measure on the sheet: two clicks, each snapped as a drawing tool snaps (a point, a place on a curve, the middle
//! of a line, a quadrant, empty sheet), and the distance between them with its run along X and along Y, said once on
//! the status line to three decimals. A third click starts again from itself. It changes nothing and stays in hand.

use qymcad_curve2::Segment2;
use qymcad_doc::Refusal;
use qymcad_math::Point2;
use qymcad_notice::Notice;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_pick::{Hit, SketchKind};
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxLayout, BoxPlace, ContractPoint, Derived, Draft, Ends, Flow, Follow, HitAnswer,
    Made, Need, Outcome, Pick, PressAnswer, PressKey, PreviewKind, ProductKind, Remember, ReopenTarget, Reset,
    SheetPoint, Shown, Skip, SkipWhy, SlotFill, SlotKey, SlotPut, SlotSpec, SlotValue, Takes, TakesBefore, Tool,
    ToolContract, ToolRead, ToolSpec, ToolStart, ToolState, usual,
};

use super::shared::{builtin, note};
use crate::commands::head;
use crate::common::reopens_no_record;
use crate::common::{
    BUDGET, EmptySheet, fixture, named, open_sketch, pick_not_taken, place_in, pointer_on_sheet, sheet_point,
    sheet_wants, tool_id,
};
use crate::names::SketchTool;
use qymcad_tool::kit::KitFault;

/// The measure.
pub(super) struct RulerTool {
    spec: ToolSpec,
    from: SlotKey,
    to: SlotKey,
}

impl RulerTool {
    fn new() -> Result<RulerTool, KitFault> {
        let from = named("from", SlotKey::new)?;
        let to = named("to", SlotKey::new)?;
        let slot = |key: &SlotKey| SlotSpec {
            key: key.clone(),
            ask: builtin(key!("tb-measure-hint")),
            readout: builtin(key!("opt-selected-n")),
            wants: sheet_wants(
                &[SketchKind::Point, SketchKind::Curve, SketchKind::Midpoint, SketchKind::Quadrant, SketchKind::Axis],
                EmptySheet::Taken,
            ),
            rows: Vec::new(),
            takes: Takes::One,
            need: Need::Required,
            before: TakesBefore::Never,
            reset: Reset::Never,
            shown: Shown::Always,
            picks: Shown::Always,
        };
        let spec = ToolSpec {
            id: tool_id(SketchTool::Measure)?,
            head: head(SketchTool::Measure)?,
            flow: Flow::Action,
            modes: Vec::new(),
            switches: Vec::new(),
            presses: Vec::new(),
            slots: vec![slot(&from), slot(&to)],
            fields: Vec::new(),
            handles: Vec::new(),
            ends: Ends::Close,
            after_apply: AfterApply::Continue,
            product: ProductKind::Nothing,
            reopens: Vec::new(),
            remembers: Remember::Nothing,
            box_place: BoxPlace::OnSheet,
            preview: PreviewKind::InputsOnly,
            layout: BoxLayout::default(),
        };
        Ok(RulerTool { spec, from, to })
    }
}

/// The point of the sheet a click stands at, snapped as [`sheet_point`] finds it; over a text, a note, a dimension or
/// a badge, the pointer itself, since a measure ties nothing and reads only where it stands.
fn spot(pick: &Pick, read: &ToolRead<'_>) -> Option<SheetPoint> {
    let sketch = read.doc.sketch(read.sketch?)?;
    sheet_point(pick, sketch).or_else(|| match pick.on {
        Hit::Sketch { sketch: on, hit: _ } if on == sketch.id => {
            pointer_on_sheet(pick.at).map(|at| SheetPoint { sketch: sketch.id, at, on: None })
        }
        Hit::Sketch { .. }
        | Hit::Place { .. }
        | Hit::Face { .. }
        | Hit::Edge { .. }
        | Hit::Corner { .. }
        | Hit::Body { .. }
        | Hit::Plane { .. }
        | Hit::Axis { .. }
        | Hit::DatumPoint { .. }
        | Hit::Contour { .. }
        | Hit::Glyph { .. }
        | Hit::Handle { .. }
        | Hit::Row { .. } => None,
    })
}

/// The readout of a measure from `from` to `to`: the distance, and its runs along X and along Y, signed from the first
/// click to the second, each a length through the one display of a number.
fn readout(run: Segment2) -> Notice {
    let Segment2 { from, to } = run;
    note(
        Phrase::new(key!("sk-distance-dxdy"))
            .with("d", Arg::length(from.distance(to)))
            .with("dx", Arg::length_digits(to.x - from.x))
            .with("dy", Arg::length_digits(to.y - from.y)),
    )
}

impl Tool for RulerTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        open_sketch(read)?;
        Ok(usual::start_from_selection(&self.spec, start))
    }

    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let Some(point) = spot(pick, read) else { return HitAnswer::Refuse(pick_not_taken()) };
        let value = SlotValue::Sheet(point);
        if state.values(&self.from).is_empty() {
            return HitAnswer::Fill(SlotPut { slot: self.from.clone(), value });
        }
        if state.values(&self.to).is_empty() {
            return HitAnswer::Fill(SlotPut { slot: self.to.clone(), value });
        }
        // a third click starts the measure again from itself
        let mut again = state.clone();
        again.slots.remove(&self.to);
        again.slots.insert(self.from.clone(), SlotFill { values: vec![value] });
        HitAnswer::Replace(Box::new(again))
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    fn derive(&self, state: &ToolState, _read: &ToolRead<'_>) -> Derived {
        // Esc or Cancel lets the measure go in words
        let said_cancelled = Some(note(Phrase::new(key!("in-measure-cancelled"))));
        let (Some(from), Some(to)) = (place_in(state, &self.from), place_in(state, &self.to)) else {
            // until it measured, the plate holds the hint the released status line held from the take
            let says = vec![note(Phrase::new(key!("in-measure-hint")))];
            return Derived { says, said_cancelled, ..Derived::default() };
        };
        // said once on the status line, as the released measure said it (`sk-distance-dxdy` as information)
        Derived { said_once: Some(readout(Segment2 { from, to })), said_cancelled, ..Derived::default() }
    }

    fn request(&self, state: &ToolState, _read: &ToolRead<'_>) -> Draft {
        usual::makes_nothing(&self.spec, state)
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    fn after(&self, state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        // the measure stays in hand with both points, so the third click starts again
        After::Continue(Box::new(state.clone()))
    }

    fn reopen(&self, target: &ReopenTarget, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        // a measure leaves nothing to open again
        reopens_no_record(target)
    }
}

/// The measure and its contract: the two ends of the bottom side of the 40 x 30 rectangle clicked, 40 apart; the
/// sketch is untouched. A click off the sheet is refused.
pub(super) fn measure() -> Result<super::Built, KitFault> {
    let tool = RulerTool::new()?;
    let contract = ToolContract {
        taken: qymcad_tool::TakenBy::Command,
        fixtures: Vec::new(),
        items: Vec::new(),
        sequences: Vec::new(),
        reopened: Vec::new(),
        switches: Vec::new(),
        tool: tool.spec.id.clone(),
        fixture: fixture("rectangle-in-sketch")?,
        picks: vec![Aim::Sheet(Point2 { x: 0.0, y: 0.0 }), Aim::Sheet(Point2 { x: 40.0, y: 0.0 })],
        // a click of the flat view lands on the sheet wherever it is, and the measure takes it there: no click is wrong
        wrong: Vec::new(),
        typical: Vec::new(),
        words: Vec::new(),
        modes: Vec::new(),
        result: Outcome::Unchanged,
        node: None,
        undo: None,
        undo_steps: 0,
        kernel_refusal: None,
        upstream: None,
        dependency: None,
        contexts: Vec::new(),
        curves: Vec::new(),
        budget: BUDGET,
        skips: vec![Skip { point: ContractPoint::WrongPicks, why: SkipWhy::TakesEveryClick }],
    };
    Ok(super::Built::of(tool, contract))
}
