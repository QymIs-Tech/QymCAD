//! The geometry of the open sketch dragged with nothing in hand: a press on a point and a drag moves the point, a press
//! on a curve that is selected, or on a point all the curves of which are, moves everything selected, a press on a
//! curve not selected takes nothing and the drag moves the sheet, a press on a text or a note moves it, a press on the
//! tangent handle of a spline picked turns the tangent of its node. The drag is laid in the document itself frame by
//! frame through a gesture of the session ([`qymcad_tool::PreviewKind::Gesture`]), so the solver carries what is tied
//! to the points dragged as the pointer moves: a free point follows the pointer, a point its constraints hold moves as
//! far as they let it. The release writes one undo step; Esc during the drag gives everything back.
//!
//! What a press takes is what was pressed on, read once at the press: the viewport decides a press is a drag once the
//! pointer has gone 6 px from it, and a point is taken within 8 px. Looked for under the pointer at that moment, the
//! grab depended on the speed of the hand: at 3 px a frame the drag was decided at 8.5 px and the point was missed.
//!
//! Not taken into hand at all: the points the sketch holds where they stand - the points of its frame, a point pinned
//! by a fix (a pin carries no coordinates, it holds the point where it is, so a pinned point dragged would carry its
//! pin with it), the points of a projection that follows its body (laid again from the body at every rebuild, a drag
//! of one would be undone at the first rebuild). A shape with every point held stays and says so.
//!
//! A point dragged goes where the cursor snaps, and does not snap to itself nor to what goes with it: the points the
//! drag moves are told to the snap of the sheet ([`qymcad_tool::Derived::moving`]), the points a held point carries
//! among them (the corners of a rectangle led by its centre). Their own places, and the curves that stand on them,
//! stood within reach until the hand was 9 px away: a point led at 3 px a frame stuck, moved in jerks and was let go
//! short - measured, 1 mm short of a 7 mm drag; the middle of a rectangle's own diagonal caught its centre, and a
//! rectangle led 6 mm by its centre in 8 frames came 4.5.
//!
//! The one job owned here: the drag tool of the sketch, its spec, hooks and contract, and the press of the view that
//! takes it.

use std::collections::HashSet;
use std::sync::Arc;

use qymcad_doc::{
    AnyId, ConstraintKind, EntityKind, EntityRec, Id, ItemRef, NoteRec, Refusal, SketchPointRec, SketchRec, TextRec,
};
use qymcad_math::Point2;
use qymcad_ops::{DragPoints, ItemTransform, MoveNote, NodeTangent, OpRequest, SketchOp, TangentGiven, TransformItems};
use qymcad_phrase::{MessageKey, Phrase, key};
use qymcad_pick::{Hit, SketchHit, SketchKind};
use qymcad_select::Picked;
use qymcad_tool::{
    After, AfterApply, Aim, Back, BodyGrab, BoxLayout, BoxPlace, CurveCase, CurveKind, Derived, Draft, Ends, Flow,
    Follow, Gesture, GrabBy, GrabHands, HitAnswer, IconId, IconRef, Made, Memo, ModeOutcome, Moved, Need, OpKind, Pick,
    PressAnswer, PressKey, PreviewKind, Product, ProductKind, RefusalKind, Remember, ReopenTarget, Reset, Shown,
    SlotFill, SlotKey, SlotSpec, SlotValue, Takes, TakesBefore, Tool, ToolContract, ToolHead, ToolId, ToolRead,
    ToolRun, ToolSpec, ToolStart, ToolState, Wanted, code,
};

use crate::commands::head;
use crate::common::{
    BUDGET, Counted, EmptySheet, bench_id, fixture, missed_at, named, pinned, pointer_on_sheet, reopens_no_record,
    said, sheet_wants, start_in_sketch,
};
use crate::names::SketchTool;
use crate::{ToolGroup, common};
use qymcad_tool::kit::KitFault;

/// The code of the drag tool: no command row takes it, only a drag of the view.
const TOOL: &str = "drag";

/// The points the drag moves; before the press, what was selected.
const GRIP: SlotKey = SlotKey::of(code!("grip"));

