//! A corner at the crossing of two curves: two curves that go through each other make four quarters there, and a
//! rounding or a bevel asked near the crossing takes the quarter the pointer stands in. The two pieces either side of
//! that quarter, one of each curve, are its sides ([`quarter`]); the check reads them from the curves as they stand
//! ([`Curve::halves_at`]), the write cuts the two curves at the crossing first ([`super::cut::cut_through`]) and then
//! cuts the corner of the two pieces as any corner is cut.
//!
//! The pieces of the other quarters go once the corner is cut, as far as the next crossing on each ([`drop_beyond`]):
//! kept, they stood joined at the sharp of the corner and a drag of it pulled them round. A piece that only joins a
//! side at its far end is the rest of a closed curve crossed once (a circle a line ends inside) and stays.

use core::f64::consts::TAU;

use qymcad_curve2::Curve;
use qymcad_doc::{AnyId, EntityRec, Id, Refusal, SketchPointRec, SketchRec};
use qymcad_math::{Vec2, tol};

use super::corner::Corner;
use super::cut::{Through, crossing_of, crossings, split};
use super::geometry::ends_of;
use super::work::Work;
use crate::CrossingAt;

/// Which of the two curves of a crossing a piece is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Which {
    /// The first curve of the request.
    First,
    /// The second.
    Second,
}

/// A piece leaving a crossing: which curve it is of and the way it leaves.
#[derive(Clone, Copy, Debug)]
struct Leaving {
    /// Which curve.
    of: Which,
    /// The way it leaves the crossing.
    way: Vec2,
}

/// The two pieces either side of a quarter: their places among the pieces handed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Quarter {
    /// The piece of the first curve.
    first: usize,
    /// The piece of the second curve.
    second: usize,
}

/// The quarter the way `toward` points into, from the crossing: the piece before it and the piece after it round the
/// turn. `None` where both are of one curve, or fewer than two pieces leave the crossing.
fn quarter(pieces: &[Leaving], toward: Vec2) -> Option<Quarter> {
    let angle = |v: Vec2| v.heading().to_radians().rem_euclid(TAU);
    let mut order: Vec<usize> = (0..pieces.len()).collect();
    order.sort_by(|a, b| angle(pieces[*a].way).total_cmp(&angle(pieces[*b].way)));
    let n = order.len();
    if n < 2 {
        return None;
    }
    let aim = angle(toward);
    let after = order.iter().position(|i| angle(pieces[*i].way) > aim).unwrap_or(0);
    let before = (after + n - 1) % n;
    let (a, b) = (order[before], order[after]);
    match (pieces[a].of, pieces[b].of) {
        (Which::First, Which::Second) => Some(Quarter { first: a, second: b }),
        (Which::Second, Which::First) => Some(Quarter { first: b, second: a }),
        (Which::First, Which::First) | (Which::Second, Which::Second) => None,
    }
}

/// The sides of the corner at a crossing, read from the curves as they stand: each a piece starting at the crossing.
pub(super) struct CrossingArms {
    /// The piece of the first curve.
    pub(super) first: Curve,
    /// The piece of the second curve.
    pub(super) second: Curve,
}

/// A piece of one of the two curves of a crossing.
struct Half {
    /// Which curve it is of.
    of: Which,
    /// The piece, starting at the crossing.
    curve: Curve,
}

/// The sides of the corner asked at the crossing of `op.first` and `op.second` nearest `op.near`.
pub(super) fn arms_at(sketch: &SketchRec, op: CrossingAt) -> Option<CrossingArms> {
    let at = crossing_of(sketch, op)?;
    let curve = |e: Id<EntityRec>| sketch.entities.get(e).and_then(|r| sketch.curve(r));
    let (a, b) = (curve(op.first)?, curve(op.second)?);
    let halves: Vec<Half> = a
        .halves_at(&b, at)
        .into_iter()
        .map(|curve| Half { of: Which::First, curve })
        .chain(b.halves_at(&a, at).into_iter().map(|curve| Half { of: Which::Second, curve }))
        .collect();
    let leaving: Vec<Leaving> = halves
        .iter()
        .filter_map(|h| Some(Leaving { of: h.of, way: h.curve.tangent(h.curve.range().from)?.get() }))
        .collect();
    if leaving.len() != halves.len() {
        return None;
    }
    let pick = quarter(&leaving, op.near - at)?;
    Some(CrossingArms { first: halves.get(pick.first)?.curve.clone(), second: halves.get(pick.second)?.curve.clone() })
}

