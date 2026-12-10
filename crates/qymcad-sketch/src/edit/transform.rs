//! Move, copy and rotate of curves and texts in a sketch. What is moved is picked or selected first (Shift+click adds
//! more while the points are awaited); move and copy then take a base point and a target, and are done by the target's
//! click; rotate takes the centre, then the angle typed beside it (a formula stays a formula; no turn is refused at the
//! field) and Enter. Once the base point stands, what is moved or copied follows the pointer as it would land. A shape
//! its constraints hold stays where it is and the operation says so. The one job owned here: these three tools, their
//! specs, hooks and contracts.

use qymcad_doc::{AnyId, EntityRec, Id, ItemRef, SketchPointRec, SketchRec, TextRec};
use qymcad_math::Point2;
use qymcad_notice::Notice;
use qymcad_ops::{ItemTransform, SketchOp, SketchSize, TransformItems};
use qymcad_phrase::{Arg, Key, Phrase, key};
use qymcad_pick::{Hit, SketchHit, SketchKind};
use qymcad_select::Picked;
use qymcad_tool::ContractPoint;
use qymcad_tool::{
    AfterApply, Aim, Back, BoxCancel, BoxKeyboard, BoxPlace, Carried, CarriedPoint, Condition, Draft, Ends,
    FieldAnchor, FieldCase, FieldDefault, FieldKey, Flow, Follow, HeldBy, HitAnswer, OpField, Pick, SaidHeld, Shown,
    Skip, SkipWhy, SlotKey, SlotPut, SlotSpec, SlotValue, ToolRead, ToolSpec, ToolState, Wanted, code, usual,
};

use super::kit::{
    Built, EditHooks, FieldPlace, SlotShape, base_contract, base_spec, built, curve_at, field, lone_held,
    lone_point_at, place_of, point_at, sketch_draft, slot,
};
use crate::common::{Counted, EmptySheet, fixture, pick_not_taken, sheet_point, sheet_wants, told, whole_figures};
use crate::ghost;
use crate::names::SketchTool;
use qymcad_tool::kit::KitFault;

/// What is moved.
const WHAT: SlotKey = SlotKey::of(code!("what"));
/// The base point of a move or a copy.
const BASE: SlotKey = SlotKey::of(code!("base"));
/// The target of a move or a copy.
const TARGET: SlotKey = SlotKey::of(code!("target"));
/// The centre of a rotation.
const CENTRE: SlotKey = SlotKey::of(code!("centre"));
/// The angle of a rotation.
const ANGLE: FieldKey = FieldKey::of(code!("angle"));

/// The fixture of the three: a line from (10, 5) to (30, 25), picked, and an upright line from (0, -20) to (0, 20).
const LINE_AND_AXIS: &str = "line-and-axis-picked";

/// Whether the tool carries what is picked away or lays a copy of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Carry {
    /// Moved.
    Move,
    /// Copied.
    Copy,
}

/// What a click does while points are awaited: with nothing to move, or with Shift held, a curve, a text or a point
/// standing alone goes into what is moved; otherwise the click is the next point the tool waits for, snapped to what
/// stands under it.
fn point_hit(spec: &ToolSpec, state: &ToolState, pick: &Pick, sketch: &SketchRec) -> HitAnswer {
    if state.values(&WHAT).is_empty() || pick.modifiers.adds() {
        let carried = curve_at(pick, sketch).or_else(|| text_at(pick, sketch)).or_else(|| lone_point_at(pick, sketch));
        return match (carried, point_at(pick, sketch.id)) {
            (Some(value), _) => HitAnswer::Toggle(SlotPut { slot: WHAT, value }),
            // a point a curve ends or turns about, or a place held on a shape, is not carried on its own
            (None, Some(_)) => HitAnswer::Refuse(pick_not_taken()),
            (None, None) => usual::fill_by_wants(spec, state, pick),
        };
    }
    let next = spec.slots.iter().skip(1).find(|s| s.shown.holds(state) && state.values(&s.key).is_empty());
    match (sheet_point(pick, sketch).map(SlotValue::Sheet), next) {
        (Some(value), Some(slot)) => HitAnswer::Fill(SlotPut { slot: slot.key.clone(), value }),
        (Some(_) | None, _) => usual::fill_by_wants(spec, state, pick),
    }
}

