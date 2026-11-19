//! The pair of curves a corner stands between: the end they share, where the corner of two curves that do not meet is
//! looked for, and the straight joint a line joining the set would be cut against.

use super::{
    Arg, EntityRec, Id, Phrase, Point2, SketchPointRec, SketchRec, SlotValue, corner_pairs, curve_of, curves, ends_of,
    key, place_of, point_rec_of,
};

/// Two curves.
#[derive(Clone, Copy)]
pub(super) struct Pair {
    /// The first.
    pub(super) first: Id<EntityRec>,
    /// The second.
    pub(super) second: Id<EntityRec>,
}

/// The end two curves share.
pub(super) fn shared_end(sketch: &SketchRec, pair: Pair) -> Option<Id<SketchPointRec>> {
    let first = ends_of(sketch, pair.first)?;
    let second = ends_of(sketch, pair.second)?;
    [first.start, first.end].into_iter().find(|end| second.has(*end))
}

/// Where the corner of the crossing of two curves that do not meet is looked for: between the places they were
/// clicked, else between their nearest ends.
pub(super) fn pair_near(values: &[SlotValue], sketch: &SketchRec, pair: Pair) -> Option<Point2> {
    let clicked: Vec<Point2> = values
        .iter()
        .filter(|value| matches!(value, SlotValue::Sheet(_)))
        .filter_map(|value| place_of(value, sketch))
        .collect();
    if let [first, second] = clicked[..] {
        return Some(first.lerp(second, 0.5));
    }
    let first = ends_of(sketch, pair.first)?;
    let second = ends_of(sketch, pair.second)?;
    let place = |id| sketch.point_at(id);
    let mut best: Option<Nearest> = None;
    for a in [first.start, first.end].into_iter().filter_map(place) {
        for b in [second.start, second.end].into_iter().filter_map(place) {
            let gap = a.distance(b);
            if best.is_none_or(|best| gap < best.gap) {
                best = Some(Nearest { middle: a.lerp(b, 0.5), gap });
            }
        }
    }
    best.map(|best| best.middle)
}

/// The middle of two nearest ends and how far apart they stand.
#[derive(Clone, Copy)]
struct Nearest {
    middle: Point2,
    gap: f64,
}

/// THE POINT AT WHICH A LINE JOINING THE SET STANDS AT A STRAIGHT JOINT: an end of the line clicked where two lines of
/// the set, not spoken for by a corner named at that point, run on along one straight. The corners at a point are cut
/// two at a time, and this line would be cut against a joint that has no corner, so it is not taken and the point is
/// named.
pub(super) fn straight_joint_in_the_way(held: &[SlotValue], value: &SlotValue, sketch: &SketchRec) -> Option<Point2> {
    let line = curve_of(value)?;
    let ends = ends_of(sketch, line)?;
    let spoken: Vec<Id<SketchPointRec>> = held.iter().filter_map(point_rec_of).collect();
    let chosen: Vec<Id<EntityRec>> = curves(held).into_iter().filter(|curve| *curve != line).collect();
    let joint = [ends.start, ends.end].into_iter().find(|point| {
        if spoken.contains(point) {
            return false;
        }
        let there: Vec<Id<EntityRec>> = chosen
            .iter()
            .copied()
            .filter(|curve| ends_of(sketch, *curve).is_some_and(|e| e.start == *point || e.end == *point))
            .collect();
        there.iter().enumerate().any(|(i, first)| {
            there[i + 1..].iter().any(|second| corner_pairs(sketch, &[*first, *second]).straight.contains(point))
        })
    })?;
    sketch.point_at(joint)
}

/// The words of a line not taken at a straight joint at `at`: the point's two coordinates as lengths shown alone, as
/// the released words named it (`corner_point_name`), without the second pair of brackets they wrapped it in.
pub(super) fn straight_joint(at: Point2) -> Phrase {
    Phrase::new(key!("sk-corner-straight")).with("x", Arg::length_digits(at.x)).with("y", Arg::length_digits(at.y))
}
