//! What the editing tools of a sketch share: the frame every one of them is held in (the open sketch checked at the
//! take, the request built over the sketch record), the spec they start from, the slots of curves and of places on
//! the sheet, what a click gives such a slot, what a held value names, the value typed in a field, and the base of a
//! contract. The one job owned here: a click on the sheet becomes a slot value, and a slot value becomes the curve,
//! the point or the place a request names, in one place for every editing tool.

use std::collections::HashSet;
use std::sync::Arc;

use qymcad_doc::{
    AnyId, ConstraintKind, EntityRec, FigureShape, Id, ItemRef, PatternRec, Refusal, SketchPointRec, SketchRec,
    ValueInput,
};
use qymcad_math::Point2;
use qymcad_math::each_once;
use qymcad_math::work::{WorkKind, did};
use qymcad_notice::Notice;
use qymcad_ops::{EndIds, OpRequest, SketchOp};
use qymcad_phrase::{Key, MessageKey, Phrase, key};
use qymcad_pick::{Hit, SketchHit, Wants};
use qymcad_raster::OverlayList;
use qymcad_select::Picked;
use qymcad_tool::{
    After, AfterApply, Back, BoxCancel, BoxKeyboard, BoxLayout, BoxPlace, Derived, Draft, Editing, Ends, FactKey,
    FieldAnchor, FieldDefault, FieldKey, FieldSpec, FieldValue, FixtureRef, Flow, Follow, HitAnswer, Made, Memo,
    ModeKey, NameReach, Naming, Need, OpField, OpKind, OptionWords, Outcome, Pick, PressAnswer, PressKey, PreviewKind,
    Product, ProductKind, Remember, ReopenTarget, Reset, SaidHeld, SheetPoint, Shown, SlotKey, SlotSpec, SlotValue,
    Takes, TakesBefore, Tool, ToolContract, ToolRead, ToolSpec, ToolStart, ToolState, Wanted, code, usual,
};

use crate::commands::head;
use crate::common::{BUDGET, open_sketch, said, sheet_point, tool_id};
use crate::names::SketchTool;
use qymcad_tool::FrameHooks;
use qymcad_tool::kit::KitFault;

/// A tool of the group with its contract, as each module builds it.
pub(super) struct Built {
    /// The tool.
    pub(super) tool: Arc<dyn Tool>,
    /// Its contract.
    pub(super) contract: ToolContract,
}

/// The spec an editing tool starts from: its id and the head of its command row; it acts as soon as its picks are
/// complete, stays in hand for the next pick, shows what the operation would make, keeps nothing, and its bar ends with
/// Close, as the bar of every tool of the released sketch in hand with no box ended. Each tool sets
/// its own slots, fields and the rest.
///
/// # Errors
///
/// The code or the article of the tool is not one.
pub(super) fn base_spec(tool: SketchTool) -> Result<ToolSpec, KitFault> {
    Ok(ToolSpec {
        id: tool_id(tool)?,
        head: head(tool)?,
        flow: Flow::Action,
        modes: Vec::new(),
        switches: Vec::new(),
        presses: Vec::new(),
        slots: Vec::new(),
        fields: Vec::new(),
        handles: Vec::new(),
        ends: Ends::Close,
        after_apply: AfterApply::Fresh,
        product: ProductKind::Operation(OpKind::Sketch),
        reopens: Vec::new(),
        remembers: Remember::Nothing,
        box_place: BoxPlace::OnSheet,
        preview: PreviewKind::OfOperation,
        layout: BoxLayout::default(),
    })
}

/// How many values a slot takes, whether it must be filled, and whether it takes the selection.
#[derive(Clone, Copy, Debug)]
pub(super) struct SlotShape {
    /// How many.
    pub(super) takes: Takes,
    /// Whether it must be filled.
    pub(super) need: Need,
    /// Whether it takes what was selected before the tool.
    pub(super) before: TakesBefore,
}

