//! The tools that cut and lengthen curves at a click: trim (a piece clicked away between its nearest crossings, or
//! every curve a fence dragged across the sheet crosses cut where it crosses: the press of the drag is the fence's
//! first end, its trail follows the pointer and cuts each curve as it reaches it, its release ends it at one undo step;
//! two clicks are never a fence),
//! extend (a curve taken, then a click past the end to lengthen, or Enter with the pointer there; or, with "both sides"
//! on, the curve taken lengthened at both ends by the next click or Enter), and break (a curve split in two where it is clicked).
//! While no fence is dragged, the piece a click on the curve under the pointer would take away is drawn over it; the
//! places a break would cut the curve under the pointer at, and the end an extension would pull with where it lands,
//! are marked there ([`break_marks`], [`extend_marks`]). Each stays in hand for the next. The one job owned here: these three tools, their specs, hooks and contracts.

use qymcad_doc::{EntityRec, Id, SketchRec};
use qymcad_math::Point2;
use qymcad_notice::Notice;
use qymcad_ops::{
    BreakAt, ExtendCurve, ExtendEnds, ExtendTill, SheetLine, SketchOp, TrimAt, TrimPath, break_marks, extend_lines,
    extend_marks, trail_crosses, trim_lines,
};
use qymcad_phrase::{Arg, MessageKey, Phrase, key};
use qymcad_pick::{SketchHit, SketchKind, WantKind};
use qymcad_tool::{
    AfterApply, Aim, Condition, Draft, Flow, Follow, Gesture, HitAnswer, Lit, Memo, ModeOutcome, Moved, Need, Pick,
    PreviewKind, Remember, SequenceCase, SequenceOutcome, SheetPoint, Shown, SlotFill, SlotHeld, SlotKey, SlotPut,
    SlotValue, SwitchCase, SwitchIs, SwitchKey, SwitchSpec, Takes, TakesBefore, ToolRead, ToolSpec, ToolState, Wanted,
    code, usual,
};

use super::corner_zone::{curve_reach, curve_under, nearest_curve};
use super::kit::{
    Built, EditHooks, Mark, SlotShape, base_contract, base_spec, built, curve_at, ends_of, kept_at, kept_reach,
    mark_of, marked, marked_within, place_of, sketch_draft, slot, unmarked,
};
use crate::common::{Counted, EmptySheet, curve_of, fixture, missed_at, pick_not_taken, pointer_on_sheet, sheet_wants};
use crate::ghost::{self, Ghost};
use crate::names::SketchTool;
use qymcad_tool::kit::KitFault;

/// The fixture of trim and break: a circle of radius 10 about the origin and a line across it from (-20, 0) to
/// (20, 0), cutting it at (-10, 0) and (10, 0).
const LINE_THROUGH_CIRCLE: &str = "line-through-circle";

/// The preview of the three tools: the marks over the sketch of what a click would do (the piece a trim takes away
/// in red, the places a break cuts at, the end an extension pulls with the curve it leaves dashed and where it lands),
/// as the released `draw_trim_preview` drew them; nothing is tried in the document before the click. The fence of trim
/// alone is laid in the document as it is dragged (`PreviewKind::InputsOrTrail`).
const MARKED: PreviewKind = PreviewKind::InputsOnly;

/// The piece of trim, the curve of extend and of break.
const CURVE: SlotKey = SlotKey::of(code!("piece"));
/// The places of a fence.
const FENCE: SlotKey = SlotKey::of(code!("fence"));
/// The curve extend lengthens.
const EXTENDED: SlotKey = SlotKey::of(code!("curve"));
/// Where the pointer stands past the end extend lengthens.
const TOWARD: SlotKey = SlotKey::of(code!("toward"));
/// Whether extend lengthens both ends of the curve, each to the next curve its way on meets.
const BOTH: SwitchKey = SwitchKey::of(code!("extend-both"));

/// Trim.
struct Trim {
    spec: ToolSpec,
}