/// The fixture of the contract: the 40 x 30 rectangle from the origin, open in its sketch.
const RECTANGLE_IN_SKETCH: &str = "rectangle-in-sketch";

/// The drag tool.
struct Drag {
    spec: ToolSpec,
}

/// Where a drag holds, in the coordinates of the sheet: where the first point moved stood at the press, where the
/// press took what it moved, and where the pointer is now. The first point goes as far from where it stood as the
/// pointer went from the press, so a curve keeps the place it was taken by under the pointer and a point taken by
/// itself goes where the pointer is.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hold {
    /// Where the first point moved stood.
    from: Point2,
    /// Where the press took what it moved.
    press: Point2,
    /// Where the pointer is now.
    to: Point2,
}

impl Hold {
    /// The hold the tool's own record keeps, when a drag has begun.
    fn of(memo: &Memo) -> Option<Hold> {
        let [fx, fy, px, py, tx, ty] = memo.numbers()[..] else { return None };
        Some(Hold { from: Point2 { x: fx, y: fy }, press: Point2 { x: px, y: py }, to: Point2 { x: tx, y: ty } })
    }

    /// The record that keeps the hold.
    fn memo(self) -> Memo {
        let Hold { from, press, to } = self;
        Memo::of_numbers(&[from.x, from.y, press.x, press.y, to.x, to.y])
    }

    /// Where the first point goes.
    fn target(self) -> Point2 {
        self.from + (self.to - self.press)
    }
}

/// Whether a point of `sketch` goes where a drag leads it: a point the sketch holds where it stands does not.
fn movable(sketch: &SketchRec, point: Id<SketchPointRec>) -> bool {
    !pinned(sketch, point) && !qymcad_ops::follows_body(sketch, point)
}

/// Whether a point pressed by itself is dragged: not a point a midpoint holds at the middle of a line. An end of an
/// arc is: the solve keeps it on its circle, the centre and the radius following.
/// Reported behaviour: an arc could not be stretched by its ends.
fn draggable_alone(sketch: &SketchRec, point: Id<SketchPointRec>) -> bool {
    let middle = sketch
        .constraints
        .iter()
        .any(|c| matches!(c.kind, ConstraintKind::Midpoint { point: held, of: _ } if held == point));
    // the centre of a rectangle stands held at the middle of its diagonal, and is dragged all the same: it carries the
    // rectangle (released: the centre of any shape it carries taken back from the points refused)
    !middle || qymcad_ops::carries(sketch, point)
}

/// The points of a curve: the door the tools read the points a picked curve stands on by.
pub(crate) fn curve_points(sketch: &SketchRec, curve: Id<EntityRec>) -> Vec<Id<SketchPointRec>> {
    sketch.entities.get(curve).map(|entity| entity.kind.points()).unwrap_or_default()
}

/// The points a value of the grip slot stands for: a point selected, or every point of a curve selected.
fn value_points(sketch: &SketchRec, value: &SlotValue) -> Vec<Id<SketchPointRec>> {
    match value {
        SlotValue::Item(Picked { item: ItemRef::Record(AnyId::SketchPoint(point)), sub: _ }) => vec![*point],
        SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Entity(curve)), sub: _ }) => curve_points(sketch, *curve),
        SlotValue::Item(_) | SlotValue::Sheet(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) => {
            Vec::new()
        }
    }
}

/// Whether the selection the tool was taken with holds `curve`.
fn selected(values: &[SlotValue], curve: Id<EntityRec>) -> bool {
    values.iter().any(|value| {
        let SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Entity(held)), sub: _ }) = value else {
            return false;
        };
        *held == curve
    })
}

/// Whether `point` goes with everything selected: two curves or more are selected, and every curve standing on the
/// point is one of them. A line selected alone is stretched by its end, and so is a corner one side of which stays.
/// Reported behaviour: a drawing of 1040 curves selected whole and dragged by a place where two of them meet was torn
/// there, the one point led away from the rest.
fn goes_with_selection(sketch: &SketchRec, point: Id<SketchPointRec>, selection: &[SlotValue]) -> bool {
    let curves: HashSet<Id<EntityRec>> = selection
        .iter()
        .filter_map(|value| match value {
            SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Entity(curve)), sub: _ }) => Some(*curve),
            SlotValue::Item(_)
            | SlotValue::Sheet(_)
            | SlotValue::Plane(_)
            | SlotValue::Axis(_)
            | SlotValue::Space(_) => None,
        })
        .collect();
    let mut standing = sketch.entities.iter().filter(|entity| entity.kind.points().contains(&point)).peekable();
    curves.len() > 1 && standing.peek().is_some() && standing.all(|entity| curves.contains(&entity.id))
}

