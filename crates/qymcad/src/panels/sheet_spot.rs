//! WHERE THE BOX OF A SHAPE OF A SKETCH STANDS: by the shape it sizes, on the screen. The one job owned here: the spot
//! a box laid on the sheet stands by - the top right corner of the shape the tool edits, the whole shape kept clear -
//! from the curves of the record the box edits (a curve, the curves of a figure, the curve a dimension holds) or the
//! outline of a text; a dimension stands it by its caption and a note by its words as laid over the view, clear of
//! them (released: the box of a dimension stood by its label, of a note at the note).
//!
//! Reported behaviour: the box of the length of a line just drawn stood in the corner of the view, far from the line.

use qymcad_doc::{AnyId, DocView, EntityRec, Id, SketchRec};
use qymcad_math::{Length, Point2, Span2};
use qymcad_pick::{ElementRole, HitLayout, HitShape, Showing};
use qymcad_scene::SceneSketch;
use qymcad_ui::Spot;
use qymcad_view::Camera;

/// How far a curve sampled for its box may stray from the exact curve, mm: a tenth of a millimetre, below what a
/// point of the screen shows at the scales a sketch is drawn at.
const SAG: Length = Length { mm: 0.1 };

/// The spot of the box editing `record` by what is laid over the view for it this frame among `layouts`, drawn and
/// shown: the caption of a dimension, the words of a note.
/// `None` for a record with nothing laid.
pub(crate) fn laid_spot(layouts: &[&dyn HitLayout], record: AnyId) -> Option<Spot> {
    let role = if let AnyId::Constraint(constraint) = record {
        ElementRole::Dimension(constraint)
    } else if let AnyId::Note(note) = record {
        ElementRole::Note(note)
    } else {
        return None;
    };
    let laid = layouts.iter().flat_map(|layout| layout.elements()).find(|element| {
        element.role == role
            && element.shown == Showing::Shown
            && matches!(element.shape, HitShape::Label(_) | HitShape::Box(_))
    })?;
    qymcad_ui::shape_spot(&laid.shape)
}

/// The spot of the box editing `record` on the sheet of `sketch`, by `camera`: by the curves it names, or by the
/// outline of a text. `None` for a record that names
/// nothing shown on the sheet.
pub(crate) fn sheet_spot(doc: DocView<'_>, sketch: &SceneSketch, camera: &Camera, record: AnyId) -> Option<Spot> {
    let on_sheet: Vec<Point2> = if let AnyId::Text(text) = record {
        let Span2 { min, max } = sketch.texts.iter().find(|shown| shown.id == text)?.bounds;
        vec![min, Point2 { x: max.x, y: min.y }, max, Point2 { x: min.x, y: max.y }]
    } else {
        let curves = curves_of(doc.sketch(sketch.sketch)?, record)?;
        sketch
            .curves
            .iter()
            .filter(|shown| curves.contains(&shown.entity))
            .flat_map(|shown| shown.curve.polyline(SAG))
            .collect()
    };
    let on_screen: Vec<egui::Pos2> =
        on_sheet.into_iter().map(|at| qymcad_ui::pos_of(camera.project(sketch.lift(at)).screen)).collect();
    if on_screen.is_empty() {
        return None;
    }
    let subject = egui::Rect::from_points(&on_screen);
    Some(Spot { at: subject.right_top(), subject })
}

/// The curves `record` names: a curve, the curves of a figure, the curves through the points of a constraint.
fn curves_of(held: &SketchRec, record: AnyId) -> Option<Vec<Id<EntityRec>>> {
    if let AnyId::Entity(entity) = record {
        return Some(vec![entity]);
    }
    if let AnyId::Figure(figure) = record {
        return Some(held.figures.get(figure)?.curves.clone());
    }
    let AnyId::Constraint(constraint) = record else { return None };
    let mut points = Vec::new();
    held.constraints.get(constraint)?.kind.each_point(&mut |point| points.push(point));
    let through = held.entities.iter().filter(|entity| entity.kind.points().iter().any(|point| points.contains(point)));
    Some(through.map(|entity| entity.id).collect())
}