impl SlotShape {
    /// Any number of values, required, taken from the selection: the curves an edit works on.
    pub(super) const MANY_SELECTED: SlotShape =
        SlotShape { takes: Takes::Many { max: None }, need: Need::Required, before: TakesBefore::FromSelection };
    /// One value, required, clicked with the tool in hand: a place, a piece, an axis.
    pub(super) const ONE_CLICKED: SlotShape =
        SlotShape { takes: Takes::One, need: Need::Required, before: TakesBefore::Never };
}

/// A slot of a sketch tool: its ask, its readout of the count held, what it takes, shown always.
pub(super) fn slot(key: SlotKey, ask: Key, wants: Wants, shape: SlotShape) -> SlotSpec {
    SlotSpec {
        key,
        ask: MessageKey::Builtin(ask),
        readout: MessageKey::Builtin(key!("opt-selected-n")),
        wants,
        rows: Vec::new(),
        takes: shape.takes,
        need: shape.need,
        before: shape.before,
        reset: Reset::Offered,
        shown: Shown::Always,
        picks: Shown::Always,
    }
}

/// Where a field of a sketch tool stands and when it shows.
#[derive(Clone, Debug)]
pub(super) struct FieldPlace {
    /// Where it stands.
    pub(super) anchor: FieldAnchor,
    /// When it shows.
    pub(super) shown: Shown,
}

/// A value field of a sketch tool: its range is the declaration of the operation's number it fills; no name is given
/// with it unless the tool asks for one ([`named`]).
pub(super) fn field(
    key: FieldKey,
    caption: Key,
    value: OpField,
    default: FieldDefault,
    place: FieldPlace,
) -> FieldSpec {
    FieldSpec {
        key,
        caption: MessageKey::Builtin(caption),
        value: FieldValue::Op(value),
        default,
        anchor: place.anchor,
        naming: Naming::Plain,
        shown: place.shown,
    }
}

/// `field` with a name row, its name going where `reach` says: to the one number the value lays, or to every number
/// it lays, the first taking it and every other reading it.
pub(super) fn named(field: FieldSpec, reach: NameReach) -> FieldSpec {
    FieldSpec { naming: Naming::Nameable(reach), ..field }
}

/// The draft of a request of the sketch family.
pub(super) fn sketch_draft(op: SketchOp) -> Draft {
    Draft::Ready(Product::Operation(Box::new(OpRequest::Sketch(op))))
}

/// What a click gives a slot of curves: the curve and the place on it under the pointer, so a tool that cuts, breaks
/// or extends at a place knows where; the point of the sheet [`sheet_point`] finds for a click on a curve or on its
/// size caption, `None` for a click on anything else.
pub(super) fn curve_at(pick: &Pick, sketch: &SketchRec) -> Option<SlotValue> {
    sheet_point(pick, sketch)
        .filter(|point| matches!(point.on, Some(SketchHit::Curve { .. } | SketchHit::SizeCaption(_))))
        .map(SlotValue::Sheet)
}

/// The value typed in a field, or the field the draft waits for.
pub(super) fn value(state: &ToolState, field: &FieldKey) -> Result<ValueInput, Wanted> {
    state.input(field).cloned().ok_or_else(|| Wanted::Field(field.clone()))
}