/// The points a press on `hit` drags, before the held ones are left out, and where the press took them: a point by
/// itself, or with everything selected when it goes with it ([`goes_with_selection`]); a curve selected, with
/// everything selected. `None` for a press on anything else, a curve not selected
/// among them: the released drag moved the selected geometry whole and nothing else, a press on a curve not selected
/// panned the sheet.
fn pressed_points(sketch: &SketchRec, hit: SketchHit, selection: &[SlotValue]) -> Option<Grip> {
    let all = || selection.iter().flat_map(|value| value_points(sketch, value)).collect();
    match hit {
        SketchHit::Point(point) if draggable_alone(sketch, point) => {
            let points = if goes_with_selection(sketch, point, selection) { all() } else { vec![point] };
            Some(Grip { points, press: sketch.points.get(point)?.at })
        }
        // a line pressed at its middle is pressed on the line
        SketchHit::Curve { curve, at } | SketchHit::Midpoint { line: curve, at } if selected(selection, curve) => {
            Some(Grip { points: all(), press: at })
        }
        SketchHit::Curve { .. }
        | SketchHit::Midpoint { .. }
        | SketchHit::Point(_)
        | SketchHit::Quadrant { .. }
        | SketchHit::Crossing { .. }
        | SketchHit::GridNode { .. }
        | SketchHit::Text(_)
        | SketchHit::Note(_)
        | SketchHit::Dimension(_)
        | SketchHit::Badge(_)
        | SketchHit::SizeCaption(_)
        | SketchHit::Handle { .. }
        | SketchHit::Axis(_) => None,
    }
}

/// WHETHER A BARE PRESS ON `hit` OF `sketch` IS TAKEN BY THE DRAG with nothing in hand, `selected` selected: a point
/// dragged by itself, a curve selected; a point a drag does not lead (an end of an arc, a point held at a middle, a
/// pinned point, a point of a projection that follows its body) and a curve not selected are not, and their press
/// moves the sheet as a press on nothing would have it (released: `sketch_drag_start` took none of them, and
/// `sketch_drag_update` panned the sheet on a left drag that took nothing). What other drags of the sheet take (a text,
/// a note, a handle, the label of a dimension) is taken.
#[must_use]
pub fn takes_press(sketch: &SketchRec, hit: SketchHit, selected: &[Picked]) -> bool {
    match hit {
        SketchHit::Point(point) => draggable_alone(sketch, point) && movable(sketch, point),
        SketchHit::Curve { curve, .. } | SketchHit::Midpoint { line: curve, .. } => {
            selected.iter().any(|picked| picked.item == ItemRef::Record(AnyId::Entity(curve)))
                || rim_of(sketch, curve).is_some()
        }
        SketchHit::Quadrant { .. }
        | SketchHit::Crossing { .. }
        | SketchHit::GridNode { .. }
        | SketchHit::Text(_)
        | SketchHit::Note(_)
        | SketchHit::Dimension(_)
        | SketchHit::Badge(_)
        | SketchHit::SizeCaption(_)
        | SketchHit::Handle { .. }
        | SketchHit::Axis(_) => true,
    }
}

/// An arc a press on its curve sizes. Its centre free: as an arc through three points, its ends standing still and the
/// curve passing through the pointer, the centre led to the centre of the circle through the start, the pointer and
/// the end. Its centre bound (on the origin, on an axis, fixed): its ends led along their rays from the centre to the
/// pointer's distance. Reported behaviour: the radius of an arc could not be changed by dragging the middle of it
/// with its ends kept where they stood.
#[derive(Clone, Copy)]
struct Rim {
    arc: Id<EntityRec>,
    centre: Id<SketchPointRec>,
    start: Id<SketchPointRec>,
    end: Id<SketchPointRec>,
    way: RimWay,
}

