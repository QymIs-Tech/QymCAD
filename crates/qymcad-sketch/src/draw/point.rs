//! The point tool and the line tool: one click lays a point; two clicks lay a segment and the chain goes on from its
//! end, the length of the segment just laid open in the box. The one job owned here: the shapes of one and two
//! clicks, the chain of segments, and the length of a line laid or reopened.
//!
//! A segment of a chain starts on the end of the one before, as the same point of the sketch, so the chain is joined
//! without a tie to lay. A double click ends the chain and the tool stays in hand; the second click of the double
//! click lands on the end the first one laid and lays nothing, so no segment of no length is drawn. Esc closes the box
//! and ends the chain; a second Esc puts the tool down. The ties of each segment (level, upright, square to the one
//! before, parallel, equal, on a curve, at a middle) are laid by the operation from where the clicks landed.
//!
//! A length typed in the box is kept as a dimension along the line: the one that holds it already is set, a line
//! with none gets one. A box closed untouched lays nothing.

use qymcad_doc::{AnyId, ConstraintKind, DimensionKind, DistanceAxis, EntityKind, Id, LinePoints, SketchRec};
use qymcad_ops::{LineBy, Shape};
use qymcad_phrase::key;
use qymcad_pick::SketchHit;
use qymcad_tool::{
    AfterApply, BoxKeyboard, ChoiceKey, Draft, Drawing, FieldKey, Finish, HitAnswer, Lays, Made, ModeKey, OpField,
    OpKind, Pick, ProductKind, Reopens, SheetPoint, Shown, SketchReopen, SlotFill, SlotKey, SlotValue, ToolRead,
    ToolSpec, ToolState,
};

use super::frame::{
    DrawKinds, DrawParts, ShapeRule, drawing_spec, head, made_where, mode_group, named, point_slot, sketch_or_value,
    tool_id, waiting_on_first,
};
use super::sizes::{SizeAsk, dimension_size, length_dimension, reopened, size_field};
use super::snap::{self, spot_in};
use crate::names::SketchTool;
use qymcad_tool::kit::{KitFault, builtin, choice, hinted};

/// The point tool.
pub(super) struct PointRule {
    spec: ToolSpec,
    kinds: DrawKinds,
    at: SlotKey,
}

impl PointRule {
    /// The tool, its names checked.
    pub(super) fn new(kinds: DrawKinds) -> Result<PointRule, KitFault> {
        let at = named("at", SlotKey::new)?;
        let parts = DrawParts {
            id: tool_id(SketchTool::Point)?,
            head: head(SketchTool::Point)?,
            drawing: Drawing { lays: Lays::EachShape, finish: Finish::LastClick },
            modes: Vec::new(),
            slots: vec![point_slot(at.clone(), key!("tb-point-hint"), Shown::Always)],
            fields: Vec::new(),
            after_apply: AfterApply::Fresh,
            product: ProductKind::Operation(OpKind::Sketch),
            reopens: Vec::new(),
        };
        Ok(PointRule { spec: drawing_spec(parts, &kinds), kinds, at })
    }
}

impl ShapeRule for PointRule {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn kinds(&self) -> &DrawKinds {
        &self.kinds
    }

    fn draft(&self, state: &ToolState, read: &ToolRead<'_>, sketch: Id<SketchRec>) -> Draft {
        match spot_in(state, &self.at) {
            Some(spot) => self.kinds.draw(sketch, Shape::Point(spot), state, read),
            None => waiting_on_first(&self.spec),
        }
    }
}

/// The line tool: a chain of segments, or one segment at a time with its length in the box.
pub(super) struct LineRule {
    spec: ToolSpec,
    kinds: DrawKinds,
    from: SlotKey,
    to: SlotKey,
    length: FieldKey,
    way: ModeKey,
    chain: ChoiceKey,
}

impl LineRule {
    /// The tool, its names checked.
    pub(super) fn new(kinds: DrawKinds) -> Result<LineRule, KitFault> {
        let from = named("from", SlotKey::new)?;
        let to = named("to", SlotKey::new)?;
        let length = named("length", FieldKey::new)?;
        let way = named("way", ModeKey::new)?;
        let chain = named("chain", ChoiceKey::new)?;
        let segment = named("segment", ChoiceKey::new)?;
        // the released line went on from point to point until Esc, no box between the segments; one segment at a time
        // opens its length in the box at the geometry
        let ways = mode_group(
            way.clone(),
            None,
            hinted(choice(&chain, builtin(key!("opt-line-chain"))), builtin(key!("opt-line-chain-hint"))),
            vec![hinted(choice(&segment, builtin(key!("opt-line-segment"))), builtin(key!("opt-line-segment-hint")))],
        );
        let parts = DrawParts {
            id: tool_id(SketchTool::Line)?,
            head: head(SketchTool::Line)?,
            drawing: Drawing { lays: Lays::EachShape, finish: Finish::DoubleClick },
            modes: vec![ways],
            slots: vec![
                point_slot(from.clone(), key!("tb-line-hint"), Shown::Always),
                point_slot(to.clone(), key!("tb-line-hint"), Shown::Always),
            ],
            fields: vec![size_field(length.clone(), key!("sk-length"), OpField::Dimension(DimensionKind::Distance))],
            after_apply: AfterApply::Continue,
            product: sketch_or_value()?,
            reopens: vec![Reopens::SketchItem(SketchReopen::Line)],
        };
        Ok(LineRule { spec: drawing_spec(parts, &kinds), kinds, from, to, length, way, chain })
    }
}

