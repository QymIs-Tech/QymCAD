//! PARTS OF A SKETCH BY THEMSELVES: the parts that hold given rows, taken out of a problem as a problem of their own
//! that solves and ranks as inside the whole sketch.
//!
//! A row is judged by its own part and nothing else, so a row put to a sketch of thousands of curves is judged without
//! a walk over them. The thresholds of a solve scale with the size of the sketch, and a part judged by its own size
//! came out at another point than the solve of the whole puts it: the points farthest out come along.

use std::collections::BTreeSet;

use super::parts::{accept, parts};
use super::{ConstraintKey, PointVar, SketchProblem};

/// THE PARTS OF `problem` THAT HOLD ANY OF THE ROWS `keys`, taken out as a problem of their own, in the order they
/// stand in; none of the rows held leaves nothing but the size. The points standing farthest out in the whole sketch
/// come along with nothing holding them, so the parts alone are judged by the size of the whole and each solves to the
/// bits it solves to inside it.
#[must_use]
pub fn parts_with(problem: &SketchProblem, keys: &BTreeSet<ConstraintKey>) -> SketchProblem {
    let accepted = accept(problem);
    let asked = |place: &usize| accepted.constraints.get(*place).is_some_and(|row| keys.contains(&row.key));
    let mut points = farthest_out(&accepted.points);
    let mut radii = BTreeSet::new();
    let mut constraints = BTreeSet::new();
    for part in parts(&accepted).into_iter().filter(|part| part.constraints.iter().any(asked)) {
        points.extend(part.points);
        radii.extend(part.radii);
        constraints.extend(part.constraints);
    }
    SketchProblem {
        points: points.iter().filter_map(|i| accepted.points.get(*i).copied()).collect(),
        radii: radii.iter().filter_map(|j| accepted.radii.get(*j).copied()).collect(),
        constraints: constraints.iter().filter_map(|k| accepted.constraints.get(*k).copied().cloned()).collect(),
    }
}

/// The places of the points the size of a sketch is read off: the lowest and the highest along each axis.
fn farthest_out(points: &[PointVar]) -> BTreeSet<usize> {
    let along = |read: fn(&PointVar) -> f64| {
        let by = |a: &usize, b: &usize| read(&points[*a]).total_cmp(&read(&points[*b]));
        [(0..points.len()).min_by(by), (0..points.len()).max_by(by)]
    };
    along(|p| p.at.x).into_iter().chain(along(|p| p.at.y)).flatten().collect()
}
