//! Fillet all corners: a shape clicked or selected, every corner of it rounded by one radius, the corners drawn as
//! the radius would round them.

use super::{
    Aim, Built, Condition, CornerCut, CornerSet, CornerTool, Counted, Draft, EditHooks, EmptySheet, Ends, EntityRec,
    FIRST_SIZE, FieldAnchor, FieldCase, FieldPlace, Ghost, HitAnswer, Id, KitFault, OverlayList, Pick, Point2, RADIUS,
    Remember, SHAPE, Shown, SketchKind, SketchOp, SketchPointRec, SketchRec, SketchSize, SketchTool, SlotFill,
    SlotShape, ToolRead, ToolSpec, ToolState, Wanted, base_contract, base_spec, built, corner_lines, curve_at, curves,
    ends_of, field, fixture, ghost, kept, key, named, sheet_wants, size, sketch_draft, slot, usual, value,
};
use crate::common::{said, told};
use qymcad_doc::Refusal;
use qymcad_notice::Notice;
use qymcad_phrase::{Arg, MessageKey, Phrase};
use qymcad_tool::FrameHooks;
use qymcad_tool::{BoxKeyboard, NameReach, OptionWords, RefusalKind, WrongAim};

/// Fillet all corners.
struct FilletAll {
    spec: ToolSpec,
}

impl EditHooks for FilletAll {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn keyboard_at_box(&self) -> BoxKeyboard {
        super::CORNER_KEYBOARD
    }

    fn back(&self, state: &ToolState) -> qymcad_tool::Back {
        super::corner_back(&self.spec, state)
    }

    fn done(&self, state: &ToolState, sketch: &SketchRec, read: &ToolRead<'_>) -> Option<Notice> {
        super::super::kit::corners_done(&self.request(state, sketch, read))
    }

    /// Esc or Cancel lets the tool go in words.
    fn cancelled(&self) -> Option<Notice> {
        Some(told(Phrase::new(key!("in-fillet-all-cancelled"))))
    }

    /// A click on a curve takes the shape it belongs to, in place of the one held.
    fn hit(&self, state: &ToolState, pick: &Pick, sketch: &SketchRec) -> HitAnswer {
        let Some(value) = curve_at(pick, sketch) else { return usual::fill_by_wants(&self.spec, state, pick) };
        let mut next = state.clone();
        next.slots.insert(SHAPE, SlotFill { values: vec![value] });
        HitAnswer::Replace(Box::new(next))
    }

    fn request(&self, state: &ToolState, sketch: &SketchRec, _read: &ToolRead<'_>) -> Draft {
        match FilletAll::cut(state, sketch) {
            Ok(cut) => sketch_draft(SketchOp::Corner(cut)),
            Err(wanted) => Draft::Waiting(wanted),
        }
    }

    /// Every corner of the shape as the radius would round it, drawn in the colour of what is fixed.
    fn inputs(&self, state: &ToolState, sketch: &SketchRec, read: &ToolRead<'_>) -> OverlayList {
        match FilletAll::cut(state, sketch) {
            Ok(cut) => ghost::corners(sketch.id, &corner_lines(read.doc, sketch, &cut), Ghost::Fixed),
            Err(_) => OverlayList::new(),
        }
    }

    /// How many corners the shape held has, said in the box under the radius, as the released box counted its set
    /// ("Corners in the set: 4 (Enter rounds them all together)").
    fn readouts(&self, state: &ToolState, sketch: &SketchRec) -> Vec<OptionWords> {
        let corners = shape_corners(sketch, &curves(state.values(&SHAPE))).len();
        if corners == 0 {
            return Vec::new();
        }
        let naming = usual::SlotNaming { slot: SHAPE, words: key!("sk-corner-set-n"), arg: "n" };
        usual::slot_readout(state, &naming, Some(Arg::count(corners))).into_iter().collect()
    }