/// A text of the open sketch under a click: what is moved, as a curve is.
fn text_at(pick: &Pick, sketch: &SketchRec) -> Option<SlotValue> {
    let Hit::Sketch { sketch: on, hit: SketchHit::Text(text) } = pick.on else { return None };
    (on == sketch.id).then(|| SlotValue::Item(Picked::whole(ItemRef::Record(AnyId::Text(text)))))
}

/// The texts among what is moved, each once.
fn texts(values: &[SlotValue]) -> Vec<Id<TextRec>> {
    let mut out = Vec::new();
    for value in values {
        if let SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Text(text)), sub: _ }) = value
            && !out.contains(text)
        {
            out.push(*text);
        }
    }
    out
}

/// The points of the curves a step carries and the points standing alone it carries, each once, with where `to`
/// sends each; none when they hold no point.
fn carried(
    sketch: &SketchRec,
    curves: &[Id<EntityRec>],
    lone: &[Id<SketchPointRec>],
    to: &dyn Fn(Point2) -> Point2,
    judged: HeldBy,
) -> Option<Carried> {
    let mut points: Vec<CarriedPoint> = Vec::new();
    let of_curves = curves.iter().filter_map(|curve| sketch.entities.get(*curve)).flat_map(|c| c.kind.points());
    for point in of_curves.chain(lone.iter().copied()) {
        if points.iter().any(|p| p.point == point) {
            continue;
        }
        let Some(record) = sketch.points.get(point) else { continue };
        points.push(CarriedPoint { point, from: record.at, to: to(record.at) });
    }
    (!points.is_empty()).then_some(Carried { sketch: sketch.id, points, judged })
}

/// The warning of a step its constraints held, in its tone.
fn held_said(carried: Carried, words: Key) -> SaidHeld {
    SaidHeld { carried, said: Notice { tone: qymcad_phrase::Tone::Warning, phrase: Phrase::new(words) } }
}

/// A slot of a point on the sheet, shown once the slot before it holds a value.
fn point_slot(key: SlotKey, ask: Key, after: SlotKey) -> SlotSpec {
    let kinds = [SketchKind::Point, SketchKind::Curve, SketchKind::Midpoint, SketchKind::Quadrant];
    let mut point = slot(key, ask, sheet_wants(&kinds, EmptySheet::Taken), SlotShape::ONE_CLICKED);
    point.shown = Shown::When(Condition::Filled(after));
    point
}

/// The slot of what is moved.
fn what_slot() -> SlotSpec {
    let wants = sheet_wants(&[SketchKind::Curve, SketchKind::Text, SketchKind::Point], EmptySheet::Refused);
    slot(WHAT, key!("g-pick-for-op"), wants, SlotShape::MANY_SELECTED)
}

/// Move or copy.
struct Translate {
    spec: ToolSpec,
    shift: Carry,
}

impl EditHooks for Translate {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// The first Esc lets every pick go, the next puts the tool down, as every tool steps back
    /// ([`usual::release_every_pick`]): one pick let go at a time, a pattern of ten curves took twelve presses.
    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    /// The hint on the plate until the base point stands, the words the released status line held from the take.
    fn says(&self, state: &ToolState, _sketch: &SketchRec) -> Vec<Notice> {
        take_hint(state, &BASE, key!("f-base-point")).into_iter().collect()
    }

    /// A move says it moved, a copy that it copied.
    fn done(&self, _state: &ToolState, _sketch: &SketchRec, _read: &ToolRead<'_>) -> Option<Notice> {
        let words = match self.shift {
            Carry::Move => key!("sk-moved"),
            Carry::Copy => key!("sk-copied"),
        };
        Some(told(Phrase::new(words)))
    }

    /// Esc or Cancel lets the move go in words.
    fn cancelled(&self) -> Option<Notice> {
        Some(told(Phrase::new(key!("in-move-cancelled"))))
    }

