//! THE ROOM A SIZE OF A CUT CORNER HAS: a rounding or a bevel whose size, changed, would touch a side past its far end
//! turns that side round, and the drawing crosses itself with every constraint met. The one job owned here: whether a
//! cut touches its straight sides between the sharp of the corner and their far ends. A side that is an arc or a
//! spline is not judged. Measured: a corner of a square of 10 rounded 2 and given 12 solves with both its sides 2 mm
//! long, run the other way.

use std::collections::BTreeSet;

use qymcad_curve2::Segment2;
use qymcad_doc::{
    ConstraintKind, ConstraintRec, DimensionValue, EntityKind, EntityRec, Evaluation, Id, LinePoints, SketchPointRec,
    SketchRec, ValueKey,
};
use qymcad_math::{Point2, tol};

use super::{
    Measures, ROUND_WAYS, Sides, cut_ends, cut_held, line_points, round_measure, same_measure, sharp_between,
    whole_line,
};

/// A sketch before a solve and after it.
#[derive(Clone, Copy)]
pub(in crate::sketch) struct Turned<'s> {
    /// Before.
    pub(in crate::sketch) was: &'s SketchRec,
    /// After.
    pub(in crate::sketch) now: &'s SketchRec,
}

/// The end at which a cut one of the dimensions `moved` sizes touches a side past its far end after the solve, and did
/// not before it; `None` where every cut stands between the sharp and the far ends.
pub(in crate::sketch) fn past_a_side(
    Turned { was, now }: Turned<'_>,
    moved: &[Id<ConstraintRec>],
) -> Option<Id<SketchPointRec>> {
    cuts_sized(now, moved).into_iter().find_map(|cut| {
        let past = CutAt::of(now, cut)?.past(now)?;
        let stood = was.entities.get(cut.id).and_then(|before| CutAt::of(was, before))?;
        stood.past(was).is_none().then_some(past)
    })
}

/// The end of the first side of a cut whose first leg, a value of `now` typed anew, is longer than its side from the
/// sharp to its far end; `None` where `moved` holds anything but sizes of that cut, or a dimension of the rest measures
/// from the end of the leg, so the side grows with it. Asked before the solve: the angle of a bevel is measured from
/// its first side, so past the far end of that side no drawing with the rest still meets it, and the solve moves a
/// whole square 4 mm instead.
pub(in crate::sketch) fn leg_past_its_side(
    sketch: &SketchRec,
    moved: &[Id<ConstraintRec>],
    now: &Evaluation,
) -> Option<Id<SketchPointRec>> {
    let [cut] = cuts_sized(sketch, moved)[..] else { return None };
    let sizes = |by: &ConstraintRec| sizes_cut(sketch, cut, by);
    let at = CutAt::of(sketch, cut)?;
    let held = cut_held(sketch, at.ends)?;
    let end = at.ends.start;
    let grows = sketch.constraints.iter().any(|c| c.dimension.is_some() && c.kind.ties_point(end) && !sizes(c));
    if grows || !moved.contains(&held.first) || !moved.iter().filter_map(|id| sketch.constraints.get(*id)).all(sizes) {
        return None;
    }
    let far = at.far_of(sketch, end)?;
    let key = ValueKey::Dimension(DimensionValue { sketch: sketch.id, constraint: held.first });
    (now.number(&key).ok()? > at.sharp.distance(far)).then_some(end)
}

/// The curves that are cuts of corners one of the dimensions `moved` sizes, looked for among those standing on a point
/// the dimensions name.
fn cuts_sized<'s>(sketch: &'s SketchRec, moved: &[Id<ConstraintRec>]) -> Vec<&'s EntityRec> {
    let sizes: Vec<&ConstraintRec> = moved.iter().filter_map(|id| sketch.constraints.get(*id)).collect();
    let mut named: BTreeSet<Id<SketchPointRec>> = BTreeSet::new();
    for by in &sizes {
        by.kind.each_point(&mut |point| {
            named.insert(point);
        });
    }
    if named.is_empty() {
        return Vec::new();
    }
    let near = sketch.entities.iter().filter(|curve| curve.kind.points().iter().any(|point| named.contains(point)));
    near.filter(|curve| sizes.iter().any(|by| sizes_cut(sketch, curve, by))).collect()
}

/// A cut where it stands: its ends on the sides, and the sharp of its corner.
struct CutAt {
    cut: Id<EntityRec>,
    ends: LinePoints,
    sharp: Point2,
}