impl Trim {
    /// The count of the pieces the fence has cut over its drag: the third number beside the place of the press while
    /// it drags, the only one once it is let go.
    fn trimmed(state: &ToolState) -> Option<f64> {
        match state.memo.numbers()[..] {
            [_, _, count] | [count] => Some(count),
            _ => None,
        }
    }

    /// The places of the fence the state holds, in the order the trail went.
    fn trail(state: &ToolState, sketch: &SketchRec) -> Vec<Point2> {
        state.values(&FENCE).iter().filter_map(|value| place_of(value, sketch)).collect()
    }

    /// The state with the place the pointer stands at added to the fence, and the pieces its step cuts added to the
    /// count of the drag, kept beside the place of the press ([`Trim::trimmed`]).
    fn trailed(state: &ToolState, pick: &Pick, sketch: &SketchRec) -> Option<ToolState> {
        let at = pointer_on_sheet(pick.at)?;
        let mut next = state.clone();
        let cut = Trim::trail(state, sketch)
            .last()
            .map_or(0, |from| qymcad_ops::step_cuts(sketch, qymcad_curve2::Segment2 { from: *from, to: at }));
        if let [x, y, ..] = state.memo.numbers()[..] {
            let count = Trim::trimmed(state).unwrap_or(0.0) + qymcad_value::real(cut);
            next.memo = Memo::of_numbers(&[x, y, count]);
        }
        let point = SheetPoint { sketch: sketch.id, at, on: None };
        next.slots.entry(FENCE).or_default().values_mut().push(SlotValue::Sheet(point));
        Some(next)
    }
}

impl EditHooks for Trim {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// A piece clicked away says "Done"; a fence says how many pieces its drag has cut so far, as the released fence
    /// told them at every frame it cut (`sk-trimmed-n`).
    fn done(&self, state: &ToolState, _sketch: &SketchRec, _read: &ToolRead<'_>) -> Option<Notice> {
        if !state.values(&CURVE).is_empty() {
            return Some(crate::common::told(Phrase::new(key!("sk-done"))));
        }
        let range = qymcad_value::CountRange { min: 1, max: u32::MAX };
        let count = Trim::trimmed(state).and_then(|count| qymcad_value::count_of(count, range))?;
        Some(crate::common::told(Phrase::new(key!("sk-trimmed-n")).with("n", Arg::count(count))))
    }

    /// The press of a drag begins a fence wherever it is, and its release ends it; a click on a curve takes that piece
    /// and lets a fence begun go; a click on empty sheet is refused: two clicks are no fence.
    fn hit(&self, state: &ToolState, pick: &Pick, sketch: &SketchRec) -> HitAnswer {
        match pick.gesture {
            Gesture::DragBegin => {
                let mut fresh = unmarked(state);
                fresh.slots.remove(&CURVE);
                fresh.slots.remove(&FENCE);
                return match (Trim::trailed(&fresh, pick, sketch), pointer_on_sheet(pick.at)) {
                    (Some(next), Some(at)) => HitAnswer::Replace(Box::new(marked(&next, Mark::Dragging, at))),
                    (Some(_) | None, _) => HitAnswer::Refuse(pick_not_taken()),
                };
            }
            Gesture::DragEnd if mark_of(state) == Some(Mark::Dragging) => {
                let ended = Trim::trailed(state, pick, sketch).unwrap_or_else(|| state.clone());
                // the mark let go, the count of the drag kept for its last words
                let mut last = unmarked(&ended);
                if let Some(count) = Trim::trimmed(&ended) {
                    last.memo = Memo::of_numbers(&[count]);
                }
                return HitAnswer::Replace(Box::new(last));
            }
            Gesture::Click | Gesture::DragStep | Gesture::DragEnd | Gesture::Rest | Gesture::Frame { .. } => {}
        }
        if let Some(piece) = curve_at(pick, sketch) {
            let mut next = unmarked(state);
            next.slots.remove(&FENCE);
            next.slots.insert(CURVE, SlotFill::of(vec![piece]));
            return HitAnswer::Replace(Box::new(next));
        }
        HitAnswer::Refuse(pick_not_taken())
    }

