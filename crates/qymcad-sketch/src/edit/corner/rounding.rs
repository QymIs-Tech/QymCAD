//! The arc of a rounded corner reopened: a double click on it opens the fillet with the box of its size at the arc,
//! and the size typed sizes the rounding.

use super::{
    ARC, AnyId, BY_RADIUS, CHORD, CORNERS, CornerSize, Draft, EntityKind, EntityRec, FILLET_BY, FieldEntry,
    FieldOrigin, Fillet, Id, ItemRef, Picked, Product, RADIUS, Refusal, ReopenTarget, SketchOp, SketchRec, SlotFill,
    SlotValue, ToolRead, ToolSpec, ToolState, ValueInput, sketch_draft, usual,
};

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
    let typed = [RADIUS, CHORD, ARC].iter().any(|field| {
        state.entry(field).is_some_and(|entry| matches!(entry.origin, FieldOrigin::Typed | FieldOrigin::Dragged))
    });
    if !typed {
        return Draft::Ready(Product::Nothing);
    }
    match Fillet::rounding(state) {
        Ok(tool) => sketch_draft(SketchOp::SetCornerSize(CornerSize { sketch: at.sketch, corner: at.corner, tool })),
        Err(wanted) => Draft::Waiting(wanted),
    }
}

/// THE ARC OF A ROUNDED CORNER REOPENED: the box of its size at the arc, its radius read from the dimension it keeps
/// (or as it stands), the way of the rounding by the radius.
pub(super) fn reopened(spec: &ToolSpec, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
    let record = target.record();
    let gone = || Refusal::gone(record);
    let mut state = usual::reopen_from_values(spec, target, &read.doc)?;
    let sketch = read.doc.sketch_of(record).and_then(|id| read.doc.sketch(id)).ok_or_else(gone)?;
    let AnyId::Entity(arc) = record else { return Err(gone()) };
    let Some(EntityKind::Arc(round)) = sketch.entities.get(arc).map(|entity| &entity.kind) else {
        return Err(gone());
    };
    let at = |point| sketch.point_at(point);
    let radius =
        at(round.centre).zip(at(round.start)).map(|(centre, start)| centre.distance(start)).ok_or_else(gone)?;
    // a rounding that keeps no dimension of its radius shows the radius it stands at
    state
        .fields
        .entry(RADIUS)
        .or_insert_with(|| FieldEntry::of_input(&ValueInput::Literal(radius), FieldOrigin::Reopened));
    state.modes.insert(FILLET_BY, BY_RADIUS);
    state.slots.insert(CORNERS, SlotFill { values: vec![SlotValue::Item(Picked::whole(ItemRef::Record(record)))] });
    // the box of a rounding reopened stands open: a click on it acts as it lands, as a second click of a set does
    state.facts.insert(super::CLICKED);
    Ok(state)
}
