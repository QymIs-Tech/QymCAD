//! THE ROOM A SIZE OF A CUT CORNER HAS: a rounding or a bevel whose size, changed, would touch a side past its far end
//! turns that side round, and the drawing crosses itself with every constraint met. The one job owned here: whether a
//! cut touches its straight sides between the sharp of the corner and their far ends. A side that is an arc or a
//! spline is not judged. Measured: a corner of a square of 10 rounded 2 and given 12 solves with both its sides 2 mm
//! long, run the other way.

use std::collections::BTreeSet;

use qymcad_curve2::Segment2;
use qymcad_doc::{
    ConstraintRec, DimensionValue, EntityKind, EntityRec, Evaluation, Id, LinePoints, SketchPointRec, SketchRec,
    ValueKey,
};
use qymcad_math::{Point2, tol};

use super::{CutsKept, CutsRead, Moved, Sides, Sizing, cut_ends, line_points, sharp_between, whole_line};

/// A sketch before a solve and after it.
#[derive(Clone, Copy)]
pub(in crate::sketch) struct Turned<'s> {
    /// Before.
    pub(in crate::sketch) was: &'s SketchRec,
    /// After: the same curves and constraints as the cuts were read of.
    pub(in crate::sketch) now: &'s SketchRec,
}

/// The end at which a cut one of the dimensions `moved` sizes touches a side past its far end after the solve, and did
/// not before it; `None` where every cut stands between the sharp and the far ends.
pub(in crate::sketch) fn past_a_side(Turned { was, now }: Turned<'_>, moved: Moved<'_>) -> Option<Id<SketchPointRec>> {
    // the sketch before is read only where a cut stands past a side now
    let mut stood_by = CutsKept::default();
    cuts_sized(now, moved).into_iter().find_map(|cut| {
        let past = CutAt::of(now, moved.cuts, cut)?.past(now, moved.cuts)?;
        let before = was.entities.get(cut.id)?;
        let cuts = stood_by.caught_up(was);
        CutAt::of(was, cuts, before)?.past(was, cuts).is_none().then_some(past)
    })
}

/// The end of the first side of a cut whose first leg, a value of `now` typed anew, is longer than its side from the
/// sharp to its far end; `None` where `moved` holds anything but sizes of that cut, or a dimension of the rest measures
/// from the end of the leg, so the side grows with it. Asked before the solve: the angle of a bevel is measured from
/// its first side, so past the far end of that side no drawing with the rest still meets it, and the solve moves a
/// whole square 4 mm instead.
pub(in crate::sketch) fn leg_past_its_side(
    sketch: &SketchRec,
    moved: Moved<'_>,
    now: &Evaluation,
) -> Option<Id<SketchPointRec>> {
    let [cut] = cuts_sized(sketch, moved)[..] else { return None };
    let sizes = |by: &ConstraintRec| moved.cuts.sizes(sketch, Sizing { curve: cut, by });
    let at = CutAt::of(sketch, moved.cuts, cut)?;
    let held = moved.cuts.held(sketch, at.ends)?;
    let end = at.ends.start;
    let grows = sketch.constraints.iter().any(|c| c.dimension.is_some() && c.kind.ties_point(end) && !sizes(c));
    let all = || moved.sizes.iter().filter_map(|id| sketch.constraints.get(*id)).all(sizes);
    if grows || !moved.sizes.contains(&held.first) || !all() {
        return None;
    }
    let far = at.far_of(sketch, moved.cuts, end)?;
    let key = ValueKey::Dimension(DimensionValue { sketch: sketch.id, constraint: held.first });
    (now.number(&key).ok()? > at.sharp.distance(far)).then_some(end)
}

/// The curves that are cuts of corners one of the dimensions moved sizes, in the order of the records, looked for among
/// those standing on a point the dimension names.
fn cuts_sized<'s>(sketch: &'s SketchRec, moved: Moved<'_>) -> Vec<&'s EntityRec> {
    let mut found = BTreeSet::new();
    for by in moved.sizes.iter().filter_map(|id| sketch.constraints.get(*id)) {
        let beside = moved.cuts.beside(&sketch.entities, by);
        found.extend(beside.filter(|curve| moved.cuts.sizes(sketch, Sizing { curve, by })).map(|curve| curve.id));
    }
    found.into_iter().filter_map(|curve| sketch.entities.get(curve)).collect()
}

/// A cut where it stands: its ends on the sides, and the sharp of its corner.
struct CutAt {
    cut: Id<EntityRec>,
    ends: LinePoints,
    sharp: Point2,
}

impl CutAt {
    /// The cut `curve`; `None` for a curve that cuts no corner. An arc cuts the corner of the two lines it touches.
    fn of(sketch: &SketchRec, cuts: CutsRead<'_>, curve: &EntityRec) -> Option<CutAt> {
        if let EntityKind::Arc(arc) = &curve.kind {
            let ends = LinePoints { start: arc.start, end: arc.end };
            let centre = sketch.point_at(arc.centre)?;
            let side = |end| {
                let far = sketch.point_at(far_end(sketch, cuts, CutEnd { cut: curve.id, end })?)?;
                let touch = sketch.point_at(end)?;
                let square = (touch - centre).unit()?.get().dot((far - touch).unit()?.get()).abs();
                (square <= tol::TANGENT.to_radians()).then_some(Segment2 { from: far, to: touch })
            };
            let sharp = sharp_between(&Sides { first: side(ends.start)?, second: side(ends.end)? })?;
            return Some(CutAt { cut: curve.id, ends, sharp });
        }
        let ends = cut_ends(sketch, curve.id)?;
        let sharp = cuts.held(sketch, ends).map(|held| held.sharp).or_else(|| cuts.equal_from(sketch, ends))?;
        Some(CutAt { cut: curve.id, ends, sharp: sketch.point_at(sharp)? })
    }

    /// Where the far end of the line touched at `end` stands, for a line on one straight with the sharp.
    fn far_of(&self, sketch: &SketchRec, cuts: CutsRead<'_>, end: Id<SketchPointRec>) -> Option<Point2> {
        let far = sketch.point_at(far_end(sketch, cuts, CutEnd { cut: self.cut, end })?)?;
        let touch = sketch.point_at(end)?;
        let along = whole_line(Segment2 { from: far, to: touch })?;
        (along.nearest(self.sharp).point.distance(self.sharp) <= tol::WELD.mm).then_some(far)
    }

    /// The end the cut touches its side at past the far end of that side.
    fn past(&self, sketch: &SketchRec, cuts: CutsRead<'_>) -> Option<Id<SketchPointRec>> {
        [self.ends.start, self.ends.end].into_iter().find(|end| {
            let run = || {
                let touch = sketch.point_at(*end)?;
                Some((touch - self.sharp).dot(self.far_of(sketch, cuts, *end)? - touch))
            };
            run().is_some_and(|along| along < 0.0)
        })
    }
}

/// An end of a cut on a side.
#[derive(Clone, Copy)]
pub(super) struct CutEnd {
    /// The cut.
    pub(super) cut: Id<EntityRec>,
    /// The end.
    pub(super) end: Id<SketchPointRec>,
}

/// The far end of the line, but the cut, that ends where the cut touches it.
pub(super) fn far_end(sketch: &SketchRec, cuts: CutsRead<'_>, touching: CutEnd) -> Option<Id<SketchPointRec>> {
    let CutEnd { cut, end } = touching;
    cuts.curves_on(end).filter(|side| *side != cut).find_map(|side| {
        let line = line_points(sketch, side)?;
        if line.start == end {
            Some(line.end)
        } else if line.end == end {
            Some(line.start)
        } else {
            None
        }
    })
}
