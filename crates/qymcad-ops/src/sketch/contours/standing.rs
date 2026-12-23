//! THE CONTOURS OF A SKETCH BY WHAT THEY ARE CUT FROM, caught up from pass to pass through the log of their store
//! ([`Caught`]). The one job owned here: naming the found contours that can be only one contour that
//! stands, which need no matching ([`super::match_ids`]).

use std::collections::{BTreeSet, HashMap};

use qymcad_doc::{ContourRec, Id, SketchRec};

use super::{Found, Same};
use crate::sketch::caught::{Caught, CaughtBy, Learns, UpToDate};

/// The contours of one store by what they are cut from. A contour waiting for its region is cut from
/// nothing and is not held.
#[derive(Clone, Debug, Default)]
pub(super) struct ContourIndex {
    /// The contours cut alike.
    by_cut: HashMap<Same, BTreeSet<Id<ContourRec>>>,
}

impl ContourIndex {
    /// THE INDEX KEPT, caught up to the contours of `sketch` by the records written since. `None` where nothing was
    /// kept or the log does not reach back: the index is then read whole for the next pass, and this pass matches every
    /// contour.
    pub(super) fn caught_up<'k>(
        kept: &'k mut Option<Caught<ContourRec, ContourIndex>>,
        sketch: &SketchRec,
    ) -> Option<&'k ContourIndex> {
        let UpToDate { index, by } = Caught::up_to(kept, &sketch.contours);
        (by == CaughtBy::Log).then_some(index)
    }

    /// THE CONTOUR EACH FOUND ONE CAN ONLY BE: the one standing contour cut as it is, where no other found one is cut
    /// so; `None` for the rest, by the places of `found`. Marks and places tell apart contours cut alike, so a pair
    /// alone in its cut is a pair whatever they say.
    pub(super) fn only_ones(&self, found: &[Found]) -> Vec<Option<Id<ContourRec>>> {
        let cuts: Vec<Same> = found.iter().map(Same::as_found).collect();
        let mut alike: HashMap<&Same, usize> = HashMap::new();
        for cut in &cuts {
            *alike.entry(cut).or_default() += 1;
        }
        cuts.iter()
            .map(|cut| {
                let mut standing = self.by_cut.get(cut).filter(|_| alike.get(cut) == Some(&1))?.iter().copied();
                standing.next().filter(|_| standing.next().is_none())
            })
            .collect()
    }
}

impl Learns<ContourRec> for ContourIndex {
    fn learn(&mut self, contour: &ContourRec) {
        if !contour.waits() {
            self.by_cut.entry(Same::as_stored(contour)).or_default().insert(contour.id);
        }
    }

    fn forget(&mut self, contour: &ContourRec) {
        if contour.waits() {
            return;
        }
        let cut = Same::as_stored(contour);
        if let Some(alike) = self.by_cut.get_mut(&cut) {
            alike.remove(&contour.id);
            if alike.is_empty() {
                self.by_cut.remove(&cut);
            }
        }
    }
}
