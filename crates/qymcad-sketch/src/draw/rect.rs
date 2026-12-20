//! The rectangle tool: by two opposite corners, by its centre and a corner, or by three points (two corners of a side,
//! then the far side), its width and height open in the box once it is laid, and its reopen on any of its sides with
//! the same box. The one job owned here: the three ways of laying a rectangle and the edit of its size.
//!
//! The rectangle is one figure of the sketch: the operation lays its sides square and its centre point with it, and
//! a construction rectangle stays tied the same way. A rectangle drawn from its centre grows about it when its size
//! changes; one drawn from a corner grows from that corner. A rectangle by three points is turned and opens no box,
//! as its sides were given by the clicks.

use qymcad_doc::{AnyId, FigureRec, FigureShape, Id, SketchRec};
use qymcad_ops::{FigureSize, OpRequest, RectBy, SetFigure, Shape, SketchOp, SketchSize};
use qymcad_phrase::key;
use qymcad_tool::{
    AfterApply, BoxLayout, BoxSection, ChoiceKey, Derived, Draft, Drawing, Finish, Lays, Made, ModeKey, OpField,
    OpKind, Product, ProductKind, Reopens, Shown, SketchReopen, SlotKey, ToolRead, ToolSpec, ToolState, Wanted,
};

use super::frame::{
    DrawKinds, DrawParts, ShapeRule, choice, drawing_spec, head, hinted, made_where, mode_group, named, point_slot,
    tool_id, waiting_on_first, when_mode,
};
use super::sizes::{SizeOf, read_references, references_of, reopened, size_field};
use super::snap::spot_in;
use crate::common::{Referable, place_in};
use crate::names::SketchTool;
use qymcad_tool::kit::KitFault;
use qymcad_tool::kit::builtin;

/// The rectangle tool.
pub(super) struct RectRule {
    spec: ToolSpec,
    kinds: DrawKinds,
    mode: ModeKey,
    centre: ChoiceKey,
    three: ChoiceKey,
    first: SlotKey,
    second: SlotKey,
    third: SlotKey,
    width: Referable,
    height: Referable,
}

impl RectRule {
    /// The tool, its names checked.
    pub(super) fn new(kinds: DrawKinds) -> Result<RectRule, KitFault> {
        let mode = named("mode", ModeKey::new)?;
        let corners = named("corners", ChoiceKey::new)?;
        let centre = named("centre", ChoiceKey::new)?;
        let three = named("three-points", ChoiceKey::new)?;
        let first = named("first", SlotKey::new)?;
        let second = named("second", SlotKey::new)?;
        let third = named("third", SlotKey::new)?;
        let width = Referable::of("width").map_err(KitFault::from)?;
        let height = Referable::of("height").map_err(KitFault::from)?;
        let modes = vec![mode_group(
            mode.clone(),
            Some(key!("opt-rect-mode")),
            choice(&corners, builtin(key!("opt-rect-2corners"))),
            vec![
                choice(&centre, builtin(key!("opt-rect-centre"))),
                hinted(choice(&three, builtin(key!("opt-rect-3pt"))), builtin(key!("opt-rect-rotated"))),
            ],
        )];
        let ask = key!("tb-rect-hint");
        let parts = DrawParts {
            id: tool_id(SketchTool::Rect)?,
            head: head(SketchTool::Rect)?,
            drawing: Drawing { lays: Lays::EachShape, finish: Finish::LastClick },
            modes,
            slots: vec![
                point_slot(first.clone(), ask, Shown::Always),
                point_slot(second.clone(), ask, Shown::Always),
                point_slot(third.clone(), ask, Shown::When(when_mode(&mode, &three))),
            ],
            fields: vec![
                size_field(width.field.clone(), key!("sk-width"), OpField::SketchSize(SketchSize::RectWidth)),
                size_field(height.field.clone(), key!("sk-height"), OpField::SketchSize(SketchSize::RectHeight)),
            ],
            after_apply: AfterApply::Continue,
            product: ProductKind::Operation(OpKind::Sketch),
            reopens: vec![Reopens::SketchItem(SketchReopen::Rectangle)],
        };
        let mut spec = drawing_spec(parts, &kinds);
        spec.switches.extend([width.spec(), height.spec()]);
        spec.layout =
            BoxLayout { sections: vec![BoxSection::plain(vec![width.row(), height.row()])], foot: Vec::new() };
        Ok(RectRule { spec, kinds, mode, centre, three, first, second, third, width, height })
    }

