//! THE POINTS A DIMENSION STANDS ON BY ITSELF: a dimension from the middle of a line or of an arc, or from a quadrant
//! of a circle, stands on a point made there for it ([`PointMade::ForDimension`]) and held by the ties of that place.
//! The point and its ties are the dimension's own: the view draws neither a dot nor a badge for them, the card does not
//! list the ties, a hole by the points of the sketch does not drill there, and they go when the last dimension on the
//! point goes. A point the person drew at a middle stays theirs, whatever stands on it.

use std::collections::BTreeSet;

use super::{ConstraintKind, ConstraintRec, PointMade, SketchPointRec, SketchRec};
use crate::Id;

/// The points the dimensions of a sketch stand on by themselves, and the ties that hold them there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DimensionAnchors {
    /// The points.
    pub points: BTreeSet<Id<SketchPointRec>>,
    /// The ties holding them at their places.
    pub ties: BTreeSet<Id<ConstraintRec>>,
}

impl SketchRec {
    /// THE POINTS THE DIMENSIONS STAND ON BY THEMSELVES ([`DimensionAnchors`]): the points made for a dimension, and
    /// the constraints that are no dimension tying them - the ties of their places.
    #[must_use]
    pub fn dimension_anchors(&self) -> DimensionAnchors {
        let points: BTreeSet<Id<SketchPointRec>> =
            self.points.iter().filter(|p| p.made == PointMade::ForDimension).map(|p| p.id).collect();
        let ties = self
            .constraints
            .iter()
            .filter(|c| c.dimension.is_none() && points.iter().any(|p| c.kind.ties_point(*p)))
            .map(|c| c.id)
            .collect();
        DimensionAnchors { points, ties }
    }

    /// Whether `constraint` is a tie of the place of a point made for a dimension ([`SketchRec::dimension_anchors`]):
    /// the middle of a line or of an arc, a circle, or the level or upright of its centre the point is held at.
    #[must_use]
    pub fn ties_an_anchor(&self, constraint: &ConstraintRec) -> bool {
        let point = match constraint.kind {
            ConstraintKind::Midpoint { point, .. }
            | ConstraintKind::MidpointOnArc { point, .. }
            | ConstraintKind::PointOnCircle { point, .. }
            | ConstraintKind::Horizontal { second: point, .. }
            | ConstraintKind::Vertical { second: point, .. } => point,
            ConstraintKind::Fixed { .. }
            | ConstraintKind::FixedRadius { .. }
            | ConstraintKind::Orientation { .. }
            | ConstraintKind::Coincident { .. }
            | ConstraintKind::Distance { .. }
            | ConstraintKind::Parallel { .. }
            | ConstraintKind::Perpendicular { .. }
            | ConstraintKind::Equal { .. }
            | ConstraintKind::Angle { .. }
            | ConstraintKind::Collinear { .. }
            | ConstraintKind::Tangent { .. }
            | ConstraintKind::CircleTangent { .. }
            | ConstraintKind::Symmetric { .. }
            | ConstraintKind::PointOnLine { .. }
            | ConstraintKind::EqualRadius { .. }
            | ConstraintKind::PointOnEllipse { .. }
            | ConstraintKind::PointOnCurve { .. }
            | ConstraintKind::TangentCurves { .. }
            | ConstraintKind::Concentric { .. }
            | ConstraintKind::AngleLines { .. }
            | ConstraintKind::Diameter { .. }
            | ConstraintKind::DistancePL { .. }
            | ConstraintKind::EdgeDistance { .. }
            | ConstraintKind::CurveDistance { .. }
            | ConstraintKind::ArcLength { .. } => return false,
        };
        self.points.get(point).is_some_and(|p| p.made == PointMade::ForDimension)
    }
}