/// How a drag of an arc's curve sizes it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RimWay {
    /// Its ends stand still and the curve passes through the pointer: its centre is free.
    ThroughPointer,
    /// Its ends go along their rays from the centre to the pointer's distance: its centre is bound.
    AlongRays,
}

/// The rim of `curve` when it is an arc a drag may size: by its centre when that is free, else by its ends.
fn rim_of(sketch: &SketchRec, curve: Id<EntityRec>) -> Option<Rim> {
    let EntityKind::Arc(arc) = sketch.entities.get(curve)?.kind else { return None };
    let way = if movable(sketch, arc.centre) && !centre_held(sketch, arc.centre) {
        RimWay::ThroughPointer
    } else if movable(sketch, arc.start) && movable(sketch, arc.end) {
        RimWay::AlongRays
    } else {
        return None;
    };
    Some(Rim { arc: curve, centre: arc.centre, start: arc.start, end: arc.end, way })
}

/// Whether the centre of an arc is bound: held still itself ([`qymcad_ops::held_points`]), or tied by a constraint
/// (made one with the origin, laid on an axis, sized from another point). Only a free centre goes to the centre of the
/// circle through the arc's ends and the pointer; a bound one would refuse every frame.
fn centre_held(sketch: &SketchRec, centre: Id<SketchPointRec>) -> bool {
    qymcad_ops::held_points(sketch).contains(&centre) || sketch.constraints.iter().any(|c| c.kind.ties_point(centre))
}

/// The arc the tool sizes, once a drag of its curve has begun: the grip holds the arc alone, no point.
fn grip_rim(state: &ToolState, sketch: &SketchRec) -> Option<Rim> {
    let values = state.values(&GRIP);
    let [SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Entity(arc)), sub: _ })] = values else { return None };
    rim_of(sketch, *arc)
}

/// The places of `rim` sized by the pointer at `to` ([`RimWay`]). Through the pointer: the centre at the centre of the
/// circle through its start, `to` and its end, the ends where they stand; `None` - the frame left as it was - for
/// `to` on the line of its ends, or across that line from the side the arc bulges to (the arc would turn inside out).
/// Along the rays: each end on its own ray at the pointer's distance from the centre.
fn rim_places(sketch: &SketchRec, rim: Rim, to: Point2) -> Option<Vec<qymcad_ops::PointPlace>> {
    let start = sketch.point_at(rim.start)?;
    let end = sketch.point_at(rim.end)?;
    if rim.way == RimWay::AlongRays {
        let centre = sketch.point_at(rim.centre)?;
        let radius = to.distance(centre);
        return [rim.start, rim.end]
            .into_iter()
            .map(|point| {
                let ray = (sketch.point_at(point)? - centre).unit()?;
                Some(qymcad_ops::PointPlace { point, to: centre + ray.get() * radius })
            })
            .collect();
    }
    let middle = sketch.entities.get(rim.arc).and_then(|arc| sketch.curve(arc))?.half_way().point;
    let chord = end - start;
    if chord.cross(middle - start).signum() != chord.cross(to - start).signum() {
        return None;
    }
    let round = qymcad_curve2::circle_through(qymcad_curve2::ThreePoints { first: start, second: to, third: end })?;
    Some(vec![
        qymcad_ops::PointPlace { point: rim.centre, to: round.centre },
        qymcad_ops::PointPlace { point: rim.start, to: start },
        qymcad_ops::PointPlace { point: rim.end, to: end },
    ])
}

/// What a press takes: the points it drags and where it took them.
struct Grip {
    /// The points, each once, in the order found.
    points: Vec<Id<SketchPointRec>>,
    /// Where the press took them.
    press: Point2,
}

/// The value of the grip slot that names a point.
fn point_value(point: Id<SketchPointRec>) -> SlotValue {
    SlotValue::Item(Picked::whole(ItemRef::Record(AnyId::SketchPoint(point))))
}

