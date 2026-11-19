//! The selection of a field's text, counted in characters as the text box counts it, and its passage to and from the
//! text box. The field's own state holds the selection; the text box is given it before it draws and read after, so
//! the state the caller owns is the one truth of where the caret stands.

use egui::text::{CCursor, CCursorRange};
use egui::{Context, Id, TextEdit};

/// A selection of a text, in characters: `head` is where the caret stands, `anchor` the other end; equal when nothing
/// is selected. Characters, not bytes: names may be written in any alphabet, and a byte offset taken for a character
/// count cuts a letter in two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Caret {
    /// The fixed end.
    pub(crate) anchor: usize,
    /// Where the caret stands.
    pub(crate) head: usize,
}

impl Caret {
    /// The whole text selected, the caret at its end.
    pub(crate) fn all(text: &str) -> Caret {
        Caret { anchor: 0, head: text.chars().count() }
    }

    /// The caret at character `at`, nothing selected.
    pub(crate) fn at(at: usize) -> Caret {
        Caret { anchor: at, head: at }
    }
}

/// Gives the text box of `id` the selection, for the frame it is about to draw.
pub(crate) fn store(ctx: &Context, id: Id, caret: Caret) {
    let mut state = TextEdit::load_state(ctx, id).unwrap_or_default();
    let range = CCursorRange::two(CCursor::new(caret.anchor), CCursor::new(caret.head));
    state.cursor.set_char_range(Some(range));
    state.store(ctx, id);
}

/// The selection the text box of `id` left after it drew; the caret at the end of `text` when it holds none (the
/// first frame), which is where a person who has just typed stands.
pub(crate) fn load(ctx: &Context, id: Id, text: &str) -> Caret {
    let end = text.chars().count();
    TextEdit::load_state(ctx, id).and_then(|state| state.cursor.char_range()).map_or(Caret::at(end), |range| Caret {
        anchor: range.secondary.index.0.min(end),
        head: range.primary.index.0.min(end),
    })
}

/// The byte offset of character `chars` of `text`; the end of the text past its last character.
pub(crate) fn byte_of(text: &str, chars: usize) -> usize {
    text.char_indices().nth(chars).map_or(text.len(), |(at, _)| at)
}

/// The character count of the first `bytes` bytes of `text`.
pub(crate) fn chars_of(text: &str, bytes: usize) -> usize {
    text.get(..bytes).map_or_else(|| text.chars().count(), |head| head.chars().count())
}