    /// A move whose curves stayed short of a tenth of the way asked warns that the constraints held them;
    /// a copy lays new curves and is never held.
    fn held(&self, state: &ToolState, sketch: &SketchRec, _read: &ToolRead<'_>) -> Option<SaidHeld> {
        if self.shift == Carry::Copy {
            return None;
        }
        let point = |slot: &SlotKey| state.values(slot).first().and_then(|value| place_of(value, sketch));
        let by = point(&TARGET)? - point(&BASE)?;
        let curves = whole_figures(state.values(&WHAT), sketch);
        let lone = lone_held(state.values(&WHAT), sketch);
        carried(sketch, &curves, &lone, &|at| at + by, HeldBy::Middle)
            .map(|carried| held_said(carried, key!("sk-move-held")))
    }

    fn hit(&self, state: &ToolState, pick: &Pick, sketch: &SketchRec) -> HitAnswer {
        point_hit(&self.spec, state, pick, sketch)
    }

    fn request(&self, state: &ToolState, sketch: &SketchRec, _read: &ToolRead<'_>) -> Draft {
        let held = state.values(&WHAT);
        let entities = whole_figures(held, sketch);
        let texts = texts(held);
        let points = lone_held(held, sketch);
        if entities.is_empty() && texts.is_empty() && points.is_empty() {
            return Draft::Waiting(Wanted::Slot(WHAT));
        }
        let point = |slot: &SlotKey| state.values(slot).first().and_then(|value| place_of(value, sketch));
        let Some(base) = point(&BASE) else { return Draft::Waiting(Wanted::Slot(BASE)) };
        let Some(target) = point(&TARGET) else { return Draft::Waiting(Wanted::Slot(TARGET)) };
        let by = target - base;
        let how = match self.shift {
            Carry::Move => ItemTransform::Move { by },
            Carry::Copy => ItemTransform::Copy { by },
        };
        sketch_draft(SketchOp::Transform(TransformItems { sketch: sketch.id, entities, texts, points, how }))
    }

    /// Once the base point stands, what is moved or copied follows the pointer, shifted from the base point to where
    /// a click would take the target: its curves and the outlines of its texts in the shade of a copy or a move, and
    /// the points standing alone it carries as dots.
    fn pointer(&self, state: &ToolState, at: &Pick, sketch: &SketchRec, read: &ToolRead<'_>) -> Follow {
        if !state.values(&TARGET).is_empty() {
            return Follow::Nothing;
        }
        let Some(base) = state.values(&BASE).first().and_then(|value| place_of(value, sketch)) else {
            return Follow::Nothing;
        };
        let Some(target) = sheet_point(at, sketch).map(|point| point.at) else { return Follow::Nothing };
        let moved =
            whole_figures(state.values(&WHAT), sketch).into_iter().filter_map(|curve| sketch.entities.get(curve));
        let by = target - base;
        let lone: Vec<Point2> = lone_held(state.values(&WHAT), sketch)
            .into_iter()
            .filter_map(|point| sketch.points.get(point).map(|p| p.at + by))
            .collect();
        let shade = match self.shift {
            Carry::Move => ghost::Shade::Moved,
            Carry::Copy => ghost::Shade::Copied,
        };
        let laid = ghost::Ghost::Laid(shade);
        let mut drawn = ghost::shifted(sketch.id, sketch, moved, by, laid);
        for text in texts(state.values(&WHAT)).into_iter().filter_map(|text| sketch.texts.get(text)) {
            if let Some(place) = qymcad_ops::text_place(sketch, text, read.evaluation) {
                drawn.items.extend(ghost::text(sketch.id, text, place, by, laid).items);
            }
        }
        drawn.items.extend(ghost::carried_points(sketch.id, &lone, shade).items);
        drawn.items.extend(ghost::carry(sketch.id, ghost::Carried { base, to: target }, shade).items);
        Follow::Ghost(drawn)
    }
}

/// The names of move or copy: the tool and the name of its undo step.
struct Named {
    tool: SketchTool,
    undo: Key,
}

