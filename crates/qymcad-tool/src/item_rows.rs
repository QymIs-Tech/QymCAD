//! WHAT AN ITEM OF A LIST SAYS OF THE WORK IT STANDS FOR: where it stands in a list drawn as a tree, the state its work
//! is in, the short values in the columns on its right. The one job owned here: the data of these, declared by a
//! workbench on the extras of an item ([`crate::ItemExtras`]) and drawn one way for every workbench.

use std::sync::Arc;

use qymcad_doc::BodyRef;
use qymcad_math::Point2;
use qymcad_phrase::{Key, Phrase};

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

/// The tick before the words of an item, pressed by itself ([`crate::UiEvent::ListTicked`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ItemTick {
    /// No tick.
    #[default]
    Absent,
    /// Not ticked.
    Off,
    /// Over items of which some are ticked.
    Partly,
    /// Ticked.
    On,
}

/// How many of the items under one are ticked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TickCount {
    /// Those ticked.
    pub ticked: usize,
    /// Those that may be.
    pub of: usize,
}

impl TickCount {
    /// THE TICK OF WHAT STANDS OVER ITEMS: on with all of them ticked, half on with some, absent over none that may be.
    #[must_use]
    pub fn tick(self) -> ItemTick {
        if self.of == 0 {
            ItemTick::Absent
        } else if self.ticked == 0 {
            ItemTick::Off
        } else if self.ticked < self.of {
            ItemTick::Partly
        } else {
            ItemTick::On
        }
    }
}

/// What a picture on a row shows.
#[derive(Clone, Debug, PartialEq)]
pub enum PictureOf {
    /// A body of the document as it was last built, drawn off the window's thread.
    Body(BodyRef),
    /// A drawing seen straight on, the whole of it fitted into the picture: the outlines of a flat part.
    Drawing(Arc<[DrawnLine]>),
}

/// A line of a drawing.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnLine {
    /// The points it joins, in turn; X to the right, Y up.
    pub points: Vec<Point2>,
}

/// A row of a picture, as large as the panel gives it; its frame stays empty for none.
#[derive(Clone, Debug, PartialEq)]
pub struct PictureRow {
    /// What it shows.
    pub of: Option<PictureOf>,
}

/// The state of the work an item stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkState {
    /// Done as asked.
    Ready,
    /// Being computed.
    Computing,
    /// Done as asked, with something wrong about it the person ought to know.
    Warned,
    /// Done over what has changed since.
    Outdated,
    /// Not done: refused.
    Refused,
    /// Left out by the person.
    Suppressed,
}

impl WorkState {
    /// Every state.
    pub const ALL: [WorkState; 6] = [
        WorkState::Ready,
        WorkState::Computing,
        WorkState::Warned,
        WorkState::Outdated,
        WorkState::Refused,
        WorkState::Suppressed,
    ];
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
    /// The number its column is sorted by ([`ListHeads`]): a size sorts as a size, not as words; `None`: by its words.
    pub order: Option<f64>,
}

/// THE HEADS OF THE COLUMNS OF A LIST drawn as a table: a click on one sorts the items by its column, a second click
/// the other way, as the table of a library of a CAM sorts. The order is the interface's own; the list keeps its items
/// as declared.
#[derive(Clone, Debug, PartialEq)]
pub struct ListHeads {
    /// The head of the words of the items.
    pub name: Key,
    /// The heads of the columns of cells, left to right ([`ItemCell`]).
    pub cells: Vec<Key>,
}