/// What a click on a point of the open sketch gives a slot that takes points: the point itself.
pub(super) fn point_at(pick: &Pick, sketch: Id<SketchRec>) -> Option<SlotValue> {
    match pick.on {
        Hit::Sketch { sketch: on, hit: SketchHit::Point(point) } if on == sketch => {
            Some(SlotValue::Item(Picked::whole(ItemRef::Record(AnyId::SketchPoint(point)))))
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
    }
}

/// The point of the sketch a held value names: a point selected, or clicked.
pub(super) fn point_rec_of(value: &SlotValue) -> Option<Id<SketchPointRec>> {
    match value {
        SlotValue::Item(Picked { item: ItemRef::Record(AnyId::SketchPoint(point)), sub: _ })
        | SlotValue::Sheet(SheetPoint { on: Some(SketchHit::Point(point)), .. }) => Some(*point),
        SlotValue::Item(_) | SlotValue::Sheet(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) => {
            None
        }
    }
}

/// The place of the sheet a held value stands at, reading a selected point of the sketch where it stands.
pub(super) fn place_of(value: &SlotValue, sketch: &SketchRec) -> Option<Point2> {
    match value {
        SlotValue::Sheet(point) => Some(point.at),
        SlotValue::Item(_) => point_rec_of(value).and_then(|id| sketch.points.get(id)).map(|p| p.at),
        SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) => None,
    }
}

/// The two ends of a curve of the sketch by the rule of the operations ([`qymcad_ops::ends_of`]): a line, an arc, an
/// ellipse with a span and an open spline have them; a circle, a whole ellipse and a closed spline have none.
pub(super) fn ends_of(sketch: &SketchRec, curve: Id<EntityRec>) -> Option<EndIds> {
    qymcad_ops::ends_of(&sketch.entities.get(curve)?.kind)
}

/// THE CURVES OF THE SHAPES `start` BELONGS TO: the curves joined end to end with them by the rule of the operation's
/// corners ([`qymcad_ops::curves_ending_at`]: a spline and an ellipse arc are sides, a construction line is none),
/// `start` first. A whole circle is a shape of its own.
pub(super) fn shape_curves(sketch: &SketchRec, start: &[Id<EntityRec>]) -> Vec<Id<EntityRec>> {
    let mut shape: Vec<Id<EntityRec>> = Vec::new();
    let mut next: Vec<Id<EntityRec>> = start.iter().rev().copied().collect();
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
    shape
}

/// The end of a curve nearest a place, by where the ends stand.
pub(super) fn nearest_end(sketch: &SketchRec, curve: Id<EntityRec>, near: Point2) -> Option<Id<SketchPointRec>> {
    let ends = ends_of(sketch, curve)?;
    let start = sketch.points.get(ends.start)?.at;
    let end = sketch.points.get(ends.end)?.at;
    Some(if start.distance(near) <= end.distance(near) { ends.start } else { ends.end })
}

/// The hooks of an editing tool that are its own; the frame ([`Framed`]) answers the rest the same way for every one:
/// the take refused outside an open sketch, the request built over the record of the open sketch, the words and the
/// inputs of the plate worked out over it. By default the bar's presses pass, nothing follows the pointer and Esc
/// releases the last pick.
pub(super) trait EditHooks: Send + Sync {
    /// The spec.
    fn spec(&self) -> &ToolSpec;

    /// What a click does; most tools take it by the wishes of their slots.
    fn hit(&self, state: &ToolState, pick: &Pick, sketch: &SketchRec) -> HitAnswer;