/// Move or copy: what is moved, the base point, the target; done by the target's click and put down.
fn translate(shift: Carry) -> Result<Built, KitFault> {
    let named = match shift {
        Carry::Move => Named { tool: SketchTool::Move, undo: key!("tool-move") },
        Carry::Copy => Named { tool: SketchTool::Copy, undo: key!("tool-copy") },
    };
    let undo = named.undo;
    let mut spec = base_spec(named.tool)?;
    spec.after_apply = AfterApply::PutDown;
    // the target's click moves at once; before it what is moved follows the pointer as its mark,
    // nothing tried in the document
    spec.preview = qymcad_tool::PreviewKind::InputsOnly;
    spec.slots = vec![
        what_slot(),
        point_slot(BASE, key!("sk-click-base-point"), WHAT),
        point_slot(TARGET, key!("sk-click-target-point"), BASE),
    ];
    // the picked line moved by a base point at (10, 0) and a target 30 below it: the line stands from (10, -25) to
    // (30, -5); a copy leaves the line where it was and lays a third
    let counted = match shift {
        Carry::Move => Counted { points: 4, lines: 2, ..Counted::default() },
        Carry::Copy => Counted { points: 6, lines: 3, ..Counted::default() },
    };
    let mut contract = base_contract(&spec, fixture(LINE_AND_AXIS)?, undo);
    contract.picks = vec![Aim::Sheet(Point2 { x: 10.0, y: 0.0 }), Aim::Sheet(Point2 { x: 10.0, y: -30.0 })];
    // once what is moved or turned is selected every click is a place of the sheet
    contract.skips.push(Skip { point: ContractPoint::WrongPicks, why: SkipWhy::TakesEveryClick });
    contract.result = counted.outcome();
    Ok(built(Translate { spec, shift }, contract))
}

/// The hint of a move, a copy or a turn at its take, while the point `next` is awaited:
/// what is moved is selected, the point `what` names is clicked next; nothing selected, both are asked for.
fn take_hint(state: &ToolState, next: &SlotKey, what: Key) -> Option<Notice> {
    if !state.values(next).is_empty() {
        return None;
    }
    let words = if state.values(&WHAT).is_empty() { key!("cmd-select-then-click") } else { key!("cmd-click-what") };
    Some(told(Phrase::new(words).with("what", Arg::Phrase(Box::new(Phrase::new(what))))))
}

/// Rotate.
struct Rotate {
    spec: ToolSpec,
}

impl EditHooks for Rotate {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// The first Esc lets every pick go, the next puts the tool down, as every tool steps back
    /// ([`usual::release_every_pick`]): one pick let go at a time, a pattern of ten curves took twelve presses.
    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    // the box of the angle takes the keyboard into it as it comes up, once the centre is set
    fn keyboard_at_box(&self) -> BoxKeyboard {
        BoxKeyboard::FirstField
    }

    /// The hint on the plate until the centre stands, the words the released status line held from the take.
    fn says(&self, state: &ToolState, _sketch: &SketchRec) -> Vec<Notice> {
        take_hint(state, &CENTRE, key!("f-rotation-centre")).into_iter().collect()
    }

    /// A turn says the angle it turned by.
    fn done(&self, state: &ToolState, _sketch: &SketchRec, read: &ToolRead<'_>) -> Option<Notice> {
        let degrees = read.number(state.input(&ANGLE)?).ok()?;
        let angle = Arg::Angle(degrees);
        Some(told(Phrase::new(key!("sk-rotated-by")).with("a", angle)))
    }

    /// Esc or Cancel lets the turn go in words.
    fn cancelled(&self) -> Option<Notice> {
        Some(told(Phrase::new(key!("in-move-cancelled"))))
    }

    /// Cancel of the box of the angle puts the turn down saying nothing, as the released popup's Cancel did; Esc
    /// steps back to the centre.
    fn box_cancel(&self) -> BoxCancel {
        BoxCancel::PutDown
    }

    /// A turn whose points stand further than a tenth of the way asked from where it would have turned them warns that
    /// the constraints held them.
    fn held(&self, state: &ToolState, sketch: &SketchRec, read: &ToolRead<'_>) -> Option<SaidHeld> {
        let about = state.values(&CENTRE).first().and_then(|value| place_of(value, sketch))?;
        let turn = read.number(state.input(&ANGLE)?).ok()?.to_radians();
        let (sin, cos) = turn.sin_cos();
        let turned = |at: Point2| {
            let (x, y) = (at.x - about.x, at.y - about.y);
            Point2 { x: about.x + x * cos - y * sin, y: about.y + x * sin + y * cos }
        };
        let curves = whole_figures(state.values(&WHAT), sketch);
        let lone = lone_held(state.values(&WHAT), sketch);
        carried(sketch, &curves, &lone, &turned, HeldBy::EachPoint)
            .map(|carried| held_said(carried, key!("sk-turn-held")))
    }