    /// While a fence is dragged its trail follows the pointer: each step of the drag adds the place the pointer stands
    /// at, so a curve the pointer flew across between two frames is crossed by the trail all the same. Otherwise the
    /// piece of the curve under the pointer a click would take away is drawn over it ([`trim_lines`]).
    fn pointer(&self, state: &ToolState, at: &Pick, sketch: &SketchRec, _read: &ToolRead<'_>) -> Follow {
        let dragging = mark_of(state) == Some(Mark::Dragging);
        if !dragging {
            let Some(piece) = curve_at(at, sketch) else { return Follow::Nothing };
            let (Some(entity), Some(near)) = (curve_of(&piece), place_of(&piece, sketch)) else {
                return Follow::Nothing;
            };
            let gone = trim_lines(sketch, &TrimAt { sketch: sketch.id, entity, near });
            return Follow::Ghost(ghost::lines(sketch.id, &gone, Ghost::Removed));
        }
        let next = match at.gesture {
            Gesture::DragStep => Trim::trailed(state, at, sketch),
            Gesture::Click | Gesture::DragBegin | Gesture::DragEnd | Gesture::Rest | Gesture::Frame { .. } => None,
        };
        let held = next.unwrap_or_else(|| state.clone());
        let trail = SheetLine { points: Trim::trail(&held, sketch) };
        let ghost = ghost::lines(sketch.id, &[trail], Ghost::Fence);
        Follow::Moves(Box::new(Moved { state: held, ghost }))
    }

    fn request(&self, state: &ToolState, sketch: &SketchRec, _read: &ToolRead<'_>) -> Draft {
        if let Some(piece) = state.values(&CURVE).first()
            && let Some(entity) = curve_of(piece)
            && let Some(near) = place_of(piece, sketch)
        {
            return sketch_draft(SketchOp::Trim(TrimAt { sketch: sketch.id, entity, near }));
        }
        let path = Trim::trail(state, sketch);
        // while the fence is dragged its cut is laid as soon as the trail crosses a curve, and laid again at every step
        // (`InputsOrTrail`): each curve is cut as the trail reaches it, as the released `power_trim_sweep` cut on every
        // frame of the drag, not only when the button comes up
        let dragged_clear = mark_of(state) == Some(Mark::Dragging) && !trail_crosses(sketch, &path);
        if path.len() < 2 || dragged_clear {
            let wanted = if path.is_empty() { CURVE } else { FENCE };
            return Draft::Waiting(Wanted::Slot(wanted));
        }
        sketch_draft(SketchOp::PowerTrim(TrimPath { sketch: sketch.id, path }))
    }
}

