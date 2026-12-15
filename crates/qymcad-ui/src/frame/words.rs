//! A FIELD OF WORDS of the tool in hand (the text of a text, the name of a part made from a piece, the face of a font):
//! a plain text box, never read as a formula and offered no value names, and under it the list the tool chose the
//! words among (`qymcad_tool::Derived::lists`: the faces of the machine, the parts to bring in), narrowed by what is
//! typed as every list under a field narrows ([`crate::names_under`]), so a face is found among hundreds by a few of
//! its letters. A row picked is typed into the field, as typing it would. The list stands while what the field holds
//! is not one of its rows, and goes once it is.
//!
//! The words a tool offers for a field (`qymcad_tool::Derived::offers`) are said here in the person's language and
//! handed back to the host every frame ([`ToolEvent::OfferSaid`]); the host puts them in while the person has typed
//! nothing there and drops the same words said again.

use egui::{Key, ScrollArea, TextEdit, Ui};
use qymcad_tool::{FieldSpec, FieldTyped, Keyboard, ToolEvent, ToolView, WordsList};
use qymcad_words::Words;

use super::ToolFrameState;
use crate::names::{NamedRow, names_under};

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
    let left = left_now(ui, &edit);
    // the keyboard given to the words selects them all, so what is typed stands instead of them, as the released field
    // of a text opened for editing did
    if *view.keyboard == Keyboard::InField(key.clone()) && !had_focus && left == Left::No {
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
    if left == Left::Now {
        // the keyboard given up first, as a field of a number does: Enter may give it back to this field for the next
        // words
        events.push(ToolEvent::LeftField(key.clone()));
        if ui.input(|input| input.key_pressed(Key::Enter)) {
            events.push(ToolEvent::Enter);
        }
        // a record opened for editing is let go by the same Esc that leaves its field, as a field of a number does
        if ui.input(|input| input.key_pressed(Key::Escape)) && view.lets_go_at_esc() {
            events.push(ToolEvent::Esc);
        }
    }
    if let Some(list) = view.derived.lists.iter().find(|list| list.field == *key) {
        events.extend(list_under(ui, list, &text, look));
    }
    events
}

/// Whether a field gave the keyboard up.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Left {
    /// It did not, or it was told already.
    No,
    /// In this pass.
    Now,
}

/// WHETHER `edit` GAVE THE KEYBOARD UP, told once: the toolkit reports a focus lost while the field is drawn in that
/// pass and in the next one, and a keyboard given back to the field by Enter would be taken away by the second report.
fn left_now(ui: &Ui, edit: &egui::Response) -> Left {
    if !edit.lost_focus() {
        return Left::No;
    }
    let pass = ui.ctx().cumulative_pass_nr();
    let told = ui.data(|data| data.get_temp::<u64>(edit.id));
    if told.is_some_and(|told| told.saturating_add(1) == pass) {
        return Left::No;
    }
    ui.data_mut(|data| data.insert_temp(edit.id, pass));
    Left::Now
}

/// The rows of a list that hold `typed`, as every list under a field draws them ([`crate::names_under`]); a row
/// clicked is typed into the field as its words. Nothing while `typed` is the words of one of the rows.
fn list_under(ui: &mut Ui, list: &WordsList, typed: &str, look: &WordsLook<'_>) -> Vec<ToolEvent> {
    let rows: Vec<NamedRow<'_>> =
        list.items.iter().map(|name| NamedRow { name, label: look.words.name(name) }).collect();
    if rows.iter().any(|row| row.label == typed) {
        return Vec::new();
    }
    let mut events = Vec::new();
    let _shown = ScrollArea::vertical().max_height(LIST_HEIGHT).max_width(LIST_WIDTH).show(ui, |ui| {
        let listed = names_under(ui, &rows, typed, look.words);
        if let Some(row) = listed.pressed.and_then(|at| rows.get(at)) {
            events.push(ToolEvent::Typed(FieldTyped { field: list.field.clone(), text: row.label.clone() }));
        }
    });
    events
}