/// The points the tool holds, once a drag of points has begun; none while it holds a handle.
fn grip_points(state: &ToolState) -> Vec<Id<SketchPointRec>> {
    if grip_handle(state).is_some() {
        return Vec::new();
    }
    state
        .values(&GRIP)
        .iter()
        .filter_map(|value| match value {
            SlotValue::Item(Picked { item: ItemRef::Record(AnyId::SketchPoint(point)), sub: _ }) => Some(*point),
            SlotValue::Item(_)
            | SlotValue::Sheet(_)
            | SlotValue::Plane(_)
            | SlotValue::Axis(_)
            | SlotValue::Space(_) => None,
        })
        .collect()
}

/// The handle of a spline the tool holds, once a drag of one has begun: the grip holds the spline and the point of
/// the node the handle turns.
fn grip_handle(state: &ToolState) -> Option<HeldHandle> {
    let values = state.values(&GRIP);
    let spline = values.iter().find_map(|value| match value {
        SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Entity(spline)), sub: _ }) => Some(*spline),
        SlotValue::Item(_) | SlotValue::Sheet(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) => {
            None
        }
    })?;
    let node = values.iter().find_map(|value| match value {
        SlotValue::Item(Picked { item: ItemRef::Record(AnyId::SketchPoint(point)), sub: _ }) => Some(*point),
        SlotValue::Item(_) | SlotValue::Sheet(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) => {
            None
        }
    })?;
    Some(HeldHandle { spline, node })
}

/// The handle of a spline a drag holds: the spline and the point of the node it turns.
#[derive(Clone, Copy, Debug, PartialEq)]
struct HeldHandle {
    spline: Id<EntityRec>,
    node: Id<SketchPointRec>,
}

/// The note the tool holds, once a drag of one has begun.
fn grip_note(state: &ToolState) -> Option<Id<NoteRec>> {
    state.values(&GRIP).iter().find_map(|value| match value {
        SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Note(note)), sub: _ }) => Some(*note),
        SlotValue::Item(_) | SlotValue::Sheet(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) => {
            None
        }
    })
}

/// The text the tool holds, once a drag of one has begun.
fn grip_text(state: &ToolState) -> Option<Id<TextRec>> {
    state.values(&GRIP).iter().find_map(|value| match value {
        SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Text(text)), sub: _ }) => Some(*text),
        SlotValue::Item(_) | SlotValue::Sheet(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) => {
            None
        }
    })
}

impl Drag {
    fn new() -> Result<Drag, KitFault> {
        let id = ToolId { bench: bench_id()?, tool: named(TOOL, qymcad_tool::Code::new)? };
        // the bar names the drag as the move it is, and F1 opens the article of the arrow it is worked with
        let help = head(SketchTool::Select)?.help;
        let spec = ToolSpec {
            id,
            head: ToolHead {
                name: MessageKey::Builtin(key!("tool-move")),
                icon: IconRef::Builtin(IconId::SketchMove),
                help,
            },
            flow: Flow::Drag,
            modes: Vec::new(),
            switches: Vec::new(),
            presses: Vec::new(),
            slots: vec![SlotSpec {
                key: GRIP,
                ask: MessageKey::Builtin(key!("g-pick-for-op")),
                readout: MessageKey::Builtin(key!("opt-selected-n")),
                wants: grip_wants(),
                rows: Vec::new(),
                takes: Takes::Many { max: None },
                need: Need::Required,
                before: TakesBefore::FromSelection,
                reset: Reset::Offered,
                shown: Shown::Always,
                picks: Shown::Always,
            }],
            fields: Vec::new(),
            handles: Vec::new(),
            ends: Ends::Nothing,
            after_apply: AfterApply::PutDown,
            product: ProductKind::Operation(OpKind::Sketch),
            reopens: Vec::new(),
            remembers: Remember::Nothing,
            box_place: BoxPlace::ByPicks,
            preview: PreviewKind::Gesture,
            layout: BoxLayout::default(),
        };
        Ok(Drag { spec })
    }