/// Trim: a piece clicked, or a fence dragged across the curves.
fn trim() -> Result<Built, KitFault> {
    let mut spec = base_spec(SketchTool::Trim)?;
    spec.preview = PreviewKind::InputsOrTrail;
    spec.after_apply = AfterApply::FreshEmpty;
    // Either the piece or the fence is wanted, never both: each is required while the other is empty and hidden
    // once the other holds a value, so the draft asks for the piece with nothing picked and for the rest of the fence
    // while it is dragged.
    let either = |takes| SlotShape { takes, need: Need::Required, before: TakesBefore::Never };
    let mut piece =
        slot(CURVE, key!("opt-trim-hint"), sheet_wants(&[SketchKind::Curve], EmptySheet::Refused), either(Takes::One));
    piece.shown = Shown::When(Condition::Empty(FENCE));
    // the fence follows a drag begun on empty sheet, which is no box of a selection while trim is in hand
    let mut fence_wants = sheet_wants(&[], EmptySheet::Taken);
    fence_wants.kinds.push(WantKind::Trail);
    let mut fence = slot(FENCE, key!("opt-trim-hint"), fence_wants, either(Takes::Many { max: None }));
    fence.shown = Shown::When(Condition::Empty(CURVE));
    spec.slots = vec![piece, fence];
    // the lower half of the circle clicked away between the two places the line crosses it: the line stays whole,
    // the upper half of the circle stays as an arc - two ends of the line, the arc's centre and its two ends
    let mut contract = base_contract(&spec, fixture(LINE_THROUGH_CIRCLE)?, key!("tool-trim"));
    contract.picks = vec![Aim::Sheet(Point2 { x: 0.0, y: -10.0 })];
    // a click on empty sheet is refused: two clicks there begin no fence
    // the sheet is a place of the trim (a fence is drawn from it), and a click there is refused: two clicks are no fence
    contract.wrong = vec![qymcad_tool::WrongAim {
        aim: Aim::Sheet(Point2 { x: 20.0, y: 20.0 }),
        refused: qymcad_tool::RefusalKind::pick_not_taken(),
    }];
    contract.sequences = vec![SequenceCase {
        fixture: None,
        mode: None,
        clicks: vec![Aim::Sheet(Point2 { x: 25.0, y: 25.0 }), Aim::Sheet(Point2 { x: -25.0, y: -25.0 })],
        outcome: SequenceOutcome::Holds(Vec::new()),
        switch: None,
    }];
    contract.result = Counted { points: 5, lines: 1, arcs: 1, circles: 0, ..Counted::default() }.outcome();
    Ok(built(Trim { spec }, contract))
}

/// Extend.
struct Extend {
    spec: ToolSpec,
}

impl EditHooks for Extend {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn done(&self, _state: &ToolState, _sketch: &SketchRec, _read: &ToolRead<'_>) -> Option<Notice> {
        Some(crate::common::told(Phrase::new(key!("sk-done"))))
    }

    /// With no curve held, the click takes the curve and holds it, whatever "Both sides" says; with one held and both
    /// sides on, a click anywhere lengthens both its ends; with one held and the switch off, the click is where the
    /// pointer points past the end to lengthen, on empty sheet or on what stands there, and the curve is lengthened.
    fn hit(&self, state: &ToolState, pick: &Pick, sketch: &SketchRec) -> HitAnswer {
        if state.values(&EXTENDED).is_empty() {
            // the curve nearest the pointer itself, a snap of the click to an end or a middle of it notwithstanding
            //
            let Some(value) = curve_under(pick, sketch).or_else(|| curve_at(pick, sketch)) else {
                return usual::fill_by_wants(&self.spec, state, pick);
            };
            let mut next = unmarked(state);
            next.slots.insert(EXTENDED, SlotFill::of(vec![value]));
            return HitAnswer::Replace(Box::new(next));
        }
        if state.lit(&BOTH) == Lit::On {
            return HitAnswer::Finish(Box::new(state.clone()));
        }
        // the place is the pointer itself, never the snap of it, and the curve under it is what it points at
        //
        let held = state.values(&EXTENDED).first().and_then(curve_of);
        match pointer_on_sheet(pick.at) {
            Some(at) => {
                let over = nearest_curve(sketch, at, curve_reach(pick), held).and_then(|found| found.on);
                let value = SlotValue::Sheet(SheetPoint { sketch: sketch.id, at, on: over });
                let mut next = state.clone();
                next.slots.insert(TOWARD, SlotFill::of(vec![value]));
                HitAnswer::Finish(Box::new(next))
            }
            None => usual::fill_by_wants(&self.spec, state, pick),
        }
    }

