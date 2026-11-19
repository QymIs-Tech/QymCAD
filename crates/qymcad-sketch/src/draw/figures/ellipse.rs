//! The rule of an ellipse drawn: its centre, then the ends of its two axes, its size read as it is led.

use super::{
    AfterApply, AnyId, BoxLayout, BoxSection, Draft, DrawKinds, DrawParts, Drawing, EllipseBy, EntityKind, Finish, Id,
    KitFault, Lays, Made, OpField, Referable, Reopens, Shape, ShapeRule, Shown, SketchItem, SketchItemKind, SketchRec,
    SketchReopen, SketchTool, SlotKey, ToolRead, ToolSpec, ToolState, drawing_spec, head, key, made_where, named,
    place_in, point_slot, read_references, reopened, size_field, sketch_or_value, spot_in, steps_draft, tool_id,
    waiting_on_first,
};

/// The ellipse tool.
pub(in crate::draw) struct EllipseRule {
    spec: ToolSpec,
    kinds: DrawKinds,
    centre: SlotKey,
    major: SlotKey,
    through: SlotKey,
    width: Referable,
    height: Referable,
    turn: Referable,
}

impl EllipseRule {
    /// The tool, its names checked.
    pub(in crate::draw) fn new(kinds: DrawKinds) -> Result<EllipseRule, KitFault> {
        let centre = named("centre", SlotKey::new)?;
        let major = named("major", SlotKey::new)?;
        let through = named("through", SlotKey::new)?;
        let width = Referable::of("width").map_err(KitFault::from)?;
        let height = Referable::of("height").map_err(KitFault::from)?;
        let turn = Referable::of("turn").map_err(KitFault::from)?;
        let ask = key!("tb-ellipse-hint");
        let parts = DrawParts {
            id: tool_id(SketchTool::Ellipse)?,
            head: head(SketchTool::Ellipse)?,
            drawing: Drawing { lays: Lays::EachShape, finish: Finish::LastClick },
            modes: Vec::new(),
            slots: vec![
                point_slot(centre.clone(), ask, Shown::Always),
                point_slot(major.clone(), ask, Shown::Always),
                point_slot(through.clone(), ask, Shown::Always),
            ],
            fields: vec![
                size_field(width.field.clone(), key!("sk-width"), OpField::SketchItem(SketchItemKind::EllipseWidth)),
                size_field(height.field.clone(), key!("sk-height"), OpField::SketchItem(SketchItemKind::EllipseHeight)),
                size_field(turn.field.clone(), key!("sk-angle"), OpField::SketchItem(SketchItemKind::EllipseTurn)),
            ],
            after_apply: AfterApply::Continue,
            product: sketch_or_value()?,
            reopens: vec![Reopens::SketchItem(SketchReopen::Ellipse)],
        };
        // each value with its "ref." beside its name, as the released box gave every value an ellipse keeps
        let mut spec = drawing_spec(parts, &kinds);
        spec.switches.extend([width.spec(), height.spec(), turn.spec()]);
        let rows = vec![width.row(), height.row(), turn.row()];
        spec.layout = BoxLayout { sections: vec![BoxSection::plain(rows)], foot: Vec::new() };
        Ok(EllipseRule { spec, kinds, centre, major, through, width, height, turn })
    }
}

/// What the document measures for `item` of the sketch `record` stands in ([`qymcad_doc::SketchRec::measured`]).
pub(super) fn measure(read: &ToolRead<'_>, record: AnyId, item: SketchItem) -> Option<f64> {
    read.doc.sketch(read.doc.sketch_of(record)?)?.measured(item)
}

/// Whether `item` is an ellipse of the open sketch.
fn is_ellipse(read: &ToolRead<'_>, item: AnyId) -> bool {
    let AnyId::Entity(entity) = item else { return false };
    let Some(sketch) = read.doc.sketch_of(item).and_then(|sketch| read.doc.sketch(sketch)) else { return false };
    sketch.entities.get(entity).is_some_and(|curve| matches!(curve.kind, EntityKind::Ellipse { .. }))
}

impl ShapeRule for EllipseRule {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn kinds(&self) -> &DrawKinds {
        &self.kinds
    }

    fn draft(&self, state: &ToolState, read: &ToolRead<'_>, sketch: Id<SketchRec>) -> Draft {
        let Some(centre) = spot_in(state, &self.centre) else { return waiting_on_first(&self.spec) };
        let Some(major) = place_in(state, &self.major) else { return waiting_on_first(&self.spec) };
        let Some(through) = place_in(state, &self.through) else { return waiting_on_first(&self.spec) };
        self.kinds.draw(sketch, Shape::Ellipse(EllipseBy { centre, major, through }), state, read)
    }

    fn opens(&self, _state: &ToolState, applied: &Made, read: &ToolRead<'_>) -> Option<AnyId> {
        made_where(applied, |id| is_ellipse(read, id))
    }

    fn edits(&self, item: AnyId, read: &ToolRead<'_>) -> Option<AnyId> {
        is_ellipse(read, item).then_some(item)
    }

    /// Its full width and height (twice the semi-axes) and the turn of its major axis, as they stand.
    fn read_sizes(&self, record: AnyId, read: &ToolRead<'_>, state: &mut ToolState) {
        // its sizes and turn as the document measures them, the one measure a reference of them reads
        let AnyId::Entity(entity) = record else { return };
        if let Some(width) = measure(read, record, SketchItem::EllipseWidth(entity)) {
            state.fields.insert(self.width.field.clone(), reopened(width));
        }
        if let Some(height) = measure(read, record, SketchItem::EllipseHeight(entity)) {
            state.fields.insert(self.height.field.clone(), reopened(height));
        }
        if let Some(turn) = measure(read, record, SketchItem::EllipseTurn(entity)) {
            state.fields.insert(self.turn.field.clone(), reopened(turn));
        }
        read_references(&self.spec, read, state, &[&self.width, &self.height, &self.turn]);
    }

    /// The width, the height and the turn changed, as one step.
    fn resize(&self, state: &ToolState, read: &ToolRead<'_>, _record: AnyId) -> Draft {
        let steps = [&self.width, &self.height, &self.turn]
            .into_iter()
            .flat_map(|value| super::super::sizes::item_steps(value, &self.spec, state, read))
            .collect();
        steps_draft(steps, &self.width.field)
    }
}