    fn frame(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for FilletAll {
    /// A click off every shape is refused in the tool's own words.
    fn missed(&self, _state: &ToolState) -> Option<Refusal> {
        Some(said(Phrase::new(key!("sk-click-shape-line"))))
    }
}

/// The words of a click off every shape.
impl FilletAll {
    /// The cut of every corner of the shape held by the radius typed, or what it waits for.
    fn cut(state: &ToolState, sketch: &SketchRec) -> Result<CornerCut, Wanted> {
        let corners = shape_corners(sketch, &curves(state.values(&SHAPE)));
        if corners.is_empty() {
            return Err(Wanted::Slot(SHAPE));
        }
        let radius = value(state, &RADIUS)?;
        Ok(CornerCut {
            sketch: sketch.id,
            corners: CornerSet::Set { points: corners, crossings: Vec::new() },
            tool: CornerTool::Fillet { radius },
        })
    }
}

/// The corners of the shapes the curves belong to: the curves joined end to end with them by the rule of the
/// operation's corners ([`qymcad_ops::curves_ending_at`]: a spline and an ellipse arc are sides, a construction line is
/// none), and every point where two of those curves meet. A point where three or more curves end is no corner of one
/// shape.
fn shape_corners(sketch: &SketchRec, start: &[Id<EntityRec>]) -> Vec<Id<SketchPointRec>> {
    let mut shape: Vec<Id<EntityRec>> = Vec::new();
    let mut next: Vec<Id<EntityRec>> = start.to_vec();
    while let Some(curve) = next.pop() {
        if shape.contains(&curve) {
            continue;
        }
        shape.push(curve);
        let Some(ends) = ends_of(sketch, curve) else { continue };
        for end in [ends.start, ends.end] {
            next.extend(qymcad_ops::curves_ending_at(sketch, end).into_iter().filter(|other| !shape.contains(other)));
        }
    }
    let mut corners = Vec::new();
    for curve in &shape {
        let Some(ends) = ends_of(sketch, *curve) else { continue };
        for end in [ends.start, ends.end] {
            let meeting = shape.iter().filter(|c| ends_of(sketch, **c).is_some_and(|e| e.has(end))).count();
            if meeting == 2 && !corners.contains(&end) {
                corners.push(end);
            }
        }
    }
    corners
}

/// Fillet all corners: a shape clicked or selected, one radius for every corner of it.
pub(super) fn fillet_all() -> Result<Built, KitFault> {
    let mut spec = base_spec(SketchTool::FilletAll)?;
    // the corners of the shape are drawn over the sketch with the cut the radius makes, as the corner tools draw
    // theirs; nothing is tried in the document before Enter
    spec.preview = qymcad_tool::PreviewKind::InputsOnly;
    spec.flow = qymcad_tool::Flow::Command;
    // its bar ends with Close alone, its box at the shape with Apply and Cancel
    spec.ends = Ends::Close;
    spec.remembers = Remember::ModesAndFields;
    spec.box_place = qymcad_tool::BoxPlace::BySlot(SHAPE);
    spec.layout.foot = vec![qymcad_tool::BoxOption::Readout(SHAPE)];
    let wants = sheet_wants(&[SketchKind::Curve], EmptySheet::Refused);
    spec.slots = vec![slot(SHAPE, key!("g-fillet-all-hint"), wants, SlotShape::MANY_SELECTED)];
    let place = FieldPlace { anchor: FieldAnchor::AtSlot(SHAPE), shown: Shown::When(Condition::Filled(SHAPE)) };
    let radius = size(SketchSize::FilletRadius);
    spec.fields =
        vec![named(field(RADIUS, key!("sk-r-all-corners"), radius, kept(FIRST_SIZE), place), NameReach::EveryLaid)];
    // the 40 x 30 rectangle rounded 3 at its four corners: each corner kept, with two ends of its arc and its centre,
    // and the centre point of the rectangle as it was - seventeen points
    let rounded = Counted { points: 17, lines: 4, arcs: 4, circles: 0, ..Counted::default() }.outcome();
    let mut contract = base_contract(&spec, fixture("rectangle-in-sketch")?, key!("tool-fillet"));
    contract.picks = vec![Aim::Sheet(Point2 { x: 20.0, y: 0.0 })];
    // a click on the centre point of the rectangle is off every shape
    let off = RefusalKind::Said(MessageKey::Builtin(key!("sk-click-shape-line")));
    contract.wrong = vec![WrongAim { aim: Aim::Sheet(Point2 { x: 20.0, y: 15.0 }), refused: off }];
    contract.typical = vec![FieldCase { field: RADIUS, typical: FIRST_SIZE, outcome: rounded.clone() }];
    contract.result = rounded;
    Ok(built(FilletAll { spec }, contract))
}
