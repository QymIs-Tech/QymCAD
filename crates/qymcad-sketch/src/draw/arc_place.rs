//! THE PLACE OF AN ARC IN ITS BOX: the coordinates of its centre and the angles of its two ends, shown when an arc is
//! reopened, set on Enter by placing its centre and ends where typed ([`qymcad_ops::PlacePoints`]) - its radius is
//! the round box's own, kept as a dimension. Nothing here lays a dimension: a centre or an angle typed stays free to
//! move. The one job owned here: reading an arc's place into the box and turning the typed place into the request.

use qymcad_doc::{AnyId, ArcPoints, ConstraintKind, EntityKind, EntityRec, SketchRec};
use qymcad_math::{Angle, Point2, Vec2};
use qymcad_ops::{BatchStep, OpRequest, PlacePoints, PointPlace, SketchOp, SketchSize, StepDoes};
use qymcad_phrase::key;
use qymcad_tool::{FieldKey, FieldOrigin, FieldSpec, OpField, ToolRead, ToolState};

use super::frame::named;
use super::sizes::{reopened, size_field};
use qymcad_tool::kit::KitFault;

/// The fields of the place of an arc.
pub(super) struct ArcPlace {
    /// The X of its centre.
    centre_x: FieldKey,
    /// The Y of its centre.
    centre_y: FieldKey,
    /// The angle of its start from the X axis, degrees.
    start: FieldKey,
    /// The angle of its end from the X axis, degrees.
    end: FieldKey,
}

/// An arc of a sketch: its points and where they stand.
struct Placed {
    /// The points of the arc.
    points: ArcPoints,
    /// Where its centre stands.
    centre: Point2,
    /// Where its start stands.
    start: Point2,
    /// Where its end stands.
    end: Point2,
}

impl ArcPlace {
    /// The fields, their names checked.
    pub(super) fn new() -> Result<ArcPlace, KitFault> {
        Ok(ArcPlace {
            centre_x: named("centre-x", FieldKey::new)?,
            centre_y: named("centre-y", FieldKey::new)?,
            start: named("start-angle", FieldKey::new)?,
            end: named("end-angle", FieldKey::new)?,
        })
    }

    /// The four fields, shown when an arc is reopened.
    pub(super) fn fields(&self) -> Vec<FieldSpec> {
        let centre = OpField::SketchSize(SketchSize::ArcCentre);
        let angle = OpField::SketchSize(SketchSize::ArcEndAngle);
        vec![
            size_field(self.centre_x.clone(), key!("sk-arc-centre-x"), centre),
            size_field(self.centre_y.clone(), key!("sk-arc-centre-y"), centre),
            size_field(self.start.clone(), key!("sk-arc-start-angle"), angle),
            size_field(self.end.clone(), key!("sk-arc-end-angle"), angle),
        ]
    }

    /// The keys of the fields, in the order of the box.
    pub(super) fn keys(&self) -> Vec<&FieldKey> {
        vec![&self.centre_x, &self.centre_y, &self.start, &self.end]
    }

    /// Whether the arc `record` names has a place the box can show and set.
    pub(super) fn places(record: AnyId, read: &ToolRead<'_>) -> bool {
        placed(record, read).is_some()
    }

    /// The centre and the angles of the ends of the arc `record` names, as they stand.
    pub(super) fn read(&self, record: AnyId, read: &ToolRead<'_>, state: &mut ToolState) {
        let Some(arc) = placed(record, read) else { return };
        let angle = |at: Point2| (at - arc.centre).heading().to_degrees();
        state.fields.insert(self.centre_x.clone(), reopened(arc.centre.x));
        state.fields.insert(self.centre_y.clone(), reopened(arc.centre.y));
        state.fields.insert(self.start.clone(), reopened(angle(arc.start)));
        state.fields.insert(self.end.clone(), reopened(angle(arc.end)));
    }

    /// The step that places the arc `record` names as typed: its centre at the typed coordinates, its ends at the
    /// typed angles on the circle of `radius` about it. `None` while no field of the place was typed (an untouched box
    /// lays nothing) or a field holds no number.
    pub(super) fn step(&self, state: &ToolState, read: &ToolRead<'_>, record: AnyId, radius: f64) -> Option<BatchStep> {
        let typed = |key: &FieldKey| {
            state.fields.get(key).is_some_and(|entry| matches!(entry.origin, FieldOrigin::Typed | FieldOrigin::Dragged))
        };
        if !self.keys().into_iter().any(typed) {
            return None;
        }
        let arc = placed(record, read)?;
        let number = |key: &FieldKey| read.number(state.input(key)?).ok();
        let centre = Point2 { x: number(&self.centre_x)?, y: number(&self.centre_y)? };
        let on_round = |degrees: f64| centre + Vec2::at_heading(Angle::degrees(degrees)) * radius;
        let places = vec![
            PointPlace { point: arc.points.centre, to: centre },
            PointPlace { point: arc.points.start, to: on_round(number(&self.start)?) },
            PointPlace { point: arc.points.end, to: on_round(number(&self.end)?) },
        ];
        let sketch = read.doc.sketch_of(record)?;
        let request = OpRequest::Sketch(SketchOp::PlacePoints(PlacePoints { sketch, places }));
        Some(BatchStep { at: None, does: StepDoes::Request(request) })
    }
}

/// The arc `record` names - the arc itself, or the radius dimension about its centre the round box edits - with where
/// its points stand. A dimension whose centre more than one curve stands on (the pieces of a circle cut apart keep one
/// centre) names none: which of them it is no field can tell, and its place is not shown.
fn placed(record: AnyId, read: &ToolRead<'_>) -> Option<Placed> {
    let sketch = read.doc.sketch(read.doc.sketch_of(record)?)?;
    let points = arc_points(sketch, record)?;
    Some(Placed {
        points,
        centre: sketch.point_at(points.centre)?,
        start: sketch.point_at(points.start)?,
        end: sketch.point_at(points.end)?,
    })
}

/// The points of the arc `record` names in `sketch`.
fn arc_points(sketch: &SketchRec, record: AnyId) -> Option<ArcPoints> {
    let is_arc = |entity: &EntityRec| match entity.kind {
        EntityKind::Arc(arc) => Some(arc),
        EntityKind::Line(_) | EntityKind::Circle { .. } | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => {
            None
        }
    };
    if let AnyId::Entity(entity) = record {
        return is_arc(sketch.entities.get(entity)?);
    }
    let AnyId::Constraint(constraint) = record else { return None };
    let ConstraintKind::Diameter { centre, .. } = &sketch.constraints.get(constraint)?.kind else { return None };
    let mut rounds = sketch.rounds_about(*centre);
    let only = rounds.next()?;
    if rounds.next().is_some() {
        return None;
    }
    is_arc(only)
}