    /// The press that begins the drag: what it took, the held points left out, and the hold at the pointer.
    fn begin(state: &ToolState, pick: &Pick, sketch: &SketchRec) -> HitAnswer {
        let (Hit::Sketch { sketch: on, hit }, Some(to)) = (pick.on, pointer_on_sheet(pick.at)) else {
            return HitAnswer::Refuse(common::pick_not_taken());
        };
        if on != sketch.id {
            return HitAnswer::Refuse(common::pick_not_taken());
        }
        // a text pressed on goes with the pointer whole
        if let SketchHit::Text(text) = hit
            && let Some(from) = sketch.texts.get(text).map(|t| t.at)
        {
            let mut next = state.clone();
            let value = SlotValue::Item(Picked::whole(ItemRef::Record(AnyId::Text(text))));
            next.slots.insert(GRIP, SlotFill::of(vec![value]));
            next.memo = Hold { from, press: to, to }.memo();
            return HitAnswer::Replace(Box::new(next));
        }
        // a note pressed on goes with the pointer
        if let SketchHit::Note(note) = hit
            && let Some(from) = sketch.notes.get(note).map(|n| n.at)
        {
            let mut next = state.clone();
            let value = SlotValue::Item(Picked::whole(ItemRef::Record(AnyId::Note(note))));
            next.slots.insert(GRIP, SlotFill::of(vec![value]));
            next.memo = Hold { from, press: to, to }.memo();
            return HitAnswer::Replace(Box::new(next));
        }
        // the handle of a spline pressed on turns the tangent of its node, its end led by the pointer
        if let SketchHit::Handle { spline, node } = hit
            && let Some(EntityKind::Spline { nodes, ends: _ }) = sketch.entities.get(spline).map(|e| &e.kind)
            && let Some(point) = usize::try_from(node).ok().and_then(|n| nodes.get(n)).map(|n| n.point)
            && let Some(from) = sketch.point_at(point)
        {
            let mut next = state.clone();
            let values =
                vec![SlotValue::Item(Picked::whole(ItemRef::Record(AnyId::Entity(spline)))), point_value(point)];
            next.slots.insert(GRIP, SlotFill::of(values));
            next.memo = Hold { from, press: to, to }.memo();
            return HitAnswer::Replace(Box::new(next));
        }
        // the curve of an arc not selected pressed on - at its middle dot or anywhere on it - sizes it through the
        // pointer
        if let SketchHit::Curve { curve, at } = hit
            && !selected(state.values(&GRIP), curve)
            && rim_of(sketch, curve).is_some()
        {
            let mut next = state.clone();
            let value = SlotValue::Item(Picked::whole(ItemRef::Record(AnyId::Entity(curve))));
            next.slots.insert(GRIP, SlotFill::of(vec![value]));
            next.memo = Hold { from: at, press: at, to }.memo();
            return HitAnswer::Replace(Box::new(next));
        }
        let Some(grip) = pressed_points(sketch, hit, state.values(&GRIP)) else {
            return HitAnswer::Refuse(common::pick_not_taken());
        };
        let mut seen: HashSet<Id<SketchPointRec>> = HashSet::new();
        let points: Vec<Id<SketchPointRec>> =
            grip.points.into_iter().filter(|point| seen.insert(*point) && movable(sketch, *point)).collect();
        let Some(from) = points.first().and_then(|first| sketch.points.get(*first)).map(|p| p.at) else {
            return HitAnswer::Refuse(said(Phrase::new(key!("sk-move-held"))));
        };
        let mut next = state.clone();
        next.slots.insert(GRIP, SlotFill::of(points.into_iter().map(point_value).collect()));
        next.memo = Hold { from, press: grip.press, to }.memo();
        HitAnswer::Replace(Box::new(next))
    }
}