    /// With a curve held, the place the pointer stands at is where Enter lengthens it toward, and the preview follows,
    /// the end it pulls and where that end lands marked. With none held, the end of the curve under the pointer a
    /// click would take and pull is marked the same way.
    fn pointer(&self, state: &ToolState, at: &Pick, sketch: &SketchRec, _read: &ToolRead<'_>) -> Follow {
        let both = state.lit(&BOTH) == Lit::On;
        let ends = if both { ExtendEnds::Both } else { ExtendEnds::Nearer };
        let Some(place) = pointer_on_sheet(at.at) else { return Follow::Nothing };
        let held = state.values(&EXTENDED).first().and_then(curve_of);
        let reach = curve_reach(at);
        let marks = |entity| {
            let op = match ends {
                ExtendEnds::Nearer => aimed(sketch, entity, place, over_at(sketch, place, reach, Some(entity))),
                ExtendEnds::Both => {
                    ExtendCurve { sketch: sketch.id, entity, near: place, ends, till: ExtendTill::Next }
                }
            };
            let mut drawn = ghost::lines(sketch.id, &extend_lines(sketch, &op), Ghost::Stretched);
            drawn.items.extend(ghost::marks(sketch.id, &extend_marks(sketch, &op)).items);
            drawn
        };
        match held {
            Some(entity) if !both => Follow::Moves(Box::new(Moved {
                state: marked_within(state, Mark::Pointer, place, reach),
                ghost: marks(entity),
            })),
            // both ends of the curve held, wherever the pointer stands
            Some(entity) => Follow::Ghost(marks(entity)),
            None => match curve_at(at, sketch).as_ref().and_then(curve_of) {
                Some(entity) => Follow::Ghost(marks(entity)),
                None => Follow::Nothing,
            },
        }
    }

    fn request(&self, state: &ToolState, sketch: &SketchRec, _read: &ToolRead<'_>) -> Draft {
        let Some(taken) = state.values(&EXTENDED).first() else { return Draft::Waiting(Wanted::Slot(EXTENDED)) };
        let Some(entity) = curve_of(taken) else { return Draft::Waiting(Wanted::Slot(EXTENDED)) };
        if state.lit(&BOTH) == Lit::On {
            // both ends move, so the place only names the curve: a curve selected before the tool, with no click on
            // it, is named by its first end
            let first_end = || ends_of(sketch, entity).and_then(|ends| sketch.points.get(ends.start)).map(|p| p.at);
            let Some(near) = place_of(taken, sketch).or_else(first_end) else {
                return Draft::Waiting(Wanted::Slot(EXTENDED));
            };
            return sketch_draft(SketchOp::Extend(ExtendCurve {
                sketch: sketch.id,
                entity,
                near,
                ends: ExtendEnds::Both,
                till: ExtendTill::Next,
            }));
        }
        let clicked = state.values(&TOWARD).first().and_then(|value| {
            let SlotValue::Sheet(point) = value else { return None };
            let over = curve_hit(point.on);
            Some(aimed(sketch, entity, point.at, over))
        });
        let pointed = || {
            let at = kept_at(state, Mark::Pointer)?;
            let over = kept_reach(state, Mark::Pointer).and_then(|reach| over_at(sketch, at, reach, Some(entity)));
            Some(aimed(sketch, entity, at, over))
        };
        match clicked.or_else(pointed) {
            Some(op) => sketch_draft(SketchOp::Extend(op)),
            None => Draft::Waiting(Wanted::Slot(TOWARD)),
        }
    }
}

/// The curve of the sketch under the pointer at `at`, within `reach` of it, the curve extended left out.
fn over_at(sketch: &SketchRec, at: Point2, reach: f64, held: Option<Id<EntityRec>>) -> Option<Id<EntityRec>> {
    curve_hit(nearest_curve(sketch, at, reach, held)?.on)
}

/// The curve a hit of the sheet stands on, when it is a curve.
fn curve_hit(hit: Option<SketchHit>) -> Option<Id<EntityRec>> {
    let Some(SketchHit::Curve { curve, .. }) = hit else { return None };
    Some(curve)
}

