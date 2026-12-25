//! THE BODIES THAT REST: hidden by where the person works now, not by what the document holds. The one job owned here:
//! telling them from the bodies let go, and what of a body at rest is kept - its block, and through it its place on
//! the card - so the step back out of a part shows them all in its first frame, nothing laid and nothing sent.
//! Reported behaviour: an engine of 248 bodies, a part made beside it and left: the engine came back body by body.

use std::collections::BTreeSet;
use std::sync::Arc;

use qymcad_doc::ItemRef;

use crate::HiddenBecause;
use crate::block::BodyBlock;

/// What becomes of the memory of a body hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HiddenKeeps {
    /// Its block and its place on the card stay: it comes back when the person steps out.
    Rests,
    /// All of it is let go.
    LetGo,
}

/// Whether a body hidden `because` rests: hidden by where the person works, not by what the document holds.
pub(crate) fn keeps(because: &HiddenBecause) -> HiddenKeeps {
    match because {
        HiddenBecause::OutsideContext { .. } | HiddenBecause::WhileSketching { .. } | HiddenBecause::AsideForAddOn => {
            HiddenKeeps::Rests
        }
        HiddenBecause::Gone
        | HiddenBecause::NotBuilt
        | HiddenBecause::Empty
        | HiddenBecause::Consumed { .. }
        | HiddenBecause::Suppressed { .. }
        | HiddenBecause::PastBar { .. }
        | HiddenBecause::EditedAway { .. }
        | HiddenBecause::ComponentHidden { .. }
        | HiddenBecause::HandHidden
        | HiddenBecause::UsedByOperation
        | HiddenBecause::OutlinesOff
        | HiddenBecause::CutAway
        | HiddenBecause::NoPlace => HiddenKeeps::LetGo,
    }
}

/// The items a scene keeps the memory of.
pub(crate) struct KeptItems<'a> {
    /// Those it shows.
    pub(crate) shown: &'a BTreeSet<ItemRef>,
    /// Those at rest.
    pub(crate) resting: &'a BTreeSet<ItemRef>,
}

impl KeptItems<'_> {
    /// Whether `item` is one of them.
    pub(crate) fn has(&self, item: &ItemRef) -> bool {
        self.shown.contains(item) || self.resting.contains(item)
    }
}

/// A body at rest and the block it was drawn by last.
#[derive(Clone, Debug)]
pub(crate) struct RestingBlock {
    /// The body.
    pub(crate) item: ItemRef,
    /// Its block.
    pub(crate) block: Arc<BodyBlock>,
}
