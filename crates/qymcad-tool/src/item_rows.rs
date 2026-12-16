//! WHAT AN ITEM OF A LIST SAYS OF THE WORK IT STANDS FOR: where it stands in a list drawn as a tree, the state its work
//! is in, the short values in the columns on its right. The one job owned here: the data of these, declared by a
//! workbench on the extras of an item ([`crate::ItemExtras`]) and drawn one way for every workbench.

use qymcad_phrase::Phrase;

use crate::Fold;

/// Where an item stands in a list drawn as a tree; the default is an item of a plain list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ItemPlace {
    /// How many items it stands under.
    pub depth: u8,
    /// Whether items stand under it: those after it in the list, deeper than it.
    pub under: ItemUnder,
}

impl ItemPlace {
    /// The place of an item that stands under `depth` others, none under it.
    #[must_use]
    pub fn at(depth: u8) -> ItemPlace {
        ItemPlace { depth, under: ItemUnder::Nothing }
    }

    /// The place of an item that stands under `depth` others, with items under it shown from the start.
    #[must_use]
    pub fn over(depth: u8) -> ItemPlace {
        ItemPlace { depth, under: ItemUnder::Items(Fold::Open) }
    }
}

/// Whether items stand under an item of a tree.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ItemUnder {
    /// None: no arrow.
    #[default]
    Nothing,
    /// Items, shown or hidden from the start; the arrow before the item folds them.
    Items(Fold),
}

/// The state of the work an item stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkState {
    /// Done as asked.
    Ready,
    /// Being computed.
    Computing,
    /// Done over what has changed since.
    Outdated,
    /// Not done: refused.
    Refused,
    /// Left out by the person.
    Suppressed,
}

impl WorkState {
    /// Every state.
    pub const ALL: [WorkState; 5] =
        [WorkState::Ready, WorkState::Computing, WorkState::Outdated, WorkState::Refused, WorkState::Suppressed];
}

/// The state of an item and what it says under the pointer.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemState {
    /// The state.
    pub state: WorkState,
    /// What it says: why it is refused, what has changed.
    pub said: Phrase,
}

/// A short value in a column on the right of an item ("T1", "3:10"); the cells of the items of a list stand in columns
/// counted from the left.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemCell {
    /// The value.
    pub words: Phrase,
    /// What it says under the pointer.
    pub hint: Option<Phrase>,
}