impl LineRule {
    /// Whether the line draws a chain, each segment from the end of the last, rather than one segment at a time.
    fn chains(&self, state: &ToolState) -> bool {
        state.choice(&self.way) == Some(&self.chain)
    }
}

impl ShapeRule for LineRule {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn keyboard_at_box(&self) -> BoxKeyboard {
        BoxKeyboard::Stays
    }

    fn kinds(&self) -> &DrawKinds {
        &self.kinds
    }

    fn draft(&self, state: &ToolState, read: &ToolRead<'_>, sketch: Id<SketchRec>) -> Draft {
        if let Some(from) = spot_in(state, &self.from)
            && let Some(to) = spot_in(state, &self.to)
        {
            return self.kinds.draw(sketch, Shape::Line(LineBy { from, to }), state, read);
        }
        waiting_on_first(&self.spec)
    }

    /// A click on the start of the segment lays nothing: it is the second click of the double click that ends the
    /// chain, or a click that would draw a segment of no length.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let value = snap::sheet_value(pick, read, self.kinds.snapping(state));
        let clicked = value.as_ref().and_then(snap::spot);
        if state.values(&self.from).first().is_some_and(|start| snap::on_held(pick, clicked, start)) {
            return HitAnswer::Pass;
        }
        snap::fill_point(&self.spec, state, value)
    }

    /// The chain goes on from the end of the segment laid: the same point of the sketch is the start of the next. One
    /// segment at a time starts each segment at a click of its own.
    fn laid(&self, state: &ToolState, applied: &Made, read: &ToolRead<'_>) -> ToolState {
        let mut next = state.clone();
        next.slots.clear();
        if self.chains(state)
            && let Some(start) = chain_end(applied, read)
        {
            next.slots.insert(self.from.clone(), SlotFill { values: vec![SlotValue::Sheet(start)] });
        }
        next
    }

    /// One segment at a time opens its length; a chain opens nothing, so the next click goes on from the end.
    fn opens(&self, state: &ToolState, applied: &Made, read: &ToolRead<'_>) -> Option<AnyId> {
        if self.chains(state) {
            return None;
        }
        made_where(applied, |id| line_of(read, id).is_some())
    }

    /// A line opens its length: the dimension along it that holds it, or the line itself when none does.
    fn edits(&self, item: AnyId, read: &ToolRead<'_>) -> Option<AnyId> {
        let line = line_of(read, item)?;
        let sketch = read.doc.sketch(read.doc.sketch_of(item)?)?;
        Some(length_dimension(sketch, line).map_or(item, AnyId::Constraint))
    }

    fn read_sizes(&self, record: AnyId, read: &ToolRead<'_>, state: &mut ToolState) {
        let Some(line) = line_of(read, record) else { return };
        let Some(sketch) = read.doc.sketch_of(record).and_then(|id| read.doc.sketch(id)) else { return };
        let at = |id| sketch.point_at(id);
        if let (Some(start), Some(end)) = (at(line.start), at(line.end)) {
            state.fields.insert(self.length.clone(), reopened(start.distance(end)));
        }
    }

    fn resize(&self, state: &ToolState, read: &ToolRead<'_>, record: AnyId) -> Draft {
        let lays = line_of(read, record).map(|line| ConstraintKind::Distance {
            first: line.start,
            second: line.end,
            axis: DistanceAxis::Aligned,
        });
        dimension_size(&self.spec, state, read, SizeAsk { field: &self.length, reference: None, lays })
    }
}

/// The ends of a line of the open sketch, when `item` is one.
fn line_of(read: &ToolRead<'_>, item: AnyId) -> Option<LinePoints> {
    let AnyId::Entity(entity) = item else { return None };
    let sketch = read.doc.sketch(read.doc.sketch_of(item)?)?;
    match &sketch.entities.get(entity)?.kind {
        EntityKind::Line(line) => Some(*line),
        EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => None,
    }
}

/// The end of the last segment an apply made, as a point of the sheet standing on that point of the sketch.
fn chain_end(applied: &Made, read: &ToolRead<'_>) -> Option<SheetPoint> {
    applied.made.iter().rev().find_map(|id| {
        let line = line_of(read, *id)?;
        let sketch_id = read.doc.sketch_of(*id)?;
        let at = read.doc.sketch(sketch_id)?.points.get(line.end)?.at;
        Some(SheetPoint { sketch: sketch_id, at, on: Some(SketchHit::Point(line.end)) })
    })
}
