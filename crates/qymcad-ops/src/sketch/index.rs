//! THE INDEX OF THE CONSTRAINTS OF A SKETCH a settle reads: the touchings not held at an end, the dimensions, and the
//! constraints naming each point - caught up from the one read before through the log of the store of constraints
//! ([`qymcad_doc::Store::written_since`]), the records written read alone, instead of a pass over every constraint
//! for each. The one job owned here: what those three passes answer, the same bit for bit, read once a step.
//! Measured on a sketch of 400 rectangles: one more rectangle walked 65 records for each rectangle of the sketch, 30 of
//! them in these passes; with the index caught up, 40. The index holds the store it describes, so the next write into
//! the constraints copies their table once - one copy against the passes it spares.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_doc::{ConstraintKind, ConstraintRec, Id, SketchPointRec, SketchRec, Store};
use qymcad_math::work::{WorkKind, did};

/// The index of the constraints of one store, and that store.
#[derive(Clone, Debug)]
pub(super) struct ConstraintIndex {
    /// The store described, as it stood when the index was caught up.
    store: Store<ConstraintRec>,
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
    /// THE INDEX OF `sketch`'s CONSTRAINTS, caught up from `kept`, the index read before, where the logs of the two
    /// stores reach back to one store ([`qymcad_doc::Store::written_between`]: the store read before, or a store it
    /// and the sketch were both copied from - a check settles a copy beside the run), else read whole; kept in `kept`
    /// for the next. Caught up through the log of the sketch alone, an index read for a check's copy is read whole
    /// again for the run: 20 480 records a step among 4 096 rectangles.
    pub(super) fn caught_up<'k>(kept: &'k mut Option<ConstraintIndex>, sketch: &SketchRec) -> &'k ConstraintIndex {
        let now = &sketch.constraints;
        let Some(mut index) = kept.take() else { return kept.insert(Self::of(sketch)) };
        let Some(ids) = now.written_between(&index.store).known() else { return kept.insert(Self::of(sketch)) };
        did(WorkKind::RecordWalked, ids.len());
        for id in &ids {
            index.forget(*id);
            if let Some(record) = now.get(*id) {
                index.learn(record);
            }
        }
        index.store = now.clone();
        kept.insert(index)
    }

    /// The index of `sketch`'s constraints, read whole: one pass over them.
    pub(super) fn of(sketch: &SketchRec) -> ConstraintIndex {
        did(WorkKind::RecordWalked, sketch.constraints.len());
        let mut index = ConstraintIndex {
            store: sketch.constraints.clone(),
            touchings: BTreeSet::new(),
            dimensions: BTreeSet::new(),
            named: Named::default(),
        };
        for record in sketch.constraints.iter() {
            index.learn(record);
        }
        index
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

    /// `record` taken into the index.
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

    /// The constraint `id` taken out of the index, as the store it describes held it.
    fn forget(&mut self, id: Id<ConstraintRec>) {
        self.touchings.remove(&id);
        self.dimensions.remove(&id);
        if let Some(record) = self.store.get(id) {
            record.kind.each_point(&mut |point| {
                if let Some(naming) = self.named.by_point.get_mut(&point) {
                    naming.remove(&id);
                    if naming.is_empty() {
                        self.named.by_point.remove(&point);
                    }
                }
            });
        }
    }
}
