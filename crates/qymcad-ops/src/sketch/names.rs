//! The name of the undo step of every sketch request: a catalogue key, with the name of the sketch where the step is
//! about a sketch as a whole. A step a tool of the released Sketch made is named as it named it (`sketch_tool_click`:
//! "Line", "Rectangle", ...; "Trim", "Extend", "Break", "Fillet", "Chamfer", "Offset", "Mirror", "Move", "Copy",
//! "Rotate", "Sketch pattern", "Dimension", "Constraint", "Delete", "Moving a point", ...).

use qymcad_doc::{AnyId, DimMode, DocView, EntityUse};
use qymcad_phrase::{Key, Phrase, key};

use crate::{CornerTool, ItemTransform, Shape, SketchItems, SketchOp};

/// The key of a drawn shape.
fn shape_key(shape: &Shape) -> Key {
    match shape {
        Shape::Point(_) => key!("sk-point"),
        Shape::Line(_) | Shape::Polyline(_) => key!("sk-line"),
        Shape::Rect(_) => key!("sk-rect"),
        Shape::Circle(_) => key!("sk-circle"),
        Shape::Arc(_) => key!("sk-arc"),
        Shape::Polygon(_) => key!("sk-polygon"),
        Shape::Slot(_) => key!("sk-slot"),
        Shape::Ellipse(_) | Shape::EllipseArc(_) => key!("sk-ellipse"),
        Shape::Spline(_) => key!("sk-spline"),
        Shape::Text(_) => key!("sk-text"),
        Shape::Note(_) => key!("op-sketch-note"),
    }
}

