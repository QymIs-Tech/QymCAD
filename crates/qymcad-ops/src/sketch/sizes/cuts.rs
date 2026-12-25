//! THE CUTS OF THE CORNERS OF A SKETCH BY THEIR POINTS: which curves stand on each point, and which dimension or tie
//! holds each end of a cut. The one job owned here: a cut of a corner and what holds it found by its points, both
//! indexes caught up from the settle before ([`Caught`]), so the sizes moved at once read the sketch once, and one size
//! moved reads the records written alone. Measured on 512 rectangles of two sizes each scaled whole: over 8 minutes by
//! a pass over the constraints for every curve beside every size.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use qymcad_doc::{
    ConstraintKind, ConstraintRec, EntityKind, EntityRec, Id, LinePoints, SketchPointRec, SketchRec, Store,
};

use super::super::caught::{Caught, Learns};
use super::{CutHeld, Measures, ROUND_WAYS, bevel_turned, cut_ends, leg_end, round_measure, same_measure, sharp_of};

/// The two indexes of the cuts of a sketch, kept from settle to settle.
#[derive(Clone, Debug, Default)]
pub(in crate::sketch) struct CutsKept {
    curves: Option<Caught<EntityRec, CurvesOn>>,
    ties: Option<Caught<ConstraintRec, CutTies>>,
}

impl CutsKept {
    /// The cuts of `sketch`, caught up from those kept ([`Caught::up_to`]).
    pub(in crate::sketch) fn caught_up(&mut self, sketch: &SketchRec) -> CutsRead<'_> {
        CutsRead {
            curves: Caught::up_to(&mut self.curves, &sketch.entities).index,
            ties: Caught::up_to(&mut self.ties, &sketch.constraints).index,
        }
    }
}

/// The curves standing on each point.
#[derive(Clone, Debug, Default)]
struct CurvesOn {
    by_point: BTreeMap<Id<SketchPointRec>, BTreeSet<Id<EntityRec>>>,
}

impl Learns<EntityRec> for CurvesOn {
    fn learn(&mut self, record: &EntityRec) {
        record.kind.each_point(|point| {
            self.by_point.entry(point).or_default().insert(record.id);
        });
    }

    fn forget(&mut self, record: &EntityRec) {
        record.kind.each_point(|point| {
            if let Entry::Occupied(mut on) = self.by_point.entry(point) {
                on.get_mut().remove(&record.id);
                if on.get().is_empty() {
                    on.remove();
                }
            }
        });
    }
}

/// What holds the ends of the cuts: the constraints of each, in the order of the records.
#[derive(Clone, Debug, Default)]
struct CutTies {
    /// The legs measured to each point.
    legs: BTreeMap<Id<SketchPointRec>, BTreeSet<Id<ConstraintRec>>>,
    /// The dimensions of the angle of each bevel line.
    angles: HashMap<LinePoints, BTreeSet<Id<ConstraintRec>>>,
    /// The ties holding the ways to the two ends of a cut equal from one point, by the ends.
    equal: HashMap<LinePoints, BTreeSet<Id<ConstraintRec>>>,
}

impl Learns<ConstraintRec> for CutTies {
    fn learn(&mut self, record: &ConstraintRec) {
        if let Some(end) = leg_end(record) {
            self.legs.entry(end).or_default().insert(record.id);
        }
        if let Some(line) = angle_line(record) {
            self.angles.entry(line).or_default().insert(record.id);
        }
        if let Some(ways) = equal_ways(&record.kind) {
            self.equal.entry(ways.ends).or_default().insert(record.id);
        }
    }

    // a key left with no constraint answers none
    fn forget(&mut self, record: &ConstraintRec) {
        if let Some(held) = leg_end(record).and_then(|end| self.legs.get_mut(&end)) {
            held.remove(&record.id);
        }
        if let Some(held) = angle_line(record).and_then(|line| self.angles.get_mut(&line)) {
            held.remove(&record.id);
        }
        if let Some(held) = equal_ways(&record.kind).and_then(|ways| self.equal.get_mut(&ways.ends)) {
            held.remove(&record.id);
        }
    }
}

/// The bevel line whose angle the dimension `held` measures.
fn angle_line(held: &ConstraintRec) -> Option<LinePoints> {
    bevel_turned(&held.kind).filter(|_| held.dimension.is_some())
}

/// Two ways from one point held equal.
struct EqualWays {
    /// The point.
    from: Id<SketchPointRec>,
    /// Where the ways end.
    ends: LinePoints,
}

