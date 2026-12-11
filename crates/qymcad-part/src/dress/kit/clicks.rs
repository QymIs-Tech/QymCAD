//! THE CLICKS AND THE BUTTONS OF A DRESSING TOOL: what a pick is on (the face under it, the body under it), a slot
//! let go by a second click, and a button that arms the tool's memo and a second press clears. The one job owned
//! here: a click or a press of a dressing tool read once.

use qymcad_doc::BodyRef;
use qymcad_math::Point3;
use qymcad_pick::Hit;
use qymcad_select::SubRef;
use qymcad_tool::{HitAnswer, Memo, Pick, PressAnswer, PressKey, SlotKey, ToolState};

/// The face under a pick: the body shown, the face and the point of it under the pointer.
pub(in crate::dress) struct FaceClick {
    /// The item shown.
    pub(in crate::dress) item: qymcad_doc::ItemRef,
    /// The face.
    pub(in crate::dress) face: SubRef,
    /// The point of the face under the pointer, in the world.
    pub(in crate::dress) at: Point3,
}

/// The face a pick is on, when it is on one.
pub(in crate::dress) fn face_click(pick: &Pick) -> Option<FaceClick> {
    match pick.on {
        Hit::Face { item, face, at } => Some(FaceClick { item, face, at }),
        Hit::Edge { .. }
        | Hit::Corner { .. }
        | Hit::Body { .. }
        | Hit::Plane { .. }
        | Hit::Axis { .. }
        | Hit::DatumPoint { .. }
        | Hit::Sketch { .. }
        | Hit::Contour { .. }
        | Hit::Glyph { .. }
        | Hit::Handle { .. }
        | Hit::Row { .. }
        | Hit::Place { .. } => None,
    }
}

/// A state with a slot emptied: a pick let go by a second click on it.
pub(in crate::dress) fn let_go(state: &ToolState, slot: &SlotKey) -> HitAnswer {
    let mut next = state.clone();
    next.slots.remove(slot);
    HitAnswer::Replace(Box::new(next))
}

/// The body under a pick: the body of a face, an edge or a vertex hit, or a body hit whole.
pub(in crate::dress) fn pick_body(pick: &Pick) -> Option<BodyRef> {
    match pick.on {
        Hit::Face { item: _, face: sub, at: _ }
        | Hit::Edge { item: _, edge: sub, at: _ }
        | Hit::Corner { item: _, vertex: sub, at: _ } => Some(sub.body()),
        Hit::Body { item: qymcad_doc::ItemRef::Body(body) } => Some(body),
        Hit::Body { item: qymcad_doc::ItemRef::Record(_) | qymcad_doc::ItemRef::Laid(_) }
        | Hit::Plane { .. }
        | Hit::Axis { .. }
        | Hit::DatumPoint { .. }
        | Hit::Sketch { .. }
        | Hit::Contour { .. }
        | Hit::Glyph { .. }
        | Hit::Handle { .. }
        | Hit::Row { .. }
        | Hit::Place { .. } => None,
    }
}

/// A button of a dressing tool that arms its memo with one byte and a second press clears.
#[derive(Clone, Copy)]
pub(in crate::dress) struct Toggle<'b> {
    /// The button.
    pub(in crate::dress) button: &'b PressKey,
    /// The byte the memo is armed with.
    pub(in crate::dress) armed: u8,
}

/// The answer to `press`: the memo of the tool armed by the button of `toggle`, or cleared when it already holds it;
/// any other key passes.
pub(in crate::dress) fn toggled_on_press(state: &ToolState, press: &PressKey, toggle: Toggle<'_>) -> PressAnswer {
    if press != toggle.button {
        return PressAnswer::Pass;
    }
    let mut next = state.clone();
    let armed = toggle.armed;
    next.memo = if state.memo.bytes() == [armed] { Memo::empty() } else { Memo::of(vec![armed]) };
    PressAnswer::Replace(Box::new(next))
}