    fn hit(&self, state: &ToolState, pick: &Pick, sketch: &SketchRec) -> HitAnswer {
        point_hit(&self.spec, state, pick, sketch)
    }

    /// Once the centre stands, it is marked while the angle is typed; what turns is shown turned by the preview of the
    /// angle typed.
    fn pointer(&self, state: &ToolState, _at: &Pick, sketch: &SketchRec, _read: &ToolRead<'_>) -> Follow {
        match state.values(&CENTRE).first().and_then(|value| place_of(value, sketch)) {
            Some(about) => {
                Follow::Ghost(qymcad_raster::OverlayList { items: vec![ghost::turn_centre(sketch.id, about)] })
            }
            None => Follow::Nothing,
        }
    }

    fn request(&self, state: &ToolState, sketch: &SketchRec, _read: &ToolRead<'_>) -> Draft {
        let held = state.values(&WHAT);
        let entities = whole_figures(held, sketch);
        let texts = texts(held);
        let points = lone_held(held, sketch);
        if entities.is_empty() && texts.is_empty() && points.is_empty() {
            return Draft::Waiting(Wanted::Slot(WHAT));
        }
        let Some(about) = state.values(&CENTRE).first().and_then(|value| place_of(value, sketch)) else {
            return Draft::Waiting(Wanted::Slot(CENTRE));
        };
        let Some(by) = state.input(&ANGLE).cloned() else { return Draft::Waiting(Wanted::Field(ANGLE)) };
        let how = ItemTransform::Rotate { about, by };
        sketch_draft(SketchOp::Transform(TransformItems { sketch: sketch.id, entities, texts, points, how }))
    }
}

/// Rotate: what is turned, the centre, the angle typed at it and Enter.
fn rotate() -> Result<Built, KitFault> {
    let mut spec = base_spec(SketchTool::Rotate)?;
    spec.flow = Flow::Command;
    // what it makes is laid in the pending revision while it is set up, as the patterns are, the head kept until Enter
    spec.preview = qymcad_tool::PreviewKind::Gesture;
    spec.ends = Ends::ByBox;
    spec.after_apply = AfterApply::PutDown;
    spec.box_place = BoxPlace::BySlot(CENTRE);
    spec.slots = vec![what_slot(), point_slot(CENTRE, key!("opt-click-rotation-centre"), WHAT)];
    // the turn is judged as the request judges it: either way up to ten whole turns, no turn refused at the field; a
    // formula typed is carried to the request as typed and read against the document when it runs
    let turn = OpField::SketchSize(SketchSize::RotateTurn);
    let place = FieldPlace { anchor: FieldAnchor::AtSlot(CENTRE), shown: Shown::When(Condition::Filled(CENTRE)) };
    spec.fields = vec![field(ANGLE, key!("sk-angle-deg"), turn, FieldDefault::Derived, place)];
    // the picked line turned 90 deg about the origin: it stands from (-5, 10) to (-25, 30) beside the upright line
    let turned = Counted { points: 4, lines: 2, arcs: 0, circles: 0, ..Counted::default() }.outcome();
    let mut contract = base_contract(&spec, fixture(LINE_AND_AXIS)?, key!("tool-rotate"));
    contract.picks = vec![Aim::Sheet(Point2 { x: 0.0, y: 0.0 })];
    // once what is moved or turned is selected every click is a place of the sheet
    contract.skips.push(Skip { point: ContractPoint::WrongPicks, why: SkipWhy::TakesEveryClick });
    // turned the other way, -90 deg, it stands from (5, -10) to (25, -30): the same counts
    contract.typical = vec![
        FieldCase { field: ANGLE, typical: 90.0, outcome: turned.clone() },
        FieldCase { field: ANGLE, typical: -90.0, outcome: turned.clone() },
    ];
    contract.result = turned;
    Ok(built(Rotate { spec }, contract))
}

/// The three tools of the module.
pub(super) fn tools() -> Vec<Result<Built, KitFault>> {
    vec![translate(Carry::Move), translate(Carry::Copy), rotate()]
}