/// The corner of the quarter `op.near` stands in, among the pieces two curves were cut into at their crossing.
pub(super) fn corner_of(work: &Work<'_, '_>, through: &Through, op: CrossingAt) -> Option<Corner> {
    let at = work.at(through.point)?;
    let mut pieces: Vec<Id<EntityRec>> = Vec::new();
    let mut leaving: Vec<Leaving> = Vec::new();
    let mut take = |of: Which, list: &[Id<EntityRec>]| {
        for entity in list {
            if let Some(way) = leaving_way(&work.sketch, *entity, through.point) {
                pieces.push(*entity);
                leaving.push(Leaving { of, way });
            }
        }
    };
    take(Which::First, &through.first);
    take(Which::Second, &through.second);
    let pick = quarter(&leaving, op.near - at)?;
    Some(Corner { point: through.point, first: *pieces.get(pick.first)?, second: *pieces.get(pick.second)? })
}

/// The way a curve ending at `point` leaves it; `None` where it does not end there.
fn leaving_way(sketch: &SketchRec, entity: Id<EntityRec>, point: Id<SketchPointRec>) -> Option<Vec2> {
    let record = sketch.entities.get(entity)?;
    let ends = ends_of(&record.kind)?;
    let curve = sketch.curve(record)?;
    let range = curve.range();
    if ends.start == point {
        Some(curve.tangent(range.from)?.get())
    } else if ends.end == point {
        Some(-curve.tangent(range.to)?.get())
    } else {
        None
    }
}

/// Cuts the pieces of the other quarters of the crossing `beyond` was cut at back to their next crossing, and answers
/// what goes: the ties true of no piece, and every piece still ending at the crossing point once the corner is cut, but
/// a piece whose far end joins only a side of the corner.
pub(super) fn drop_beyond(work: &mut Work<'_, '_>, beyond: Corner) -> Result<Vec<AnyId>, Refusal> {
    let mut gone = Vec::new();
    for half in still_there(work, beyond) {
        let record = work.sketch.entities.get(half);
        let (Some(curve), Some(ends)) =
            (record.and_then(|e| work.sketch.curve(e)), record.and_then(|e| ends_of(&e.kind)))
        else {
            continue;
        };
        let slack = tol::SAME_POINT.mm;
        let inside: Vec<_> = crossings(&work.sketch, half)
            .into_iter()
            .filter(|c| curve.ends().is_none_or(|e| c.at.distance(e.start) > slack && c.at.distance(e.end) > slack))
            .collect();
        let next = if ends.start == beyond.point {
            inside.iter().min_by(|a, b| a.t.total_cmp(&b.t))
        } else {
            inside.iter().max_by(|a, b| a.t.total_cmp(&b.t))
        };
        if let Some(cut) = next {
            gone.extend(split(work, half, cut.at)?.untrue);
        }
    }
    gone.extend(still_there(work, beyond).into_iter().map(AnyId::Entity));
    Ok(gone)
}

/// The pieces ending at the crossing point that are no side of the corner and do not only join a side.
fn still_there(work: &Work<'_, '_>, beyond: Corner) -> Vec<Id<EntityRec>> {
    let sketch = &work.sketch;
    sketch
        .entities
        .iter()
        .filter(|e| e.id != beyond.first && e.id != beyond.second)
        .filter_map(|e| {
            let ends = ends_of(&e.kind)?;
            let far = if ends.start == beyond.point {
                ends.end
            } else if ends.end == beyond.point {
                ends.start
            } else {
                return None;
            };
            (!joins_a_side_alone(sketch, Joining { half: e.id, far, corner: beyond })).then_some(e.id)
        })
        .collect()
}

/// A far end of a piece and the sides of the corner it may join.
#[derive(Clone, Copy)]
struct Joining {
    /// The piece.
    half: Id<EntityRec>,
    /// Its far end.
    far: Id<SketchPointRec>,
    /// The corner whose sides it may join.
    corner: Corner,
}

/// Whether the far end of a piece is the end of exactly one other curve, and that curve is a side of the corner.
fn joins_a_side_alone(sketch: &SketchRec, joining: Joining) -> bool {
    let there: Vec<Id<EntityRec>> = sketch
        .entities
        .iter()
        .filter(|e| e.id != joining.half)
        .filter(|e| ends_of(&e.kind).is_some_and(|ends| ends.has(joining.far)))
        .map(|e| e.id)
        .collect();
    matches!(there[..], [one] if one == joining.corner.first || one == joining.corner.second)
}