impl Tool for Drag {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// Taken inside the open sketch, with what was selected: a press on a curve selected drags all of it.
    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        start_in_sketch(&self.spec, start, read)
    }

    /// The press takes what it was on; the release moves the hold to where the button went up (the host then finishes
    /// the drag, one step).
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let Some(sketch) = read.sketch.and_then(|id| read.doc.sketch(id)) else {
            return HitAnswer::Refuse(said(Phrase::new(key!("sk-tool-outside-sketch"))));
        };
        match pick.gesture {
            Gesture::DragBegin => Drag::begin(state, pick, sketch),
            Gesture::DragEnd => match (Hold::of(&state.memo), pointer_on_sheet(pick.at)) {
                (Some(hold), Some(to)) => {
                    let mut next = state.clone();
                    next.memo = Hold { to, ..hold }.memo();
                    HitAnswer::Replace(Box::new(next))
                }
                (Some(_), None) => HitAnswer::Pass,
                // the release of a drag that took nothing says again why the press took nothing: what the press said
                // is cleared by the release, and the tool is put down with these words on the board
                (None, _) => match Drag::begin(state, pick, sketch) {
                    refused @ HitAnswer::Refuse(_) => refused,
                    HitAnswer::Fill(_)
                    | HitAnswer::Toggle(_)
                    | HitAnswer::Replace(_)
                    | HitAnswer::Finish(_)
                    | HitAnswer::HandOver(_)
                    | HitAnswer::Pass => HitAnswer::Pass,
                },
            },
            // a click is no drag: the drag takes nothing by it
            Gesture::Click => HitAnswer::Refuse(common::pick_not_taken()),
            Gesture::DragStep | Gesture::Rest | Gesture::Frame { .. } => HitAnswer::Pass,
        }
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    /// Each step of the drag moves the hold to the pointer: the draft changes, and the document follows it.
    fn pointer(&self, state: &ToolState, at: &Pick, _read: &ToolRead<'_>) -> Follow {
        let (Gesture::DragStep, Some(to), Some(hold)) = (at.gesture, pointer_on_sheet(at.at), Hold::of(&state.memo))
        else {
            return Follow::Nothing;
        };
        let mut next = state.clone();
        next.memo = Hold { to, ..hold }.memo();
        Follow::Moves(Box::new(Moved { state: next, ghost: qymcad_raster::OverlayList::default() }))
    }

    /// The points the drag moves, told to the snap of the sheet: the points held and what the first of them, the one
    /// the pointer leads, carries ([`qymcad_ops::carried_with`]), as the drag moves them - the corners a rectangle's
    /// centre carries, so the diagonal they hold is no target, and its middle, standing where the centre stands, does
    /// not catch it.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let mut moving = grip_points(state);
        if let (Some(sketch), Some(lead)) = (read.sketch.and_then(|id| read.doc.sketch(id)), moving.first().copied()) {
            moving.extend(qymcad_ops::carried_with(sketch, lead));
        }
        Derived { moving, ..Derived::default() }
    }

    /// The points held, the first led to where the pointer leads it and the others by as much.
    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        // the end of the handle stands where the pointer is, the node where it stood
        if let (Some(held), Some(sketch), Some(hold)) = (grip_handle(state), read.sketch, Hold::of(&state.memo)) {
            let tangent = TangentGiven::Given(hold.to - hold.from);
            let turned = NodeTangent { sketch, spline: held.spline, node: held.node, tangent };
            return Draft::Ready(Product::Operation(Box::new(OpRequest::Sketch(SketchOp::SetNodeTangent(turned)))));
        }
        // an arc sized through the pointer, its ends standing still
        if let Some(held) = read.sketch.and_then(|id| read.doc.sketch(id))
            && let Some(rim) = grip_rim(state, held)
            && let Some(hold) = Hold::of(&state.memo)
            && let Some(places) = rim_places(held, rim, hold.to)
        {
            let placed = qymcad_ops::PlacePoints { sketch: held.id, places };
            return Draft::Ready(Product::Operation(Box::new(OpRequest::Sketch(SketchOp::PlacePoints(placed)))));
        }
        if let (Some(text), Some(sketch), Some(hold)) = (grip_text(state), read.sketch, Hold::of(&state.memo)) {
            let how = ItemTransform::Move { by: hold.to - hold.press };
            let moved = TransformItems { sketch, entities: Vec::new(), texts: vec![text], points: Vec::new(), how };
            return Draft::Ready(Product::Operation(Box::new(OpRequest::Sketch(SketchOp::Transform(moved)))));
        }
        if let (Some(note), Some(sketch), Some(hold)) = (grip_note(state), read.sketch, Hold::of(&state.memo)) {
            let moved = MoveNote { sketch, note, to: hold.target() };
            return Draft::Ready(Product::Operation(Box::new(OpRequest::Sketch(SketchOp::MoveNote(moved)))));
        }
        let grip = grip_points(state);
        let (Some(sketch), Some(hold), false) = (read.sketch, Hold::of(&state.memo), grip.is_empty()) else {
            return Draft::Waiting(Wanted::Slot(GRIP));
        };
        let drag = DragPoints { sketch, grip, to: hold.target() };
        Draft::Ready(Product::Operation(Box::new(OpRequest::Sketch(SketchOp::DragPoints(drag)))))
    }

    /// Esc gives the drag back: the tool is put down and the document is as it was before the press.
    fn back(&self, _state: &ToolState) -> Back {
        Back::Nothing
    }

    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    /// A drag reopens nothing.
    fn reopen(&self, target: &ReopenTarget, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        reopens_no_record(target)
    }
}