/// THE EXTENSION ASKED with the pointer at `at` over the curve `over`: the end of `entity` whose way on meets the curve
/// under the pointer, the second end tried first, goes to that curve; else the end nearer the pointer goes to the next
/// curve its way meets. The place is the pointer, never a snap of it:
/// snapped, a click near an end of another curve aimed at that end and lengthened the curve's other end.
fn aimed(sketch: &SketchRec, entity: Id<EntityRec>, at: Point2, over: Option<Id<EntityRec>>) -> ExtendCurve {
    let plain = ExtendCurve { sketch: sketch.id, entity, near: at, ends: ExtendEnds::Nearer, till: ExtendTill::Next };
    let Some(over) = over else { return plain };
    let ends = sketch.entities.get(entity).and_then(|record| sketch.curve(record)).and_then(|curve| curve.ends());
    let Some(ends) = ends else { return plain };
    [ends.end, ends.start]
        .into_iter()
        .map(|near| ExtendCurve { near, till: ExtendTill::Curve(over), ..plain })
        .find(|toward| !extend_lines(sketch, toward).is_empty())
        .unwrap_or(plain)
}

/// Extend: the curve taken (or selected before), then a click past the end to lengthen, or Enter with the pointer
/// there; with both sides on, the curve alone, lengthened at both ends. The switch is kept for the next take.
fn extend() -> Result<Built, KitFault> {
    let mut spec = base_spec(SketchTool::Extend)?;
    spec.preview = MARKED;
    spec.after_apply = AfterApply::FreshEmpty;
    // a click finishes it ([`HitAnswer::Finish`]); Enter lays the extension toward the pointer, which the pointer
    // alone must never do
    spec.flow = Flow::Command;
    spec.remembers = Remember::ModesAndFields;
    spec.switches = vec![SwitchSpec {
        look: qymcad_tool::SwitchLook::Tick,
        key: BOTH,
        word: MessageKey::Builtin(key!("opt-extend-both")),
        default: Lit::Off,
        shown: Shown::Always,
        hint: Some(MessageKey::Builtin(key!("opt-extend-both-hint"))),
    }];
    let curve = SlotShape { takes: Takes::One, need: Need::Required, before: TakesBefore::FromSelection };
    let toward_shape = SlotShape { takes: Takes::One, need: Need::Optional, before: TakesBefore::Never };
    let toward = sheet_wants(&[SketchKind::Curve, SketchKind::Point], EmptySheet::Taken);
    let mut toward = slot(TOWARD, key!("opt-extend-to-hint"), toward, toward_shape);
    // the place past the end is asked only once a curve is held: shown before, its points joined the wishes of the
    // click that takes the curve, and a click near the end of a line took the end point as the place
    toward.shown = Shown::When(Condition::All(vec![
        Condition::Switch(SwitchIs { key: BOTH, is: Lit::Off }),
        Condition::Filled(EXTENDED),
    ]));
    spec.slots = vec![
        slot(EXTENDED, key!("opt-extend-hint"), sheet_wants(&[SketchKind::Curve], EmptySheet::Refused), curve),
        toward,
    ];
    // the line that stops at x = 20 lengthened to the line standing across its way at x = 30: nothing is added or
    // taken away, the end moves
    let mut contract = base_contract(&spec, fixture("line-short-of-line")?, key!("tool-extend"));
    // the line is clicked nearer its end at x = 20 than its start, clear of the end point: at (18, 0) the end point
    // stands within the reach of a click, and a click with nothing in hand there selects the point, which extend does
    // not take; at its middle both ends are as near, and the end pulled is the start
    contract.picks = vec![Aim::Sheet(Point2 { x: 14.0, y: 0.0 }), Aim::Sheet(Point2 { x: 25.0, y: 3.0 })];
    contract.wrong = vec![missed_at(Point2 { x: 10.0, y: 30.0 })];
    // the line of 20 lengthened to 30 beside the upright line of 40: no count but the summed length tells the line
    // lengthened from the line left as it was
    let lengthened =
        Counted { points: 4, lines: 2, arcs: 0, circles: 0, line_length: Some(70.0), ..Counted::default() }.outcome();
    // both sides on: the line taken by the first click is held, and the second click, wherever it stands, lengthens
    // it to (30, 0); its other end meets nothing and stays
    contract.switches = vec![SwitchCase {
        mode: None,
        switch: SwitchIs { key: BOTH, is: Lit::On },
        outcome: ModeOutcome::Builds(lengthened.clone()),
    }];
    // the curve taken alone holds it, waiting for where to lengthen it
    contract.sequences = vec![SequenceCase {
        fixture: None,
        mode: None,
        clicks: vec![Aim::Sheet(Point2 { x: 18.0, y: 0.0 })],
        outcome: SequenceOutcome::Holds(vec![SlotHeld { slot: EXTENDED, count: 1 }]),
        switch: None,
    }];
    contract.result = lengthened;
    Ok(built(Extend { spec }, contract))
}