    /// The request over the record of the open sketch.
    fn request(&self, state: &ToolState, sketch: &SketchRec, read: &ToolRead<'_>) -> Draft;

    /// The state the tool is taken with inside the open sketch; most tools take the selection into their slots.
    ///
    /// # Errors
    ///
    /// Why the tool cannot be taken now (a paste with nothing on the clipboard).
    fn start(&self, start: &ToolStart, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        Ok(usual::start_from_selection(self.spec(), start))
    }

    /// The words on the plate the state gives over the record of the open sketch (how many corners a set holds, the
    /// joints passed over, a curve the tool cannot take); none for most tools.
    fn says(&self, _state: &ToolState, _sketch: &SketchRec) -> Vec<Notice> {
        Vec::new()
    }

    /// The words the bar or the box gives what a slot holds, in place of the count of its values (how many corners a
    /// set cuts, said at the foot of the corner box); none for most tools.
    fn readouts(&self, _state: &ToolState, _sketch: &SketchRec) -> Vec<OptionWords> {
        Vec::new()
    }

    /// The words said once on the status line when the draft of the state makes a step (a pattern made or updated, a
    /// paste landed, what a delete took away); none for most tools.
    fn done(&self, _state: &ToolState, _sketch: &SketchRec, _read: &ToolRead<'_>) -> Option<Notice> {
        None
    }

    /// The words said once on the status line when Esc or Cancel puts the tool down (a pattern, a copy waiting for its
    /// base point let go); none for most tools.
    fn cancelled(&self) -> Option<Notice> {
        None
    }

    /// The words said once on the status line when the button the bar ends with puts the tool down, in place of
    /// [`EditHooks::cancelled`]; none: the button says what Esc says.
    fn closed(&self) -> Option<Notice> {
        None
    }

    /// What Cancel of the tool's box does; the step back Esc takes for most tools.
    fn box_cancel(&self) -> BoxCancel {
        BoxCancel::StepBack
    }

    /// Where the keyboard goes when the tool's box comes up ([`Tool::keyboard_at_box`]); where it was for most tools.
    fn keyboard_at_box(&self) -> BoxKeyboard {
        BoxKeyboard::Stays
    }

    /// The groups whose way chosen makes the tool's box come up anew ([`Derived::box_anew_on`]); none for most tools.
    fn box_anew_on(&self) -> Vec<ModeKey> {
        Vec::new()
    }

    /// The words said in place of what the step came to when the constraints held what it carried (a move, a turn);
    /// none for most tools.
    fn held(&self, _state: &ToolState, _sketch: &SketchRec, _read: &ToolRead<'_>) -> Option<SaidHeld> {
        None
    }

    /// The state reopened on a record; refused by a tool that reopens nothing.
    fn reopen(&self, target: &ReopenTarget, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        crate::common::reopens_no_record(target)
    }

    /// What follows the pointer over the record of the open sketch: a ghost of what a click would make, or the state
    /// the pointer moves the tool to (the side of an offset, the place Enter lengthens a curve to, the trail of a
    /// fence); nothing for most tools.
    fn pointer(&self, _state: &ToolState, _at: &Pick, _sketch: &SketchRec, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    /// The inputs drawn over the view while the tool is in hand (the corners of a set, the copy of an offset whose side
    /// a click fixed); none for most tools.
    fn inputs(&self, _state: &ToolState, _sketch: &SketchRec, _read: &ToolRead<'_>) -> OverlayList {
        OverlayList::new()
    }

    /// What Esc steps back: by default the last pick.
    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(self.spec(), state)
    }

    /// What a one-shot button of the bar does: by default nothing.
    fn pressed(&self, _state: &ToolState, _press: &PressKey) -> PressAnswer {
        PressAnswer::Pass
    }

    /// The hooks the frame asks with an answer by default ([`FrameHooks`]); `None`, as most tools answer: every
    /// default.
    fn frame(&self) -> Option<&dyn FrameHooks> {
        None
    }
}

/// An editing tool held in the frame every editing tool shares.
pub(super) struct Framed<T: EditHooks> {
    /// Its own hooks.
    pub(super) hooks: T,
}

impl<T: EditHooks> Framed<T> {
    /// The record of the open sketch.
    fn sketch<'a>(read: &ToolRead<'a>) -> Option<&'a SketchRec> {
        read.doc.sketch(read.sketch?)
    }
}

