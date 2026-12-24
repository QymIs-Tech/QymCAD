//! The points standing alone of a transform: moved, turned and scaled with the curves, their ties to what stays let
//! go of as the curves' are; copied as free points at their images.

use std::collections::BTreeSet;

use qymcad_doc::{Id, SketchPointRec, SketchRec};
use qymcad_math::Vec2;

use super::{Applied, Edit, Map2, Refusal, TransformItems, Work, moved_points};
use crate::held_points;

/// The points a move, a turn or a scale of `op` takes: the points of its curves ([`moved_points`]) and the points
/// standing alone it names, but the points no solve moves ([`held_points`]: the frame, a pinned point, what a
/// projection or an offset lays).
pub(in crate::sketch) fn moving(sketch: &SketchRec, op: &TransformItems) -> BTreeSet<Id<SketchPointRec>> {
    let held = held_points(sketch);
    let mut moved = moved_points(sketch, &op.entities);
    moved.extend(op.points.iter().copied().filter(|p| sketch.points.get(*p).is_some() && !held.contains(p)));
    moved
}

/// COPIES THE POINTS STANDING ALONE of a copy: a free point at the image of each, the source left where it stands.
/// Reported behaviour: a point drawn alone could be mirrored but not copied.
pub(super) fn copy_points(edit: &mut Edit<'_>, op: &TransformItems, by: Vec2) -> Result<Applied, Refusal> {
    let map = Map2::shift(by);
    let mut work = Work::open(edit, op.sketch)?;
    let free: Vec<Id<SketchPointRec>> = op.points.iter().copied().filter(|p| !work.sketch.frame.holds(*p)).collect();
    images(&mut work, &free, map)?;
    work.close()
}

/// LAYS A FREE POINT AT THE IMAGE OF EACH OF `points` through `map`, the sources left where they stand: what a copy, a
/// mirror and a pattern make of the points standing alone they take. A point not in the sketch lays nothing, so the
/// answer holds the points laid, in the order of `points`, and is not aligned with it; a point of the frame is taken
/// as any point, a caller that takes no frame point leaves it out first.
pub(in crate::sketch) fn images(
    work: &mut Work<'_, '_>,
    points: &[Id<SketchPointRec>],
    map: Map2,
) -> Result<Vec<Id<SketchPointRec>>, Refusal> {
    let mut laid = Vec::with_capacity(points.len());
    for point in points {
        if let Some(at) = work.at(*point) {
            laid.push(work.point(map.point(at))?);
        }
    }
    Ok(laid)
}