/// Break.
struct Break {
    spec: ToolSpec,
}

impl EditHooks for Break {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn done(&self, _state: &ToolState, _sketch: &SketchRec, _read: &ToolRead<'_>) -> Option<Notice> {
        Some(crate::common::told(Phrase::new(key!("sk-done"))))
    }

    fn hit(&self, state: &ToolState, pick: &Pick, sketch: &SketchRec) -> HitAnswer {
        match curve_at(pick, sketch) {
            Some(value) => HitAnswer::Fill(SlotPut { slot: CURVE, value }),
            None => usual::fill_by_wants(&self.spec, state, pick),
        }
    }

    /// The places a click on the curve under the pointer would break it at are marked there ([`break_marks`]).
    fn pointer(&self, _state: &ToolState, at: &Pick, sketch: &SketchRec, _read: &ToolRead<'_>) -> Follow {
        let Some(piece) = curve_at(at, sketch) else { return Follow::Nothing };
        let (Some(entity), Some(place)) = (curve_of(&piece), place_of(&piece, sketch)) else {
            return Follow::Nothing;
        };
        let op = BreakAt { sketch: sketch.id, entity, at: place };
        Follow::Ghost(ghost::marks(sketch.id, &break_marks(sketch, &op)))
    }

    fn request(&self, state: &ToolState, sketch: &SketchRec, _read: &ToolRead<'_>) -> Draft {
        let Some(value) = state.values(&CURVE).first() else { return Draft::Waiting(Wanted::Slot(CURVE)) };
        match (curve_of(value), place_of(value, sketch)) {
            (Some(entity), Some(at)) => sketch_draft(SketchOp::Break(BreakAt { sketch: sketch.id, entity, at })),
            (Some(_) | None, _) => Draft::Waiting(Wanted::Slot(CURVE)),
        }
    }
}

/// Break: a curve clicked is split there.
fn break_tool() -> Result<Built, KitFault> {
    let mut spec = base_spec(SketchTool::Break)?;
    spec.preview = MARKED;
    spec.after_apply = AfterApply::FreshEmpty;
    let curves = sheet_wants(&[SketchKind::Curve], EmptySheet::Refused);
    spec.slots = vec![slot(CURVE, key!("opt-break-hint"), curves, SlotShape::ONE_CLICKED)];
    // the line split at x = 15: two lines meet at the new point, the circle stays - the line's two ends, the new
    // point and the circle's centre
    let mut contract = base_contract(&spec, fixture(LINE_THROUGH_CIRCLE)?, key!("tool-break"));
    contract.picks = vec![Aim::Sheet(Point2 { x: 15.0, y: 0.0 })];
    contract.wrong = vec![missed_at(Point2 { x: 30.0, y: 30.0 })];
    contract.result = Counted { points: 4, lines: 2, arcs: 0, circles: 1, ..Counted::default() }.outcome();
    Ok(built(Break { spec }, contract))
}

/// The three tools of the module.
pub(super) fn tools() -> Vec<Result<Built, KitFault>> {
    vec![trim(), extend(), break_tool()]
}
