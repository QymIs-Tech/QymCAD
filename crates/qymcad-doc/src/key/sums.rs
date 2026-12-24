//! THE KEY OF A SKETCH BY WHAT WAS WRITTEN: the sum of each store of its items, carried from the revision before
//! through the log of the store. The one job owned here: feeding a sketch to the key bit for bit as its own
//! serialization feeds it, with only the records written read.

use serde::Serialize;

use super::digests::{StoreDigests, of_store};
use super::feed::{KeyHasher, MapSum, feed, open_struct};
use crate::Store;
use crate::record::Between;
use crate::records::SketchRec;

/// The sum of every store of a sketch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SketchSums {
    points: MapSum,
    entities: MapSum,
    constraints: MapSum,
    figures: MapSum,
    patterns: MapSum,
    texts: MapSum,
    notes: MapSum,
    projections: MapSum,
    offsets: MapSum,
    contours: MapSum,
}

/// The sketch of the revision before, and its sums.
#[derive(Clone, Copy)]
pub(super) struct Summed<'a> {
    pub(super) sketch: &'a SketchRec,
    pub(super) sums: &'a SketchSums,
}

/// How many fields a sketch is saved with.
const FIELDS: usize = 15;

impl SketchSums {
    /// The sums of `now`, the stores the revision before held caught up from it.
    pub(super) fn of(now: &SketchRec, before: Option<Summed<'_>>) -> SketchSums {
        let Some(Summed { sketch: was, sums }) = before else {
            return SketchSums {
                points: whole(&now.points),
                entities: whole(&now.entities),
                constraints: whole(&now.constraints),
                figures: whole(&now.figures),
                patterns: whole(&now.patterns),
                texts: whole(&now.texts),
                notes: whole(&now.notes),
                projections: whole(&now.projections),
                offsets: whole(&now.offsets),
                contours: whole(&now.contours),
            };
        };
        SketchSums {
            points: carried(Between { was: &was.points, now: &now.points }, sums.points),
            entities: carried(Between { was: &was.entities, now: &now.entities }, sums.entities),
            constraints: carried(Between { was: &was.constraints, now: &now.constraints }, sums.constraints),
            figures: carried(Between { was: &was.figures, now: &now.figures }, sums.figures),
            patterns: carried(Between { was: &was.patterns, now: &now.patterns }, sums.patterns),
            texts: carried(Between { was: &was.texts, now: &now.texts }, sums.texts),
            notes: carried(Between { was: &was.notes, now: &now.notes }, sums.notes),
            projections: carried(Between { was: &was.projections, now: &now.projections }, sums.projections),
            offsets: carried(Between { was: &was.offsets, now: &now.offsets }, sums.offsets),
            contours: carried(Between { was: &was.contours, now: &now.contours }, sums.contours),
        }
    }

    /// The digest of every store, the bits its serialization alone is digested to.
    pub(super) fn digests(&self) -> StoreDigests {
        StoreDigests {
            points: of_store(self.points),
            entities: of_store(self.entities),
            constraints: of_store(self.constraints),
            figures: of_store(self.figures),
            patterns: of_store(self.patterns),
            texts: of_store(self.texts),
            notes: of_store(self.notes),
            projections: of_store(self.projections),
            offsets: of_store(self.offsets),
            contours: of_store(self.contours),
        }
    }

    /// `sketch`, whose sums these are, fed as its serialization feeds it. The destructuring names every field: one added
    /// does not compile until it is fed here, and [`FIELDS`] counts them.
    pub(super) fn feed(&self, sketch: &SketchRec, hasher: &mut KeyHasher) {
        let SketchRec {
            id,
            name,
            plane,
            frame,
            source,
            points: _,
            entities: _,
            constraints: _,
            figures: _,
            patterns: _,
            texts: _,
            notes: _,
            projections: _,
            offsets: _,
            contours: _,
            remembered: _,
        } = sketch;
        open_struct(hasher);
        feed(id, hasher);
        feed(name, hasher);
        feed(plane, hasher);
        feed(frame, hasher);
        feed(source, hasher);
        self.points.feed_store(hasher);
        self.entities.feed_store(hasher);
        self.constraints.feed_store(hasher);
        self.figures.feed_store(hasher);
        self.patterns.feed_store(hasher);
        self.texts.feed_store(hasher);
        self.notes.feed_store(hasher);
        self.projections.feed_store(hasher);
        self.offsets.feed_store(hasher);
        self.contours.feed_store(hasher);
        hasher.count(FIELDS);
    }
}

/// The sum of every record of `store`.
fn whole<T: Serialize>(store: &Store<T>) -> MapSum {
    let mut sum = MapSum::default();
    for (id, record) in store.ids().zip(store.iter()) {
        sum.with(&id, record);
    }
    sum
}

/// The sum of the later of two states of a store from `sum`, that of the earlier: the records written taken out as they
/// were and put in as they are; summed whole where the log does not say.
fn carried<T: Serialize>(between: Between<'_, Store<T>>, mut sum: MapSum) -> MapSum {
    let Between { was, now } = between;
    let Some(written) = now.written_between(was).known() else { return whole(now) };
    for id in written {
        if let Some(record) = was.get(id) {
            sum.without(&id, record);
        }
        if let Some(record) = now.get(id) {
            sum.with(&id, record);
        }
    }
    sum
}
