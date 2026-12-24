//! Whether an end of a curve may move: what holds it in place, and what only puts it where it stands and is let go
//! when the end moves.

use super::{BTreeSet, ConstraintKind, EntityRec, Id, SketchPointRec, SketchRec};

/// Whether the end `end` of a curve is held by something but the direction of a line, as the released `end_held`
/// judged: another curve ends there, or a constraint holds the point that neither turns a line ([`turns_a_line`]) nor
/// only puts the end where it stands ([`places_the_end`]) - an anchor, a dimension. Reported behaviour: a line whose
/// end a dimension of 10 held was extended to the line across at 20, the dimension left off.
pub(super) fn end_joined(sketch: &SketchRec, entity: Id<EntityRec>, end: Id<SketchPointRec>) -> bool {
    if sketch.entities.iter().any(|e| e.id != entity && e.kind.stands_on(|on| on == end)) {
        return true;
    }
    let ends_a_curve: BTreeSet<Id<SketchPointRec>> = sketch.entities.iter().flat_map(|e| e.kind.points()).collect();
    let place = EndPlace { end, ends_a_curve: &ends_a_curve };
    sketch
        .constraints
        .iter()
        .any(|c| c.kind.ties_point(end) && !turns_a_line(&c.kind) && !places_the_end(&c.kind, place))
}

/// Whether a constraint holds only the direction of a line: level, upright, an orientation, parallel, perpendicular,
/// collinear, the angle between two lines. An end it names may still move along the line; the angle of three points
/// measures at its points and holds them.
fn turns_a_line(kind: &ConstraintKind) -> bool {
    matches!(
        kind,
        ConstraintKind::Horizontal { .. }
            | ConstraintKind::Vertical { .. }
            | ConstraintKind::Orientation { .. }
            | ConstraintKind::Parallel { .. }
            | ConstraintKind::Perpendicular { .. }
            | ConstraintKind::Collinear { .. }
            | ConstraintKind::AngleLines { .. }
    )
}

/// The end of a curve an extension moves, and the points that end a curve of the sketch.
#[derive(Clone, Copy)]
pub(in crate::sketch) struct EndPlace<'a> {
    pub(in crate::sketch) end: Id<SketchPointRec>,
    pub(in crate::sketch) ends_a_curve: &'a BTreeSet<Id<SketchPointRec>>,
}

/// Whether a constraint only puts the end where it stands, so an extension lets it go ([`lift_place`]): a coincidence
/// with a point that ends no curve, the end held on a line, a circle, an ellipse or a curve, or at a middle. A
/// coincidence with the end of another curve is a corner and stays.
pub(in crate::sketch) fn places_the_end(kind: &ConstraintKind, place: EndPlace<'_>) -> bool {
    let EndPlace { end, ends_a_curve } = place;
    match kind {
        ConstraintKind::Coincident { first, second } => {
            (*first == end && !ends_a_curve.contains(second)) || (*second == end && !ends_a_curve.contains(first))
        }
        ConstraintKind::PointOnLine { point, .. }
        | ConstraintKind::PointOnCircle { point, .. }
        | ConstraintKind::PointOnEllipse { point, .. }
        | ConstraintKind::PointOnCurve { point, .. }
        | ConstraintKind::Midpoint { point, .. }
        | ConstraintKind::MidpointOnArc { point, .. } => *point == end,
        ConstraintKind::Fixed { .. }
        | ConstraintKind::FixedRadius { .. }
        | ConstraintKind::Horizontal { .. }
        | ConstraintKind::Vertical { .. }
        | ConstraintKind::Orientation { .. }
        | ConstraintKind::Distance { .. }
        | ConstraintKind::Parallel { .. }
        | ConstraintKind::Perpendicular { .. }
        | ConstraintKind::Equal { .. }
        | ConstraintKind::Angle { .. }
        | ConstraintKind::Collinear { .. }
        | ConstraintKind::Tangent { .. }
        | ConstraintKind::CircleTangent { .. }
        | ConstraintKind::Symmetric { .. }
        | ConstraintKind::EqualRadius { .. }
        | ConstraintKind::TangentCurves { .. }
        | ConstraintKind::Concentric { .. }
        | ConstraintKind::AngleLines { .. }
        | ConstraintKind::Diameter { .. }
        | ConstraintKind::DistancePL { .. }
        | ConstraintKind::EdgeDistance { .. }
        | ConstraintKind::CurveDistance { .. }
        | ConstraintKind::ArcLength { .. } => false,
    }
}