impl CutAt {
    /// The cut `curve`; `None` for a curve that cuts no corner. An arc cuts the corner of the two lines it touches.
    fn of(sketch: &SketchRec, curve: &EntityRec) -> Option<CutAt> {
        if let EntityKind::Arc(arc) = &curve.kind {
            let ends = LinePoints { start: arc.start, end: arc.end };
            let centre = sketch.point_at(arc.centre)?;
            let side = |end| {
                let far = sketch.point_at(far_end(sketch, curve.id, end)?)?;
                let touch = sketch.point_at(end)?;
                let square = (touch - centre).unit()?.get().dot((far - touch).unit()?.get()).abs();
                (square <= tol::TANGENT.to_radians()).then_some(Segment2 { from: far, to: touch })
            };
            let sharp = sharp_between(&Sides { first: side(ends.start)?, second: side(ends.end)? })?;
            return Some(CutAt { cut: curve.id, ends, sharp });
        }
        let ends = cut_ends(sketch, curve.id)?;
        let sharp = cut_held(sketch, ends).map(|held| held.sharp).or_else(|| equal_legs(sketch, ends))?;
        Some(CutAt { cut: curve.id, ends, sharp: sketch.point_at(sharp)? })
    }

    /// Where the far end of the line touched at `end` stands, for a line on one straight with the sharp.
    fn far_of(&self, sketch: &SketchRec, end: Id<SketchPointRec>) -> Option<Point2> {
        let far = sketch.point_at(far_end(sketch, self.cut, end)?)?;
        let touch = sketch.point_at(end)?;
        let along = whole_line(Segment2 { from: far, to: touch })?;
        (along.nearest(self.sharp).point.distance(self.sharp) <= tol::WELD.mm).then_some(far)
    }

    /// The end the cut touches its side at past the far end of that side.
    fn past(&self, sketch: &SketchRec) -> Option<Id<SketchPointRec>> {
        [self.ends.start, self.ends.end].into_iter().find(|end| {
            let run = || {
                let touch = sketch.point_at(*end)?;
                Some((touch - self.sharp).dot(self.far_of(sketch, *end)? - touch))
            };
            run().is_some_and(|along| along < 0.0)
        })
    }
}

/// The far end of the line, but `cut`, that ends at `end`.
pub(super) fn far_end(sketch: &SketchRec, cut: Id<EntityRec>, end: Id<SketchPointRec>) -> Option<Id<SketchPointRec>> {
    sketch.entities.iter().filter(|side| side.id != cut).find_map(|side| {
        let line = line_points(sketch, side.id)?;
        if line.start == end {
            Some(line.end)
        } else if line.end == end {
            Some(line.start)
        } else {
            None
        }
    })
}

/// Whether the dimension `by` sizes `curve` as the cut of a corner: the radius, the chord or the length of an arc, a
/// leg or the angle of a bevel or of a rounding of two distances, the cut of a bevel of equal legs.
pub(super) fn sizes_cut(sketch: &SketchRec, curve: &EntityRec, by: &ConstraintRec) -> bool {
    if let EntityKind::Arc(arc) = curve.kind {
        return ROUND_WAYS
            .iter()
            .any(|way| same_measure(Measures { held: &by.kind, asked: &round_measure(*way, arc) }));
    }
    let Some(ends) = cut_ends(sketch, curve.id) else { return false };
    if cut_length(&by.kind, ends) {
        return equal_legs(sketch, ends).is_some();
    }
    cut_held(sketch, ends).is_some_and(|held| held.first == by.id || held.second == by.id)
}

/// Whether `kind` measures the line between `ends`.
fn cut_length(kind: &ConstraintKind, ends: LinePoints) -> bool {
    matches!(kind, ConstraintKind::Distance { first, second, .. }
        if (*first == ends.start && *second == ends.end) || (*first == ends.end && *second == ends.start))
}

/// The point the two ways to `ends` are held equal from: how a bevel of equal legs is kept.
fn equal_legs(sketch: &SketchRec, ends: LinePoints) -> Option<Id<SketchPointRec>> {
    sketch.constraints.iter().find_map(|tie| {
        let ConstraintKind::Equal { first, second } = &tie.kind else { return None };
        let from_one = first.start == second.start && first.end == ends.start && second.end == ends.end;
        from_one.then_some(first.start)
    })
}
