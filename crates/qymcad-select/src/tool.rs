//! The hand-over of the selection to the tool taken next: what was selected before the tool is taken by it at once,
//! by the tool's own wish, and what it does not take is said.

use qymcad_phrase::{Arg, Phrase, key};

use crate::{Picked, PlacedPick, Selection};

/// What a tool wishes to be given. The picker's declared wish of a tool implements it; this crate asks only whether
/// one selected thing fits.
pub trait Accepts {
    /// Whether the tool takes `picked`.
    fn accepts(&self, picked: &Picked) -> bool;
}

/// The selection split for a tool being taken: what it takes and what it leaves, each in the order it was selected.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolStart {
    /// What the tool takes, as if each had been picked with the tool in hand.
    pub taken: Vec<Picked>,
    /// What the tool does not take.
    pub left: Vec<Picked>,
    /// Where on the things it takes the clicks that picked them stood, for those whose place means something.
    pub places: Vec<PlacedPick>,
}

impl ToolStart {
    /// The words for the things the tool left, or `None` when it took everything. A selection the tool silently
    /// ignored looks like a tool that took it.
    #[must_use]
    pub fn left_said(&self) -> Option<Phrase> {
        if self.left.is_empty() {
            return None;
        }
        Some(Phrase::new(key!("select-left-by-tool")).with("count", Arg::count(self.left.len())))
    }
}

impl Selection {
    /// Splits the selection for a tool whose wish is `wants`.
    #[must_use]
    pub fn for_tool(&self, wants: &dyn Accepts) -> ToolStart {
        let mut start = ToolStart::default();
        for picked in self.items() {
            if wants.accepts(picked) {
                start.taken.push(*picked);
            } else {
                start.left.push(*picked);
            }
        }
        start.places = self.places().filter(|placed| start.taken.contains(&placed.picked)).copied().collect();
        start
    }
}
