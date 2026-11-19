//! The offset of curves: the curves picked or selected (a click on a curve adds it); then the copy follows the pointer
//! to its side, drawn in the colour of what no click has fixed, and a click fixes the side, the copy drawn in the colour
//! of what is fixed, the distance typed beside it; Enter makes the copy on the side fixed, or before a click on the side
//! the pointer stands on. The side is the one whose copy passes nearer the place ([`qymcad_ops::offset_side`]), and the
//! copy drawn is the one the operation lays ([`qymcad_ops::offset_lines`]): a chain offset as one, its copies meeting
//! where their sources meet. A negative distance lays the copy on the other side. The copy stays tied to its source at
//! its distance. Every curve kind is offset; a point is refused in words saying what the tool takes. The tool stays in
//! hand for the next curves. The one job owned here: the offset tool, its spec, hooks and contract.

use qymcad_doc::{CurveSide, SketchRec};
use qymcad_math::Point2;
use qymcad_notice::Notice;
use qymcad_ops::{OffsetItems, OffsetTie, SketchOp, SketchSize, offset_lines, offset_side};
use qymcad_phrase::{Phrase, key};
use qymcad_pick::SketchKind;
use qymcad_raster::OverlayList;
use qymcad_tool::{
    Aim, BoxPlace, Condition, Draft, Ends, FieldAnchor, FieldCase, FieldKey, Flow, Follow, HitAnswer, Moved, NameReach,
    Need, OpField, Pick, Remember, SheetPoint, Shown, SlotKey, SlotPut, SlotValue, TakesBefore, ToolRead, ToolSpec,
    ToolState, Wanted, code, usual,
};

use super::kit::{
    Built, EditHooks, FieldPlace, Mark, SlotShape, base_contract, base_spec, built, curve_at, field, kept, kept_at,
    marked, named, place_of, point_at, sketch_draft, slot,
};
use crate::common::{
    Counted, EmptySheet, curves, fixture, missed_at, pointer_on_sheet, said, sheet_point, sheet_wants,
};
use crate::ghost::{self, Ghost};
use crate::names::SketchTool;
use qymcad_tool::kit::KitFault;

/// The curves offset.
const CURVES: SlotKey = SlotKey::of(code!("curves"));
/// The place on the side the copy goes to.
const SIDE: SlotKey = SlotKey::of(code!("side"));
/// How far; its code is the input the operation refuses a distance at.
const DISTANCE: FieldKey = FieldKey::of(code!("distance"));

/// The distance a first take offers: 3 mm, then what was given last.
const FIRST_DISTANCE: f64 = 3.0;

/// The offset.
struct Offset {
    spec: ToolSpec,
}

impl Offset {
    /// The place the side of the copy is taken from: fixed by a click, else where the pointer stands.
    fn toward(state: &ToolState, sketch: &SketchRec) -> Option<Point2> {
        let fixed = state.values(&SIDE).first().and_then(|value| place_of(value, sketch));
        fixed.or_else(|| kept_at(state, Mark::Pointer))
    }

    /// The offset the curves held make toward `toward` at the distance the field holds; `None` before a curve and a
    /// distance are given. A distance that does not read, or that the operation refuses on either side, still makes a
    /// request, so the operation says why.
    fn items(state: &ToolState, sketch: &SketchRec, read: &ToolRead<'_>, toward: Point2) -> Option<OffsetItems> {
        let entities = curves(state.values(&CURVES));
        if entities.is_empty() {
            return None;
        }
        let distance = state.input(&DISTANCE).cloned()?;
        let mut op = OffsetItems { sketch: sketch.id, entities, distance, side: CurveSide::Left, tie: OffsetTie::Tied };
        op.side = offset_side(read.doc, sketch, &op, toward).unwrap_or(CurveSide::Left);
        Some(op)
    }

    /// The copy the offset toward `toward` would make, as the operation lays it, drawn as `ghost`.
    fn copy(state: &ToolState, sketch: &SketchRec, read: &ToolRead<'_>, toward: Point2, ghost: Ghost) -> OverlayList {
        match Offset::items(state, sketch, read, toward) {
            Some(op) => ghost::lines(sketch.id, &offset_lines(read.doc, sketch, &op), ghost),
            None => OverlayList::new(),
        }
    }
}

impl EditHooks for Offset {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// Close puts the editing tool down in words, Esc in none.
    fn closed(&self) -> Option<Notice> {
        Some(crate::common::told(Phrase::new(key!("in-modify-cancelled"))))
    }

    fn done(&self, _state: &ToolState, _sketch: &SketchRec, _read: &ToolRead<'_>) -> Option<Notice> {
        Some(crate::common::told(Phrase::new(key!("sk-offset-made"))))
    }

    /// A click on a curve adds it or takes it out; with curves held a click on empty sheet fixes the side; a point is
    /// refused in words saying what the tool takes.
    fn hit(&self, state: &ToolState, pick: &Pick, sketch: &SketchRec) -> HitAnswer {
        if let Some(value) = curve_at(pick, sketch) {
            return HitAnswer::Toggle(SlotPut { slot: CURVES, value });
        }
        if point_at(pick, sketch.id).is_some() {
            return HitAnswer::Refuse(said(Phrase::new(key!("sk-offset-takes"))));
        }
        match sheet_point(pick, sketch).map(SlotValue::Sheet) {
            Some(value @ SlotValue::Sheet(SheetPoint { on: None, .. })) if !state.values(&CURVES).is_empty() => {
                HitAnswer::Fill(SlotPut { slot: SIDE, value })
            }
            Some(_) | None => usual::fill_by_wants(&self.spec, state, pick),
        }
    }