impl<T: EditHooks> Tool for Framed<T> {
    fn spec(&self) -> &ToolSpec {
        self.hooks.spec()
    }

    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        open_sketch(read)?;
        self.hooks.start(start, read)
    }

    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        match Self::sketch(read) {
            Some(sketch) => self.hooks.hit(state, pick, sketch),
            None => HitAnswer::Refuse(said(Phrase::new(key!("sk-tool-outside-sketch")))),
        }
    }

    fn pressed(&self, state: &ToolState, press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        self.hooks.pressed(state, press)
    }

    fn pointer(&self, state: &ToolState, at: &Pick, read: &ToolRead<'_>) -> Follow {
        match Self::sketch(read) {
            Some(sketch) => self.hooks.pointer(state, at, sketch, read),
            None => Follow::Nothing,
        }
    }

    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let Some(sketch) = Self::sketch(read) else { return Derived::default() };
        Derived {
            says: self.hooks.says(state, sketch),
            words: self.hooks.readouts(state, sketch),
            inputs: self.hooks.inputs(state, sketch, read),
            said_done: self.hooks.done(state, sketch, read),
            said_cancelled: self.hooks.cancelled(),
            said_closed: self.hooks.closed(),
            box_cancel: self.hooks.box_cancel(),
            box_anew_on: self.hooks.box_anew_on(),
            said_held: self.hooks.held(state, sketch, read),
            ..Derived::default()
        }
    }

    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let spec = self.hooks.spec();
        if let Err(wanted) = usual::inputs(spec, state) {
            return Draft::Waiting(wanted);
        }
        match (Self::sketch(read), spec.slots.first()) {
            (Some(sketch), _) => self.hooks.request(state, sketch, read),
            // every editing tool has a slot; with no sketch open it waits for the first, as the take refused
            (None, Some(first)) => Draft::Waiting(Wanted::Slot(first.key.clone())),
            (None, None) => Draft::Ready(Product::Nothing),
        }
    }

    fn back(&self, state: &ToolState) -> Back {
        self.hooks.back(state)
    }

    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        self.hooks.reopen(target, read)
    }

    fn hooks(&self) -> Option<&dyn FrameHooks> {
        self.hooks.frame()
    }

    fn keyboard_at_box(&self) -> BoxKeyboard {
        self.hooks.keyboard_at_box()
    }
}

/// What a cut of corners made says: how many corners were cut when more than one, else
/// "Done"; a cut of the corners of curves or of the whole sketch, whose count only the cut finds, says nothing.
pub(super) fn corners_done(draft: &Draft) -> Option<Notice> {
    let Draft::Ready(Product::Operation(request)) = draft else { return None };
    let OpRequest::Sketch(SketchOp::Corner(cut)) = &**request else { return None };
    let count = match &cut.corners {
        qymcad_ops::CornerSet::Set { points, crossings } => points.len() + crossings.len(),
        qymcad_ops::CornerSet::Vertex(_) | qymcad_ops::CornerSet::Pair { .. } => 1,
        qymcad_ops::CornerSet::Curves(_) | qymcad_ops::CornerSet::All => return None,
    };
    Some(crate::common::told(if count > 1 {
        Phrase::new(key!("sk-filleted-n")).with("n", qymcad_phrase::Arg::count(count))
    } else {
        Phrase::new(key!("sk-done"))
    }))
}

/// A tool built: its hooks in the frame, with its contract.
pub(super) fn built<T: EditHooks + 'static>(hooks: T, contract: ToolContract) -> Built {
    Built { tool: Arc::new(Framed { hooks }), contract }
}

/// The contract every editing tool starts from: the fixture, one undo step of the operation's own name, nothing
/// upstream or downstream (a sketch edit puts no node), the budget. Each tool sets its clicks, values and outcome.
pub(super) fn base_contract(spec: &ToolSpec, fixture: FixtureRef, undo: Key) -> ToolContract {
    ToolContract {
        taken: qymcad_tool::TakenBy::Command,
        fixtures: Vec::new(),
        items: Vec::new(),
        sequences: Vec::new(),
        reopened: Vec::new(),
        switches: Vec::new(),
        tool: spec.id.clone(),
        fixture,
        picks: Vec::new(),
        wrong: Vec::new(),
        typical: Vec::new(),
        words: Vec::new(),
        modes: Vec::new(),
        result: Outcome::Unchanged,
        node: None,
        undo: Some(MessageKey::Builtin(undo)),
        undo_steps: 1,
        kernel_refusal: None,
        upstream: None,
        dependency: None,
        contexts: Vec::new(),
        curves: Vec::new(),
        budget: BUDGET,
        skips: Vec::new(),
    }
}