    /// The rectangle the clicks lay, by the mode.
    fn by(&self, state: &ToolState) -> Option<RectBy> {
        let first = spot_in(state, &self.first)?;
        let second = place_in(state, &self.second)?;
        let mode = state.choice(&self.mode);
        if mode == Some(&self.three) {
            return Some(RectBy::ThreePoints { first, second, across: place_in(state, &self.third)? });
        }
        if mode == Some(&self.centre) {
            return Some(RectBy::Centre { centre: first, corner: second });
        }
        Some(RectBy::Corners { first, opposite: second })
    }
}

impl ShapeRule for RectRule {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn kinds(&self) -> &DrawKinds {
        &self.kinds
    }

    /// A way of drawing chosen starts the rectangle anew.
    fn derive(&self, _state: &ToolState, _read: &ToolRead<'_>) -> Derived {
        Derived { restarts_on: vec![self.mode.clone()], ways: Some(self.mode.clone()), ..Derived::default() }
    }

    fn draft(&self, state: &ToolState, read: &ToolRead<'_>, sketch: Id<SketchRec>) -> Draft {
        match self.by(state) {
            Some(by) => self.kinds.draw(sketch, Shape::Rect(by), state, read),
            None => waiting_on_first(&self.spec),
        }
    }

    /// The rectangle laid opens its width and height, whichever way it was drawn: every way of a tool behaves alike.
    /// Reported behaviour: a rectangle drawn by three points opened no box of its sizes.
    fn opens(&self, _state: &ToolState, applied: &Made, _read: &ToolRead<'_>) -> Option<AnyId> {
        made_where(applied, |id| matches!(id, AnyId::Figure(_)))
    }

    fn edits(&self, item: AnyId, read: &ToolRead<'_>) -> Option<AnyId> {
        let found = figure_at(read, item)?;
        matches!(found.figure.shape, FigureShape::Rectangle(_)).then_some(AnyId::Figure(found.figure.id))
    }

    /// Its width along its first side and its height along its second, as they stand.
    fn read_sizes(&self, record: AnyId, read: &ToolRead<'_>, state: &mut ToolState) {
        let Some(found) = figure_at(read, record) else { return };
        let FigureShape::Rectangle(frame) = &found.figure.shape else { return };
        let Some(sketch) = read.doc.sketch(found.sketch) else { return };
        let at = |id| sketch.point_at(id);
        let corners = frame.corners;
        if let (Some(first), Some(second), Some(third)) = (at(corners.first), at(corners.second), at(corners.third)) {
            state.fields.insert(self.width.field.clone(), reopened(first.distance(second)));
            state.fields.insert(self.height.field.clone(), reopened(second.distance(third)));
        }
        read_references(&self.spec, read, state, &[&self.width, &self.height]);
    }

    /// The width and height set together, once either is asked for: typed or switched to a reference.
    fn resize(&self, state: &ToolState, read: &ToolRead<'_>, record: AnyId) -> Draft {
        let waiting = Draft::Waiting(Wanted::Field(self.width.field.clone()));
        if !super::sizes::asked(&self.width, &self.spec, state, read)
            && !super::sizes::asked(&self.height, &self.spec, state, read)
        {
            return waiting;
        }
        let (Some(found), Some(width), Some(height)) =
            (figure_at(read, record), state.input(&self.width.field), state.input(&self.height.field))
        else {
            return waiting;
        };
        let size = FigureSize::Rect { width: width.clone(), height: height.clone() };
        let sizes = [
            SizeOf { size: SketchSize::RectWidth, referable: &self.width },
            SizeOf { size: SketchSize::RectHeight, referable: &self.height },
        ];
        let references = references_of(state, &sizes);
        let op = SetFigure { sketch: found.sketch, figure: found.figure.id, size, references };
        Draft::Ready(Product::Operation(Box::new(OpRequest::Sketch(SketchOp::SetFigure(op)))))
    }
}

/// A figure of a sketch and the sketch that holds it.
pub(super) struct FigureAt<'a> {
    /// The sketch.
    pub(super) sketch: Id<SketchRec>,
    /// The figure.
    pub(super) figure: &'a FigureRec,
}

/// The figure a record is or belongs to, with its sketch ([`qymcad_doc::SketchRec::figure_of`]).
pub(super) fn figure_at<'a>(read: &ToolRead<'a>, record: AnyId) -> Option<FigureAt<'a>> {
    let sketch_id = read.doc.sketch_of(record)?;
    let figure = read.doc.sketch(sketch_id)?.figure_of(record)?;
    Some(FigureAt { sketch: sketch_id, figure })
}
