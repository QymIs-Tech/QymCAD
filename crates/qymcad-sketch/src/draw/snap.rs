//! The snap every drawing tool shares: what a click of the sheet gives the point slot waiting for it. The one job
//! owned here: the picker has already found where the pointer snaps (an end, a curve, the middle of a line, a
//! quadrant, a crossing of two curves, a node of the grid, an axis of the sheet, the empty sheet); this turns its hit
//! into a point of the sheet that remembers what it stood on, and that point into the place a shape is drawn from -
//! the same point of the sketch when it landed on one, a new point otherwise. The ties of a new point to the curve,
//! the middle, the crossing or the axis it landed on are laid by the operation from the geometry, so what lights under
//! the pointer is what is tied.
//!
//! With "no ties" lit the click lands exactly where the pointer is and stands on nothing.

use qymcad_ops::Spot;
use qymcad_pick::{PlaceKind, SketchHit, WantKind};
use qymcad_tool::usual::has_room;
use qymcad_tool::{HitAnswer, Pick, SheetPoint, SlotPut, SlotSpec, SlotValue, ToolRead, ToolSpec, ToolState};

use super::frame::Snapping;
use crate::common::{pick_not_taken, pointer_on_sheet, sheet_point};

/// The point of the open sketch's sheet a click gives, snapped as [`sheet_point`] finds it, or `None` for a click
/// that lands on no place of the sheet (a dimension, a badge, a text, the 3D view). With "no ties" lit it stands
/// exactly at the pointer, on nothing.
pub(super) fn sheet_value(pick: &Pick, read: &ToolRead<'_>, snapping: Snapping) -> Option<SlotValue> {
    let sketch = read.doc.sketch(read.sketch?)?;
    let point = sheet_point(pick, sketch)?;
    Some(SlotValue::Sheet(match snapping {
        Snapping::Held => point,
        Snapping::Free => {
            SheetPoint { sketch: point.sketch, at: pointer_on_sheet(pick.at).unwrap_or(point.at), on: None }
        }
    }))
}

/// Where a shape is drawn from a point taken: the point of the sketch it landed on, or a new point at its place.
pub(super) fn spot(value: &SlotValue) -> Option<Spot> {
    match value {
        SlotValue::Sheet(point) => Some(match point.on {
            Some(SketchHit::Point(id)) => Spot::On(id),
            Some(_) | None => Spot::At(point.at),
        }),
        SlotValue::Item(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) => None,
    }
}

/// Whether a click lands on the place a value of a drawing holds: on the same point of the sketch, or within the reach
/// of the pick of where the value stands ([`Pick::same_place`]: 8 points of the screen at its zoom, at most 0.4 mm).
/// The second click of a double click lands on the place the first one took, and a click back on the first node of a
/// spline closes it, wherever the snap put each of them.
pub(super) fn on_held(pick: &Pick, clicked: Option<Spot>, held: &SlotValue) -> bool {
    let SlotValue::Sheet(point) = held else { return false };
    let same_point = match (clicked, point.on) {
        (Some(Spot::On(id)), Some(SketchHit::Point(on))) => id == on,
        // the snap put the click on the place itself: the first node of a spline is a vertex of the snap
        (Some(Spot::At(at)), _) => at.distance(point.at) <= qymcad_math::tol::SAME_POINT.mm,
        (Some(Spot::On(_)) | None, _) => false,
    };
    same_point || pick.same_place(point.at)
}

/// The first value a slot holds as a spot.
pub(super) fn spot_in(state: &ToolState, slot: &qymcad_tool::SlotKey) -> Option<Spot> {
    state.values(slot).first().and_then(spot)
}

/// Whether a slot takes clicks of the sheet as points.
fn takes_points(slot: &SlotSpec) -> bool {
    slot.wants.takes(WantKind::Place(PlaceKind::Sheet))
}

/// A click of a drawing tool put into the first shown point slot with room, in the order of the clicks; with every
/// point slot filled the last one takes it again, so the last click of a shape can be given anew before it is laid.
/// A click that lands on no place of the sheet is refused in words.
pub(super) fn fill_point(spec: &ToolSpec, state: &ToolState, value: Option<SlotValue>) -> HitAnswer {
    let Some(value) = value else {
        return HitAnswer::Refuse(pick_not_taken());
    };
    let shown: Vec<&SlotSpec> = spec.slots.iter().filter(|s| s.shown.holds(state) && takes_points(s)).collect();
    let target = shown.iter().find(|s| has_room(s, state.values(&s.key).len())).or_else(|| shown.last());
    match target {
        Some(slot) => HitAnswer::Fill(SlotPut { slot: slot.key.clone(), value }),
        None => HitAnswer::Refuse(pick_not_taken()),
    }
}

/// Whether a slot is shown and still waits for its value.
pub(super) fn waits(spec: &ToolSpec, state: &ToolState, slot: &qymcad_tool::SlotKey) -> bool {
    spec.slot(slot).is_some_and(|s| s.shown.holds(state) && has_room(s, state.values(slot).len()))
}