    /// With curves held and no side fixed, the copy follows the pointer to its side; the preview follows it too.
    fn pointer(&self, state: &ToolState, at: &Pick, sketch: &SketchRec, read: &ToolRead<'_>) -> Follow {
        let follows = !state.values(&CURVES).is_empty() && state.values(&SIDE).is_empty();
        let Some(place) = pointer_on_sheet(at.at).filter(|_| follows) else { return Follow::Nothing };
        let next = marked(state, Mark::Pointer, place);
        let ghost = Offset::copy(&next, sketch, read, place, Ghost::UnderPointer);
        Follow::Moves(Box::new(Moved { state: next, ghost }))
    }

    /// The copy whose side a click fixed, drawn in the colour of what is fixed.
    fn inputs(&self, state: &ToolState, sketch: &SketchRec, read: &ToolRead<'_>) -> OverlayList {
        match state.values(&SIDE).first().and_then(|value| place_of(value, sketch)) {
            Some(toward) => Offset::copy(state, sketch, read, toward, Ghost::Fixed),
            None => OverlayList::new(),
        }
    }

    fn request(&self, state: &ToolState, sketch: &SketchRec, read: &ToolRead<'_>) -> Draft {
        if curves(state.values(&CURVES)).is_empty() {
            return Draft::Waiting(Wanted::Slot(CURVES));
        }
        let Some(toward) = Offset::toward(state, sketch) else { return Draft::Waiting(Wanted::Slot(SIDE)) };
        match Offset::items(state, sketch, read, toward) {
            Some(op) => sketch_draft(SketchOp::Offset(op)),
            None => Draft::Waiting(Wanted::Field(DISTANCE)),
        }
    }
}

/// The offset: the curves, the side clicked, the distance beside the copy, Enter.
fn offset() -> Result<Built, KitFault> {
    let mut spec = base_spec(SketchTool::Offset)?;
    spec.flow = Flow::Command;
    // while it is set up only the copy is drawn (`inputs`, `pointer`), its dimensions laid by Enter alone, as the
    // released preview drew polylines only (`offset_preview`). Reported behaviour: the offset laid a heap of
    // dimensions while it was being set up.
    spec.preview = qymcad_tool::PreviewKind::InputsOnly;
    spec.ends = Ends::ByBox;
    // the curves offset and the side let go, the tool kept for the next curves
    spec.after_apply = qymcad_tool::AfterApply::FreshEmpty;
    spec.remembers = Remember::ModesAndFields;
    spec.box_place = BoxPlace::BySlot(SIDE);
    // the side may stay unclicked: Enter then takes the side the pointer stands on
    let clicked = SlotShape { takes: qymcad_tool::Takes::One, need: Need::Optional, before: TakesBefore::Never };
    let mut side = slot(SIDE, key!("sk-offset-side"), sheet_wants(&[], EmptySheet::Taken), clicked);
    side.shown = Shown::When(Condition::Filled(CURVES));
    spec.slots = vec![
        slot(
            CURVES,
            key!("sk-offset-takes"),
            sheet_wants(&[SketchKind::Curve], EmptySheet::Refused),
            SlotShape::MANY_SELECTED,
        ),
        side,
    ];
    let place = FieldPlace { anchor: FieldAnchor::AtSlot(SIDE), shown: Shown::When(Condition::Filled(SIDE)) };
    let distance = OpField::SketchSize(SketchSize::OffsetDistance);
    // one distance lays a dimension on every copy: the first takes its name, the others read it
    spec.fields =
        vec![named(field(DISTANCE, key!("opt-distance"), distance, kept(FIRST_DISTANCE), place), NameReach::EveryLaid)];
    // the circle of radius 10 about the origin copied 3 outwards: a second circle about the same centre, held at its
    // distance - the origin and the centre, two circles
    let ring = Counted { points: 2, lines: 0, arcs: 0, circles: 2, ..Counted::default() }.outcome();
    let mut contract = base_contract(&spec, fixture("circle-in-sketch")?, key!("tool-offset"));
    contract.picks = vec![Aim::Sheet(Point2 { x: 10.0, y: 0.0 }), Aim::Sheet(Point2 { x: 20.0, y: 0.0 })];
    contract.wrong = vec![missed_at(Point2 { x: 30.0, y: 30.0 })];
    // a distance of -3 lays the copy on the other side, inside the circle: the same two circles
    contract.typical = vec![
        FieldCase { field: DISTANCE, typical: FIRST_DISTANCE, outcome: ring.clone() },
        FieldCase { field: DISTANCE, typical: -FIRST_DISTANCE, outcome: ring.clone() },
    ];
    contract.result = ring;
    Ok(built(Offset { spec }, contract))
}

/// The tool of the module.
pub(super) fn tools() -> Vec<Result<Built, KitFault>> {
    vec![offset()]
}
