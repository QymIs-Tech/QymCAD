//! THE NAMES LISTED UNDER A FIELD: the names that hold what is typed, found as the tree finds a name
//! ([`Words::matches_name`]: capitals not told apart, spaces around the query dropped, a name the program made found by
//! its English words too), the first [`LIST_MAX_ROWS`] of them drawn as rows and the rest counted. The one job owned
//! here: the one list every field that finds something by its name draws its finds with - the field of words of a tool
//! (the face of a font, the part to bring into the machining) and the field that brings a component into the context.

use egui::{RichText, Ui};
use qymcad_phrase::{Arg, DisplayName, Phrase, key};
use qymcad_words::{Query, Words};

use crate::field::LIST_MAX_ROWS;

/// A row of the list: the name it is found by, and the words it is drawn with (the name, or the name and where it
/// stands).
pub struct NamedRow<'a> {
    /// The name searched.
    pub name: &'a DisplayName,
    /// The words of the row.
    pub label: String,
}

/// What the list drew: the row pressed, by its place among the rows given, and how many rows hold what is typed.
pub struct Listed {
    /// The place of the row pressed among the rows given; `None` while none is.
    pub pressed: Option<usize>,
    /// How many rows hold what is typed, drawn or counted.
    pub found: usize,
}

/// The places of the names that hold `typed`, in their order; every place when nothing is typed.
#[must_use]
pub fn names_matching<'n>(names: impl IntoIterator<Item = &'n DisplayName>, typed: &str, words: &Words) -> Vec<usize> {
    let query = Query::new(typed);
    names
        .into_iter()
        .enumerate()
        .filter(|(_, name)| query.as_ref().is_none_or(|query| words.matches_name(query, name).is_some()))
        .map(|(at, _)| at)
        .collect()
}

/// THE LIST: the rows whose names hold `typed` ([`names_matching`]), the first [`LIST_MAX_ROWS`] drawn, the rest
/// counted under them; the row pressed answered by its place.
pub fn names_under(ui: &mut Ui, rows: &[NamedRow<'_>], typed: &str, words: &Words) -> Listed {
    let found = names_matching(rows.iter().map(|row| row.name), typed, words);
    let mut pressed = None;
    for at in found.iter().take(LIST_MAX_ROWS) {
        if let Some(row) = rows.get(*at)
            && ui.selectable_label(false, &row.label).clicked()
        {
            pressed = Some(*at);
        }
    }
    let more = found.len().saturating_sub(LIST_MAX_ROWS);
    if more > 0 {
        let phrase = Phrase::new(key!("words-list-more")).with("n", Arg::count(more));
        ui.label(RichText::new(words.say(&phrase)).small().weak());
    }
    Listed { pressed, found: found.len() }
}
