//! The free contours of a schema-2 document: the contours of its one list that no sketch holds, carried over as the
//! free contours of schema 3 under the ids schema 2 gave them. Schema 2 worked on such a contour as its polyline (its
//! offset, mirror, row, boolean, move, turn and scale all read and wrote the points), so the polyline is what is
//! carried: one straight curve between each two points, and back to the first for a closed one.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_curve2::{Curve, Segment2};
use qymcad_doc::{FreeContourRec, Id};
use qymcad_math::Point2;

use super::super::old::{Contour as OldContour, DocumentFile as OldDocument};
use super::id;
use crate::refusal::UpgradeRefusal;

/// Two points of a polyline nearer than this, in mm, make no curve: schema 2 kept a closing point equal to the first
/// in some contours, and a segment of no length is no curve of a contour.
const NO_LENGTH: f64 = 1e-9;

/// The free contours of `old`, by id: every contour of its list that no sketch names, laid as straight curves; a
/// contour of fewer than two distinct points has no curve and is not carried.
pub(crate) fn free_contours(old: &OldDocument) -> Result<BTreeMap<Id<FreeContourRec>, FreeContourRec>, UpgradeRefusal> {
    let in_sketches: BTreeSet<u64> = old.sketches.iter().flat_map(|s| s.contour_ids.iter().copied()).collect();
    let mut out = BTreeMap::new();
    for (raw, contour) in old.contour_ids.iter().zip(&old.contours) {
        if in_sketches.contains(raw) {
            continue;
        }
        let edges = polyline_curves(contour);
        if edges.is_empty() {
            continue;
        }
        let id = id::<FreeContourRec>(*raw)?;
        out.insert(id, FreeContourRec { id, edges });
    }
    Ok(out)
}

/// The polyline of a stored contour as straight curves: one between each two distinct points, and back to the first
/// for a closed one.
pub(crate) fn polyline_curves(contour: &OldContour) -> Vec<Curve> {
    let mut points: Vec<Point2> = contour.points.iter().map(|p| Point2 { x: p.x, y: p.y }).collect();
    if contour.closed
        && let Some(first) = points.first().copied()
    {
        points.push(first);
    }
    points
        .windows(2)
        .filter_map(|pair| match pair {
            [from, to] if from.distance(*to) > NO_LENGTH => Some(Curve::Line(Segment2 { from: *from, to: *to })),
            _ => None,
        })
        .collect()
}