/// What an editing tool keeps about the pointer: the mark of what the place means, as a fact of its state (so a
/// condition of its spec can read it), and the place, as the numbers of its own record ([`Memo::of_numbers`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mark {
    /// A fence is being dragged: its draft waits for the release.
    Dragging,
    /// The pointer stands here: a curve is lengthened toward it on Enter, an offset goes to its side.
    Pointer,
    /// A corner with more than one side to give follows the pointer, not fixed by a click yet.
    Following,
    /// The side of a corner was fixed here by a click.
    Fixed,
}

/// Every mark, in the order they are looked for.
const MARKS: [Mark; 4] = [Mark::Dragging, Mark::Pointer, Mark::Following, Mark::Fixed];

impl Mark {
    /// The fact of the mark in the state.
    pub(super) const fn fact(self) -> FactKey {
        match self {
            Mark::Dragging => FactKey::of(code!("dragging")),
            Mark::Pointer => FactKey::of(code!("pointer")),
            Mark::Following => FactKey::of(code!("following")),
            Mark::Fixed => FactKey::of(code!("fixed")),
        }
    }
}

/// The state with `mark` and the place `at` kept, every other mark let go.
pub(super) fn marked(state: &ToolState, mark: Mark, at: Point2) -> ToolState {
    let mut next = unmarked(state);
    next.facts.insert(mark.fact());
    next.memo = Memo::of_numbers(&[at.x, at.y]);
    next
}

/// The state marked `mark` at `at`, with `reach` kept beside the place: how near a curve the pointer stood on it, at
/// the zoom it stood at, so Enter finds the curve under the pointer as a click there would.
pub(super) fn marked_within(state: &ToolState, mark: Mark, at: Point2, reach: f64) -> ToolState {
    let mut next = marked(state, mark, at);
    next.memo = Memo::of_numbers(&[at.x, at.y, reach]);
    next
}

/// The reach kept beside the place under `mark` ([`marked_within`]).
pub(super) fn kept_reach(state: &ToolState, mark: Mark) -> Option<f64> {
    if mark_of(state) != Some(mark) {
        return None;
    }
    match state.memo.numbers()[..] {
        [_, _, reach] => Some(reach),
        _ => None,
    }
}

/// The state with no mark and no place kept.
pub(super) fn unmarked(state: &ToolState) -> ToolState {
    let mut next = state.clone();
    for mark in MARKS {
        next.facts.remove(&mark.fact());
    }
    next.memo = Memo::empty();
    next
}

/// The mark the tool keeps, when it keeps one.
pub(super) fn mark_of(state: &ToolState) -> Option<Mark> {
    MARKS.into_iter().find(|mark| state.facts.contains(&mark.fact()))
}

/// The place the tool keeps under `mark`, when it keeps that mark.
pub(super) fn kept_at(state: &ToolState, mark: Mark) -> Option<Point2> {
    if mark_of(state) != Some(mark) {
        return None;
    }
    match state.memo.numbers()[..] {
        [x, y] | [x, y, _] => Some(Point2 { x, y }),
        _ => None,
    }
}

/// A default the tool keeps from its last use, `first` before any.
pub(super) fn kept(first: f64) -> FieldDefault {
    FieldDefault::Kept { first }
}

/// Whether a point stands alone in the sketch: no curve ends or turns about it, it is no point of the sketch's frame,
/// and it is not a place held on a shape - the centre of a rectangle, the middle of a line or an arc.
pub(super) fn alone(sketch: &SketchRec, point: Id<SketchPointRec>) -> bool {
    alone_in(sketch).contains(&point)
}

