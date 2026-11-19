//! WHERE A NEW LINEAR DIMENSION STANDS: off the shape it measures, outside it. The one door every dimension laid in a
//! sketch passes ([`super::work::Work::constraint_with`]): a dimension of a side of a shape - a rectangle drawn by two
//! corners, from its centre or by three points, a polygon, a slot, a chamfer's leg - stands away from the middle of the
//! shape, whichever way its corners go round and however it is turned. The released program stood the width and the
//! height of a rectangle a fifth of the shorter side out (`dimension_rect`), and only for corners going round
//! anticlockwise. Reported behaviour: the sizes of a rectangle drawn by three points stood inside it.

use std::collections::BTreeSet;

use qymcad_doc::{ConstraintKind, DimLabel, DistanceAxis, Id, LabelAlong, LabelStand, SketchPointRec, SketchRec};
use qymcad_math::{Length, Point2, Vec2};

/// The share of the shorter side of a shape its dimensions stand out from it, as released: a fifth.
const OUT_SHARE: f64 = 0.2;

/// The label of a new dimension of `kind` in `sketch` standing outside the shape its ends are on; `None` for a
/// dimension that is not linear, or whose ends are on no shape of three points or more (a lone line), where the view's
/// own place stands.
pub(super) fn outward(sketch: &SketchRec, kind: &ConstraintKind) -> Option<DimLabel> {
    let ConstraintKind::Distance { first, second, axis } = kind else { return None };
    let at = |id: Id<SketchPointRec>| sketch.point_at(id);
    let (from, to) = (at(*first)?, at(*second)?);
    let shape: Vec<Point2> = joined(sketch, *first).into_iter().filter_map(at).collect();
    if shape.len() < 3 {
        return None;
    }
    let count = qymcad_value::real(shape.len());
    let sum = shape.iter().fold(Vec2::ZERO, |sum, point| sum + (*point - Point2::ORIGIN));
    let middle = Point2::ORIGIN + sum * (1.0 / count);
    let (low, high) = shape.iter().fold((shape[0], shape[0]), |(low, high), p| {
        (Point2 { x: low.x.min(p.x), y: low.y.min(p.y) }, Point2 { x: high.x.max(p.x), y: high.y.max(p.y) })
    });
    let shorter = (high.x - low.x).min(high.y - low.y);
    let length = from.distance(to);
    let out = OUT_SHARE * if shorter > 0.0 { shorter.min(length) } else { length };
    if out <= 0.0 {
        return None;
    }
    let half = from.lerp(to, 0.5);
    // a positive stand goes down, right, or to the right of the way from the first end to the second (the pick lays it
    // so): the sign that points away from the middle of the shape
    let away = match axis {
        DistanceAxis::Horizontal => half.y < middle.y,
        DistanceAxis::Vertical => half.x > middle.x,
        DistanceAxis::Aligned => {
            let way = to - from;
            let right = Vec2 { x: way.y, y: -way.x };
            (half - middle).dot(right) > 0.0
        }
    };
    let stand = if away { out } else { -out };
    Some(DimLabel { stand: LabelStand::Off(Length::mm(stand)), along: LabelAlong::Default })
}

/// Every point joined to `start` by the curves of `sketch`: the shape it is a point of.
fn joined(sketch: &SketchRec, start: Id<SketchPointRec>) -> BTreeSet<Id<SketchPointRec>> {
    let mut found = BTreeSet::from([start]);
    let mut grew = true;
    while grew {
        grew = false;
        for entity in sketch.entities.iter() {
            let points = entity.kind.points();
            if points.iter().any(|point| found.contains(point)) {
                for point in points {
                    grew |= found.insert(point);
                }
            }
        }
    }
    found
}