/// The phrase of the step of `op`, read from the document before it runs.
pub(super) fn step(op: &SketchOp, view: DocView<'_>) -> Phrase {
    match op {
        SketchOp::Create(_) => Phrase::new(key!("status-new-sketch")),
        SketchOp::PlaneWhereItStands(_) => Phrase::new(key!("op-sketch-plane-where-it-stands")),
        SketchOp::ReplaceSeat(c) => Phrase::new(key!("op-sketch-replace-seat"))
            .with("name", qymcad_doc::display_name_arg(&view, AnyId::Sketch(c.sketch))),
        SketchOp::SetOrigin(c) => Phrase::new(key!("op-sketch-set-origin"))
            .with("name", qymcad_doc::display_name_arg(&view, AnyId::Sketch(c.sketch))),
        // the released window's words for a rename in the tree
        SketchOp::Rename(_) => Phrase::new(key!("status-rename")),
        // the released window's words, as every delete names its step
        SketchOp::DeleteSketch(_) => Phrase::new(key!("status-delete-sketch")),
        SketchOp::Draw(d) => Phrase::new(shape_key(&d.shape)),
        SketchOp::Constrain(_) => Phrase::new(key!("sk-constraint")),
        SketchOp::Dimension(_) => Phrase::new(key!("sk-dim")),
        SketchOp::SetDriven(c) => Phrase::new(match c.mode {
            DimMode::Driving => key!("op-sketch-make-driving"),
            DimMode::Driven => key!("op-sketch-make-driven"),
        }),
        SketchOp::MoveLabel(_) => Phrase::new(key!("sk-move-dim-label")),
        SketchOp::SetConstruction(c) => Phrase::new(match c.usage {
            EntityUse::Geometry => key!("sk-make-ordinary"),
            EntityUse::Construction => key!("tool-construction"),
        }),
        SketchOp::DeleteItems(_) => Phrase::new(key!("sk-delete")),
        SketchOp::Trim(_) => Phrase::new(key!("tool-trim")),
        SketchOp::Extend(_) => Phrase::new(key!("tool-extend")),
        SketchOp::Break(_) => Phrase::new(key!("tool-break")),
        SketchOp::CutAtCrossing(_) => Phrase::new(key!("op-sketch-cut-at-crossing")),
        SketchOp::PowerTrim(_) => Phrase::new(key!("op-sketch-power-trim")),
        SketchOp::Corner(c) => Phrase::new(match c.tool {
            CornerTool::Fillet { .. }
            | CornerTool::FilletChord { .. }
            | CornerTool::FilletArc { .. }
            | CornerTool::FilletTwo { .. } => {
                key!("tool-fillet")
            }
            CornerTool::ChamferEqual { .. } | CornerTool::Chamfer { .. } | CornerTool::ChamferAngle { .. } => {
                key!("tool-chamfer")
            }
        }),
        SketchOp::SetCornerSize(_) => Phrase::new(key!("op-sketch-corner-size")),
        SketchOp::Offset(_) => Phrase::new(key!("tool-offset")),
        SketchOp::Mirror(_) => Phrase::new(key!("tool-mirror")),
        SketchOp::Transform(c) => Phrase::new(match c.how {
            ItemTransform::Move { .. } => key!("tool-move"),
            ItemTransform::Copy { .. } => key!("tool-copy"),
            ItemTransform::Rotate { .. } => key!("tool-rotate"),
            ItemTransform::Scale { .. } => key!("op-sketch-scale"),
        }),
        SketchOp::Pattern(_) => Phrase::new(key!("g-sketch-array")),
        SketchOp::DeletePattern(_) => Phrase::new(key!("op-sketch-pattern-delete")),
        SketchOp::Project(_) => Phrase::new(key!("sk-project")),
        SketchOp::ReleaseProjection(_) => Phrase::new(key!("op-sketch-projection-release")),
        SketchOp::RemoveProjection(_) => Phrase::new(key!("op-sketch-projection-remove")),
        SketchOp::LayProjections(_) => Phrase::new(key!("op-sketch-projections-lay")),
        SketchOp::DragPoints(_) => Phrase::new(key!("status-move-point")),
        SketchOp::PlacePoints(_) => Phrase::new(key!("op-place-points")),
        SketchOp::SetText(_) => Phrase::new(key!("tool-text")),
        SketchOp::SetNote(_) => Phrase::new(key!("opt-note")),
        SketchOp::SetFigure(_) => Phrase::new(key!("op-sketch-figure-size")),
        SketchOp::ReferencePoint(_) => Phrase::new(key!("op-sketch-reference-point")),
        SketchOp::SwitchDimension(_) => Phrase::new(key!("op-sketch-switch-dimension")),
        SketchOp::MoveNote(_) => Phrase::new(key!("op-sketch-move-note")),
        SketchOp::SetNodeTangent(_) => Phrase::new(key!("op-sketch-node-tangent")),
        SketchOp::Stitch(_) => Phrase::new(key!("op-sketch-stitch")),
        SketchOp::MoveToComponent(c) => Phrase::new(key!("op-sketch-move-to-component"))
            .with("name", qymcad_doc::display_name_arg(&view, AnyId::Sketch(c.sketch))),
        SketchOp::AcceptFoundByPlace(c) => Phrase::new(key!("op-sketch-accept-found"))
            .with("name", qymcad_doc::display_name_arg(&view, AnyId::Sketch(c.sketch))),
    }
}

/// The words said once a delete of `items` from a sketch is done, as the released sketch said them
/// (`delete_selected_in`): a text, a note, or a constraint or dimension when only those went; "Deleted" when geometry
/// went, or several kinds. Every door of a delete in a sketch (the key, the delete tool) says these.
#[must_use]
pub fn deleted_said(items: &SketchItems) -> Phrase {
    let all =
        items.points.len() + items.entities.len() + items.constraints.len() + items.texts.len() + items.notes.len();
    let only = |count: usize| count > 0 && count == all;
    Phrase::new(if only(items.texts.len()) {
        key!("in-text-deleted")
    } else if only(items.notes.len()) {
        key!("in-note-deleted")
    } else if only(items.constraints.len()) {
        key!("in-constraint-deleted")
    } else {
        key!("in-deleted")
    })
}
