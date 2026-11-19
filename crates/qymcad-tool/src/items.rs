//! THE VALUES OF A SLOT LAID ON THE BAR ONE BY ONE: a tool names each value of a slot in a row of its own for a take
//! (the sections of a loft, "1:Sketch 2"), with a pick of what the value holds and a cross that takes it out, as the
//! released loft bar listed its sections. The one job owned here: the words of such a row and what a press on it asks.

use qymcad_phrase::Phrase;

use crate::{Lit, SlotKey};

/// Where a value stands: its slot and its place among the values of the slot, from 0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemAt {
    /// The slot.
    pub slot: SlotKey,
    /// The place of the value in it.
    pub at: usize,
}

/// One value of a slot in a row of its own on the bar.
#[derive(Clone, Debug, PartialEq)]
pub struct SlotItem {
    /// Where the value stands.
    pub at: ItemAt,
    /// Its words: its number and name, "1:Sketch 2".
    pub word: Phrase,
    /// The pick of what it holds, where there is a choice: the contour of a section, "contour 2/3".
    pub pick: Option<ItemPick>,
    /// What its cross says under the pointer.
    pub out_hint: Phrase,
}

/// The pick of what a value holds, on its row.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemPick {
    /// Its words.
    pub word: Phrase,
    /// What it says under the pointer.
    pub hint: Option<Phrase>,
    /// Lit while that pick goes on.
    pub lit: Lit,
}

/// What a press on the row of a value asks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ItemDoes {
    /// The pick of what it holds again ([`crate::FrameHooks::item_picked`]).
    Pick,
    /// The value taken out of its slot.
    Out,
}

/// A press on the row of a value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemEvent {
    /// Where the value stands.
    pub at: ItemAt,
    /// What the press asks.
    pub does: ItemDoes,
}