/// The contract of the drag: the top right corner of the rectangle dragged; the rectangle holds the same points and
/// sides, one step; a curve of every kind pressed on keeps the sketch counted as it was, a circle by its rim taken
/// not at all.
fn contract(spec: &ToolSpec) -> Result<ToolContract, KitFault> {
    Ok(ToolContract {
        taken: qymcad_tool::TakenBy::Grab(GrabBy::Drag),
        fixtures: Vec::new(),
        items: Vec::new(),
        sequences: Vec::new(),
        reopened: Vec::new(),
        switches: Vec::new(),
        tool: spec.id.clone(),
        fixture: fixture(RECTANGLE_IN_SKETCH)?,
        // the top right corner pressed on and carried 10 right and 10 up
        picks: vec![Aim::Sheet(Point2 { x: 40.0, y: 30.0 }), Aim::Sheet(Point2 { x: 50.0, y: 40.0 })],
        wrong: vec![missed_at(Point2 { x: 100.0, y: 100.0 })],
        typical: Vec::new(),
        words: Vec::new(),
        modes: Vec::new(),
        result: Counted { points: 5, lines: 4, ..Counted::default() }.outcome(),
        node: None,
        undo: Some(MessageKey::Builtin(key!("status-move-point"))),
        undo_steps: 1,
        kernel_refusal: None,
        upstream: None,
        dependency: None,
        contexts: Vec::new(),
        curves: crate::curves::pressed_kept()
            .into_iter()
            .map(|case| match case.curve {
                CurveKind::Circle => CurveCase { outcome: ModeOutcome::Refuses(RefusalKind::pick_not_taken()), ..case },
                CurveKind::Line | CurveKind::Arc | CurveKind::Ellipse | CurveKind::Spline => case,
            })
            .collect(),
        budget: BUDGET,
        skips: Vec::new(),
    })
}

/// The drag tool and its contract.
///
/// # Errors
///
/// A name of the tool is no code: every name is a literal of this crate, so the fault is the program's.
pub(crate) fn tools() -> Result<ToolGroup, KitFault> {
    let drag = Drag::new()?;
    let contract = contract(&drag.spec)?;
    Ok(ToolGroup { tools: vec![Arc::new(drag)], contracts: vec![contract], ..ToolGroup::default() })
}

/// What a press of the drag takes: a point, a curve, a text or a note of the open sketch; a line pressed at its middle,
/// where the arrow shows the mark of the middle, is pressed on the line.
fn grip_wants() -> qymcad_pick::Wants {
    sheet_wants(
        &[
            SketchKind::Point,
            SketchKind::Curve,
            SketchKind::Midpoint,
            SketchKind::Text,
            SketchKind::Note,
            SketchKind::Handle,
        ],
        EmptySheet::Refused,
    )
}

/// The press of the view that takes the drag: the start of a drag on a point, a curve, a text or a note of the open
/// sketch, handed what was selected.
///
/// # Errors
///
/// A name of the tool is no code: every name is a literal of this crate, so the fault is the program's.
pub(crate) fn grab() -> Result<BodyGrab, KitFault> {
    Ok(BodyGrab {
        by: GrabBy::Drag,
        wants: grip_wants(),
        tool: ToolRun { tool: ToolId { bench: bench_id()?, tool: named(TOOL, qymcad_tool::Code::new)? }, preset: None },
        hands: GrabHands::Selection,
    })
}
