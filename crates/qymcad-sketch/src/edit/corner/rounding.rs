//! The arc of a rounded corner reopened: a double click on it opens the fillet with the box of its size at the arc,
//! and the size typed sizes the rounding.

use super::fillet::Fillet;
use super::{
    ARC, AnyId, BY_ARC, BY_CHORD, BY_RADIUS, CHORD, CORNERS, CornerSize, Draft, EntityKind, EntityRec, FILLET_BY,
    FieldEntry, FieldKey, FieldOrigin, Id, ItemRef, Picked, Product, RADIUS, Refusal, ReopenTarget, SketchOp,
    SketchRec, SlotFill, SlotValue, ToolRead, ToolSpec, ToolState, ValueInput, sketch_draft, usual,
};
use super::{BY_TWO, FIRST, SECOND};

/// The rounding a reopened fillet edits: its sketch and its arc.
#[derive(Clone, Copy)]
pub(super) struct CornerAt {
    /// The sketch.
    pub(super) sketch: Id<SketchRec>,
    /// The arc of the rounding.
    pub(super) corner: Id<EntityRec>,
}

/// The size typed sizes the rounding; Enter with nothing typed leaves it as it stands.
pub(super) fn resized(state: &ToolState, at: CornerAt) -> Draft {
    let typed = [RADIUS, CHORD, ARC, FIRST, SECOND]
        .iter()
        .any(|field| state.entry(field).is_some_and(|entry| entry.origin.given_by_person()));
    if !typed {
        return Draft::Ready(Product::Nothing);
    }
    match Fillet::rounding(state) {
        Ok(tool) => sketch_draft(SketchOp::SetCornerSize(CornerSize { sketch: at.sketch, corner: at.corner, tool })),
        Err(wanted) => Draft::Waiting(wanted),
    }
}

/// THE ARC OF A ROUNDED CORNER REOPENED: the box of its size at the arc, in the way the size is kept - a radius, a
/// chord, the length of the arc, two distances - and holding it; the radius it stands at when it keeps no size.
pub(super) fn reopened(spec: &ToolSpec, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
    let Some(record) = target.record() else { return Err(target.gone()) };
    let gone = || Refusal::gone(record);
    let mut state = usual::reopen_from_values(spec, target, read)?;
    let sketch = read.doc.sketch_of(record).and_then(|id| read.doc.sketch(id)).ok_or_else(gone)?;
    let AnyId::Entity(arc) = record else { return Err(gone()) };
    // a rounding of two distances: the way of two distances, each distance read back from its dimension as the values
    // of the record are ([`usual::reopen_from_values`]): its number, its name or its formula
    if let Some(EntityKind::Ellipse { span: Some(_), .. }) = sketch.entities.get(arc).map(|entity| &entity.kind) {
        state.modes.insert(FILLET_BY, BY_TWO);
        state.slots.insert(CORNERS, SlotFill::of(vec![SlotValue::Item(Picked::whole(ItemRef::Record(record)))]));
        state.facts.insert(super::CLICKED);
        return Ok(state);
    }
    let Some(EntityKind::Arc(round)) = sketch.entities.get(arc).map(|entity| &entity.kind) else {
        return Err(gone());
    };
    let at = |point| sketch.point_at(point);
    let radius =
        at(round.centre).zip(at(round.start)).map(|(centre, start)| centre.distance(start)).ok_or_else(gone)?;
    // a rounding opens in the way its size is kept; one that keeps none shows the radius it stands at
    let kept = |field: FieldKey| state.entry(&field).is_some_and(|entry| entry.origin == FieldOrigin::Reopened);
    let by = if kept(CHORD) {
        BY_CHORD
    } else if kept(ARC) {
        BY_ARC
    } else {
        BY_RADIUS
    };
    if by == BY_RADIUS && !kept(RADIUS) {
        let stands = FieldEntry::of_input(&ValueInput::Literal(radius), FieldOrigin::Reopened);
        state.fields.insert(RADIUS, stands);
    }
    state.modes.insert(FILLET_BY, by);
    state.slots.insert(CORNERS, SlotFill::of(vec![SlotValue::Item(Picked::whole(ItemRef::Record(record)))]));
    // the box of a rounding reopened stands open: a click on it acts as it lands, as a second click of a set does
    state.facts.insert(super::CLICKED);
    Ok(state)
}
