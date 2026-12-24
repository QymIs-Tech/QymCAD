//! THE DIGESTS OF THE STORES OF THE SKETCHES, CARRIED FROM REVISION TO REVISION. The one job owned here: the digest
//! [`super::record_digest`] gives of every store of a sketch, with only the records written since the sketch was asked
//! last read. The recipe of the node of a sketch takes them at every start of a rebuild, one a frame of a drag: read
//! whole, the curves and the points of a drawing of 3236 curves were 5 % of a frame.

use std::collections::BTreeMap;

use super::feed::{KeyHasher, MapSum};
use super::sums::{SketchSums, Summed};
use crate::records::SketchRec;
use crate::{DocView, Id};

/// The digests of the stores of a sketch, each what [`super::record_digest`] gives of that store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoreDigests {
    /// Of its points.
    pub points: u128,
    /// Of its curves.
    pub entities: u128,
    /// Of its constraints.
    pub constraints: u128,
    /// Of its figures.
    pub figures: u128,
    /// Of its patterns.
    pub patterns: u128,
    /// Of its texts.
    pub texts: u128,
    /// Of its notes.
    pub notes: u128,
    /// Of its projections.
    pub projections: u128,
    /// Of its offsets.
    pub offsets: u128,
    /// Of its contours.
    pub contours: u128,
}

/// WHAT THE STORES OF THE SKETCHES OF A DOCUMENT CAME TO when it was looked at last ([`SketchDigests::catch_up`]).
#[derive(Clone, Debug, Default)]
pub struct SketchDigests {
    held: BTreeMap<Id<SketchRec>, Held>,
}

/// A sketch as it was summed last.
#[derive(Clone, Debug)]
struct Held {
    sketch: SketchRec,
    sums: SketchSums,
}

impl SketchDigests {
    /// Sums the sketches of `view` as they stand, each from what it came to before; a sketch gone is forgotten.
    pub fn catch_up(&mut self, view: DocView<'_>) {
        let mut before = core::mem::take(&mut self.held);
        for sketch in view.sketches().iter() {
            let was = before.remove(&sketch.id);
            let summed = was.as_ref().map(|held| Summed { sketch: &held.sketch, sums: &held.sums });
            let sums = SketchSums::of(sketch, summed);
            let _new = self.held.insert(sketch.id, Held { sketch: sketch.clone(), sums });
        }
    }

    /// The digests of the stores of `sketch`, summed whole where it is not one of the sketches caught up with.
    #[must_use]
    pub fn of(&self, sketch: &SketchRec) -> StoreDigests {
        let held = self.held.get(&sketch.id);
        SketchSums::of(sketch, held.map(|held| Summed { sketch: &held.sketch, sums: &held.sums })).digests()
    }
}

/// What a store of the sum `sum` is digested as.
pub(super) fn of_store(sum: MapSum) -> u128 {
    let mut hasher = KeyHasher::start();
    sum.feed_store(&mut hasher);
    hasher.finish()
}