/// Every point standing alone in `sketch` ([`alone`]), found in one walk of it.
fn alone_in(sketch: &SketchRec) -> HashSet<Id<SketchPointRec>> {
    did(WorkKind::RecordWalked, sketch.entities.len());
    let mut points: HashSet<Id<SketchPointRec>> = sketch.lone_points().map(|point| point.id).collect();
    for constraint in sketch.constraints.iter() {
        if let ConstraintKind::Midpoint { point, .. } | ConstraintKind::MidpointOnArc { point, .. } = constraint.kind {
            points.remove(&point);
        }
    }
    for figure in sketch.figures.iter() {
        if let FigureShape::Rectangle(frame) = &figure.shape {
            points.remove(&frame.centre);
        }
    }
    points
}

/// The points among `held` that stand alone in `sketch` ([`alone`]), each once, in the order held: what a tool that
/// carries curves carries of the points chosen with them.
pub(super) fn lone_held(held: &[SlotValue], sketch: &SketchRec) -> Vec<Id<SketchPointRec>> {
    let mut points = each_once(held.iter().filter_map(point_rec_of));
    if !points.is_empty() {
        let alone = alone_in(sketch);
        points.retain(|point| alone.contains(point));
    }
    points
}

/// A point standing alone ([`alone`]) of the open sketch under a click: what a tool that carries curves takes of a
/// point clicked; `None` for a click on no point or on a point a curve ends or turns about.
pub(super) fn lone_point_at(pick: &Pick, sketch: &SketchRec) -> Option<SlotValue> {
    point_at(pick, sketch.id).filter(|value| point_rec_of(value).is_some_and(|p| alone(sketch, p)))
}

/// A pattern or a mirror a double click reopened, with its sketch.
pub(super) struct Reopened<'a> {
    /// The sketch it stands in.
    pub(super) sketch: &'a SketchRec,
    /// The record.
    pub(super) pattern: &'a PatternRec,
}

/// THE PATTERN OR THE MIRROR A DOUBLE CLICK REOPENS, by its record, by any copy it laid, or by a curve or a point of
/// its source, as [`qymcad_tool::SketchReopen::of`] hands it to its tool; refused as gone when the record is no longer
/// there.
pub(super) fn reopened_pattern<'a>(target: &ReopenTarget, read: &'a ToolRead<'_>) -> Result<Reopened<'a>, Refusal> {
    let Some(record) = target.record() else { return Err(target.gone()) };
    let gone = || Refusal::gone(record);
    let sketch = read.doc.sketch_of(record).and_then(|s| read.doc.sketch(s)).ok_or_else(gone)?;
    let found = sketch.pattern_of(record);
    Ok(Reopened { sketch, pattern: found.ok_or_else(gone)? })
}

/// What a pattern or a mirror copies, as the slot of what is copied holds it: its curves, then its points standing
/// alone, each whole, those `sketch` still holds.
pub(super) fn source_values(pattern: &PatternRec, sketch: &SketchRec) -> Vec<SlotValue> {
    let whole = |id| SlotValue::Item(Picked::whole(ItemRef::Record(id)));
    // a mirror outlives a curve of its source deleted: only what the sketch still holds is copied again
    let curves = pattern.source.iter().filter(|e| sketch.entities.contains(**e)).map(|e| whole(AnyId::Entity(*e)));
    let points = pattern.points.iter().filter(|p| sketch.points.contains(**p)).map(|p| whole(AnyId::SketchPoint(*p)));
    curves.chain(points).collect()
}

/// The pattern or the mirror a reopened tool edits; none for one being made.
pub(super) fn edited_pattern(state: &ToolState) -> Option<Id<PatternRec>> {
    match state.editing {
        Editing::SketchItem(AnyId::Pattern(pattern)) => Some(pattern),
        Editing::New
        | Editing::SketchItem(_)
        | Editing::Node(_)
        | Editing::Joint(_)
        | Editing::Relation(_)
        | Editing::CompPattern(_)
        | Editing::Connector(_)
        | Editing::Param(_)
        | Editing::Mate(_)
        | Editing::AddOn(_) => None,
    }
}
