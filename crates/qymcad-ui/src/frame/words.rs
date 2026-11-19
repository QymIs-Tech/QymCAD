//! A FIELD OF WORDS of the tool in hand (the text of a text, the name of a part made from a piece, the face of a font):
//! a plain text box, never read as a formula and offered no value names, and under it the list the tool chose the
//! words among (`qymcad_tool::Derived::lists`: the faces of the machine), narrowed by what is typed, so a face is
//! found among hundreds by a few of its letters. A row picked is typed into the field, as typing it would. The list
//! stands while what the field holds is not one of its rows, and goes once it is.
//!
//! The words a tool offers for a field (`qymcad_tool::Derived::offers`) are said here in the person's language and
//! handed back to the host every frame ([`ToolEvent::OfferSaid`]); the host puts them in while the person has typed
//! nothing there and drops the same words said again.

use egui::{Key, RichText, ScrollArea, TextEdit, Ui};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{FieldSpec, FieldTyped, Keyboard, ToolEvent, ToolView, WordsList};
use qymcad_words::{Query, Words};

use super::ToolFrameState;
use crate::field::LIST_MAX_ROWS;

/// The width of the list of a field of words, in points: a family name of a font and its style.
const LIST_WIDTH: f32 = 220.0;

/// How wide the field of words is, points: a string of a text drawn, a name, as the released field of a text
/// (`TEXT_WIDTH`).
const WORDS_WIDTH: f32 = 160.0;
/// The height of the list in points; past it the rows scroll.
const LIST_HEIGHT: f32 = 180.0;

/// What a field of words is drawn with.
pub(super) struct WordsLook<'a> {
    /// The words of the person's language.
    pub(super) words: &'a Words,
}

/// The rows of `list` that hold `typed`, in the list's order, found as every search of the program finds a name
/// ([`Words::matches_text`]: capitals not told apart, spaces around the query dropped); every row when nothing is
/// typed. The rows are the person's own data (the family names of the machine's fonts), so they have no English form.
/// What the list under a field of words shows.
#[must_use]
pub fn rows_matching<'l>(list: &'l WordsList, typed: &str, words: &Words) -> Vec<&'l str> {
    let Some(query) = Query::new(typed) else { return list.items.iter().map(String::as_str).collect() };
    list.items.iter().map(String::as_str).filter(|item| words.matches_given(&query, item).is_some()).collect()
}

/// The offers of the tool in hand, said: one [`ToolEvent::OfferSaid`] per field offered words.
pub(super) fn offers_said(view: &ToolView<'_>, words: &Words) -> Vec<ToolEvent> {
    view.derived
        .offers
        .iter()
        .map(|offer| ToolEvent::OfferSaid(FieldTyped { field: offer.field.clone(), text: words.say(&offer.words) }))
        .collect()
}

/// A field of words: its text box, then its list when the tool gave one and what the field holds is not one of its
/// rows. Answers the text typed or picked, the keyboard taken and given up, Enter.
pub(super) fn words_field(
    ui: &mut Ui,
    view: &ToolView<'_>,
    field: &FieldSpec,
    look: &WordsLook<'_>,
    state: &ToolFrameState,
) -> Vec<ToolEvent> {
    let key = &field.key;
    let id = state.field_id(key);
    let stored = view.state.entry(key).map_or("", |entry| entry.text.as_str()).to_owned();
    let mut text = stored.clone();
    let mut events = Vec::new();
    let had_focus = ui.memory(|memory| memory.has_focus(id));
    let height = ui.spacing().interact_size.y;
    let edit = ui.add_sized(egui::vec2(WORDS_WIDTH, height), TextEdit::singleline(&mut text).id(id));
    // the keyboard given to the words selects them all, so what is typed stands instead of them, as the released field
    // of a text opened for editing did
    if *view.keyboard == Keyboard::InField(key.clone()) && !had_focus && !edit.lost_focus() {
        edit.request_focus();
        if let Some(mut held) = TextEdit::load_state(ui.ctx(), id) {
            let all = egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(text.chars().count()),
            );
            held.cursor.set_char_range(Some(all));
            held.store(ui.ctx(), id);
        }
    }
    if edit.gained_focus() {
        events.push(ToolEvent::Focused(key.clone()));
    }
    if text != stored {
        events.push(ToolEvent::Typed(FieldTyped { field: key.clone(), text: text.clone() }));
    }
    if edit.lost_focus() {
        if ui.input(|input| input.key_pressed(Key::Enter)) {
            events.push(ToolEvent::Enter);
        }
        events.push(ToolEvent::LeftField(key.clone()));
    }
    if let Some(list) = view.derived.lists.iter().find(|list| list.field == *key) {
        events.extend(list_under(ui, list, &text, look));
    }
    events
}

/// The rows of a list that hold `typed`, the first [`LIST_MAX_ROWS`] of them with the count of the rest; a row
/// clicked is typed into the field. Nothing while `typed` is one of the rows.
fn list_under(ui: &mut Ui, list: &WordsList, typed: &str, look: &WordsLook<'_>) -> Vec<ToolEvent> {
    if list.items.iter().any(|item| item == typed) {
        return Vec::new();
    }
    let rows = rows_matching(list, typed, look.words);
    let mut events = Vec::new();
    let _shown = ScrollArea::vertical().max_height(LIST_HEIGHT).max_width(LIST_WIDTH).show(ui, |ui| {
        for row in rows.iter().take(LIST_MAX_ROWS) {
            if ui.selectable_label(false, *row).clicked() {
                events.push(ToolEvent::Typed(FieldTyped { field: list.field.clone(), text: (*row).to_owned() }));
            }
        }
        let more = rows.len().saturating_sub(LIST_MAX_ROWS);
        if more > 0 {
            let phrase = Phrase::new(key!("words-list-more")).with("n", Arg::count(more));
            ui.label(RichText::new(look.words.say(&phrase)).small().weak());
        }
    });
    events
}
