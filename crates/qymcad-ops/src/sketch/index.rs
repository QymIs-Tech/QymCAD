//! THE INDEX OF THE CONSTRAINTS OF A SKETCH a settle reads: the touchings not held at an end, the dimensions, and the
//! constraints naming each point - caught up from the one read before through the log of the store of constraints
//! ([`Caught`]), the records written read alone, instead of a pass over every constraint
//! for each. The one job owned here: what those three passes answer, the same bit for bit, read once a step.
//! Measured on a sketch of 400 rectangles: one more rectangle walked 65 records for each rectangle of the sketch, 30 of
//! them in these passes; with the index caught up, 40.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_doc::{ConstraintKind, ConstraintRec, Id, SketchPointRec, SketchRec};

use super::caught::{Caught, Learns};

/// The index of the constraints of one store.
#[derive(Clone, Debug, Default)]
pub(super) struct ConstraintIndex {
    /// The touchings not held at an end, by constraint.
    touchings: BTreeSet<Id<ConstraintRec>>,
    /// The constraints carrying a dimension.
    dimensions: BTreeSet<Id<ConstraintRec>>,
    /// The constraints naming each point.
    named: Named,
}

/// The constraints naming each point of a sketch, each constraint once.
#[derive(Clone, Debug, Default)]
pub(super) struct Named {
    by_point: BTreeMap<Id<SketchPointRec>, BTreeSet<Id<ConstraintRec>>>,
}

impl Named {
    /// The constraints naming `point`; none for a point no constraint names.
    pub(super) fn naming(&self, point: Id<SketchPointRec>) -> impl Iterator<Item = Id<ConstraintRec>> + '_ {
        self.by_point.get(&point).into_iter().flatten().copied()
    }

    /// How many constraints name `point`.
    pub(super) fn count(&self, point: Id<SketchPointRec>) -> usize {
        self.by_point.get(&point).map_or(0, BTreeSet::len)
    }
}

impl ConstraintIndex {
    /// THE INDEX OF `sketch`'s CONSTRAINTS, caught up from `kept` ([`Caught::up_to`]).
    pub(super) fn caught_up<'k>(
        kept: &'k mut Option<Caught<ConstraintRec, ConstraintIndex>>,
        sketch: &SketchRec,
    ) -> &'k ConstraintIndex {
        Caught::up_to(kept, &sketch.constraints).index
    }

    /// The touchings not held at an end, in the order of their constraints.
    pub(super) fn touchings(&self) -> impl Iterator<Item = Id<ConstraintRec>> + '_ {
        self.touchings.iter().copied()
    }

    /// The constraints carrying a dimension, in their order.
    pub(super) fn dimensions(&self) -> impl Iterator<Item = Id<ConstraintRec>> + '_ {
        self.dimensions.iter().copied()
    }

    /// The constraints naming each point.
    pub(super) fn named(&self) -> &Named {
        &self.named
    }
}

impl Learns<ConstraintRec> for ConstraintIndex {
    fn learn(&mut self, record: &ConstraintRec) {
        if matches!(record.kind, ConstraintKind::TangentCurves { at_end: None, .. }) {
            self.touchings.insert(record.id);
        }
        if record.dimension.is_some() {
            self.dimensions.insert(record.id);
        }
        record.kind.each_point(&mut |point| {
            self.named.by_point.entry(point).or_default().insert(record.id);
        });
    }

    fn forget(&mut self, record: &ConstraintRec) {
        self.touchings.remove(&record.id);
        self.dimensions.remove(&record.id);
        record.kind.each_point(&mut |point| {
            if let Some(naming) = self.named.by_point.get_mut(&point) {
                naming.remove(&record.id);
                if naming.is_empty() {
                    self.named.by_point.remove(&point);
                }
            }
        });
    }
}