/// The two ways `kind` holds equal, where they start at one point.
fn equal_ways(kind: &ConstraintKind) -> Option<EqualWays> {
    let ConstraintKind::Equal { first, second } = kind else { return None };
    let ways = EqualWays { from: first.start, ends: LinePoints { start: first.end, end: second.end } };
    (first.start == second.start).then_some(ways)
}

/// What holds the cuts of one sketch, by the points of the cuts. True while the curves and the constraints of the
/// sketch stay: the points may move.
#[derive(Clone, Copy, Debug)]
pub(in crate::sketch) struct CutsRead<'k> {
    curves: &'k CurvesOn,
    ties: &'k CutTies,
}

impl CutsRead<'_> {
    /// The curves standing on `point`, in the order of the records.
    pub(in crate::sketch) fn curves_on(&self, point: Id<SketchPointRec>) -> impl Iterator<Item = Id<EntityRec>> + '_ {
        self.curves.by_point.get(&point).into_iter().flatten().copied()
    }

    /// The curves of `curves` standing on a point the dimension `by` names, in the order of the records.
    pub(super) fn beside<'s>(
        &self,
        curves: &'s Store<EntityRec>,
        by: &ConstraintRec,
    ) -> impl Iterator<Item = &'s EntityRec> {
        let mut near = BTreeSet::new();
        by.kind.each_point(&mut |point| near.extend(self.curves_on(point)));
        near.into_iter().filter_map(|curve| curves.get(curve))
    }

    /// What holds the cut of the ends `ends`; `None` for a curve that is no cut. The sharp of a cut is the end of no
    /// curve: a line dimensioned from a corner of the drawing is no bevel. Nor is a side cut back, whose one end a leg
    /// is measured to, nor a line both ends of which are dimensioned from the frame or from points apart.
    pub(super) fn held(&self, sketch: &SketchRec, ends: LinePoints) -> Option<CutHeld> {
        let leg = |end| self.ties.legs.get(&end).and_then(BTreeSet::first).copied();
        let first = leg(ends.start)?;
        let sharp = sharp_of(sketch, first)?;
        let drawn = sketch.frame.holds(sharp) || self.curves.by_point.contains_key(&sharp);
        let second = match leg(ends.end) {
            Some(leg) => Some(leg).filter(|leg| sharp_of(sketch, *leg) == Some(sharp)),
            None => self.ties.angles.get(&ends).and_then(BTreeSet::first).copied(),
        }?;
        (!drawn).then_some(CutHeld { sharp, first, second })
    }

    /// The point the two ways to `ends` are held equal from: how a bevel of equal legs is kept.
    pub(super) fn equal_from(&self, sketch: &SketchRec, ends: LinePoints) -> Option<Id<SketchPointRec>> {
        let tie = *self.ties.equal.get(&ends)?.first()?;
        equal_ways(&sketch.constraints.get(tie)?.kind).map(|ways| ways.from)
    }

    /// Whether the dimension `by` sizes `curve` as the cut of a corner: the radius, the chord or the length of an arc,
    /// a leg or the angle of a bevel or of a rounding of two distances, the cut of a bevel of equal legs.
    pub(super) fn sizes(&self, sketch: &SketchRec, Sizing { curve, by }: Sizing<'_>) -> bool {
        if let EntityKind::Arc(arc) = curve.kind {
            return ROUND_WAYS
                .iter()
                .any(|way| same_measure(Measures { held: &by.kind, asked: &round_measure(*way, arc) }));
        }
        let Some(ends) = cut_ends(sketch, curve.id) else { return false };
        if cut_length(&by.kind, ends) {
            return self.equal_from(sketch, ends).is_some();
        }
        self.held(sketch, ends).is_some_and(|held| held.first == by.id || held.second == by.id)
    }
}

/// A dimension asked of a curve.
#[derive(Clone, Copy)]
pub(super) struct Sizing<'k> {
    /// The curve.
    pub(super) curve: &'k EntityRec,
    /// The dimension.
    pub(super) by: &'k ConstraintRec,
}

/// Whether `kind` measures the line between `ends`.
fn cut_length(kind: &ConstraintKind, ends: LinePoints) -> bool {
    matches!(kind, ConstraintKind::Distance { first, second, .. }
        if (*first == ends.start && *second == ends.end) || (*first == ends.end && *second == ends.start))
}
