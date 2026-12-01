//! EVERY CORNER OF A SHAPE AT ONCE, by the tick "All corners" of the fillet and the chamfer: a curve clicked, or
//! selected before the tool, brings every corner of the shape it belongs to into the set, one value for all of them.
//! The one job owned here: the tick, and the corners of the shape a curve belongs to.

use qymcad_doc::{AnyId, EntityRec, Id, ItemRef, SketchPointRec, SketchRec};
use qymcad_phrase::{MessageKey, key};
use qymcad_select::Picked;
use qymcad_tool::{Lit, Shown, SlotValue, SwitchKey, SwitchLook, SwitchSpec, ToolState, code};

use super::{CORNERS, CornerSet, Pick, curve_at, curve_of, ends_of, point_at, point_rec_of};

/// The tick that takes every corner of the shape a curve belongs to.
pub(super) const ALL_CORNERS: SwitchKey = SwitchKey::of(code!("all-corners"));

/// The tick, off on a first take, then as the last use left it.
pub(super) fn all_corners_switch() -> SwitchSpec {
    SwitchSpec {
        look: SwitchLook::Tick,
        key: ALL_CORNERS,
        word: MessageKey::Builtin(key!("sk-all-corners")),
        default: Lit::Off,
        shown: Shown::Always,
        hint: Some(MessageKey::Builtin(key!("sk-all-corners-hint"))),
    }
}

/// Whether the tick is on.
pub(super) fn takes_whole_shapes(state: &ToolState) -> bool {
    state.lit(&ALL_CORNERS) == Lit::On
}

/// The corners of the shapes the curves `values` name belong to - a curve, or a point the curves of a shape end at -
/// each as a point of the set; empty when they name no curve or their shapes have no corner.
pub(super) fn corners_of_shapes(values: &[SlotValue], sketch: &SketchRec) -> Vec<SlotValue> {
    let mut curves: Vec<Id<EntityRec>> = values.iter().filter_map(curve_of).collect();
    for point in values.iter().filter_map(point_rec_of) {
        curves.extend(qymcad_ops::curves_ending_at(sketch, point));
    }
    shape_corners(sketch, &curves)
        .into_iter()
        .map(|point| SlotValue::Item(Picked::whole(ItemRef::Record(AnyId::SketchPoint(point)))))
        .collect()
}

/// The corners of the shape under the pointer while the tick is on, as one set for the preview to draw: what a click
/// there would take. `None` with the tick off, or off every shape with a corner.
pub(super) fn shape_under(state: &ToolState, at: &Pick, sketch: &SketchRec) -> Option<CornerSet> {
    if !takes_whole_shapes(state) {
        return None;
    }
    let value = curve_at(at, sketch).or_else(|| point_at(at, sketch.id))?;
    let points: Vec<Id<SketchPointRec>> = corners_of_shapes(&[value], sketch).iter().filter_map(point_rec_of).collect();
    (!points.is_empty()).then(|| CornerSet::Set { points, crossings: Vec::new() })
}

/// The state with the curves of its set put in for every corner of their shapes, when the tick is on and they make
/// any; else as it is.
pub(super) fn whole_shapes(state: ToolState, sketch: &SketchRec) -> ToolState {
    if !takes_whole_shapes(&state) {
        return state;
    }
    let corners = corners_of_shapes(state.values(&CORNERS), sketch);
    if corners.is_empty() {
        return state;
    }
    let mut next = state;
    next.slots.insert(CORNERS, qymcad_tool::SlotFill::of(corners));
    next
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
