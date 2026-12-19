//! The completion list of a value field: the keys it takes, the rows it shows, and the insertion of a chosen name in
//! place of the word at the caret.
//!
//! The list follows the word at the caret, not the whole text: the field holds a formula (`w*2+len`), and a formula is
//! edited in its middle as often as at its end. The word is the one the formula language reads as a name
//! ([`caret_word`]); the rows are the document's own ranking ([`drivers_matching`]).

use egui::{Align, Area, EventFilter, Frame, Id, Key, Layout, Modifiers, Order, Rect, RichText, ScrollArea, Ui};
use qymcad_doc::{DriverRow, drivers_matching};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_value::caret_word;
use qymcad_words::Words;

use super::caret::{Caret, byte_of, chars_of};
use super::{Drivers, Editing, FieldContext, ListRow, ListState, Typed};

/// How many rows the list shows before it says how many more there are.
pub const LIST_MAX_ROWS: usize = 8;
/// The height of the list in points; past it the rows scroll. Eight rows of body text and the line of the rest fit.
const LIST_MAX_HEIGHT: f32 = 220.0;
/// The narrowest list in points: a row holds a name, its path and its number, which a narrow field cannot.
const LIST_MIN_WIDTH: f32 = 240.0;
/// The gap between the field and the list below it, in points.
const LIST_GAP: f32 = 2.0;
/// What the list's own area is told apart by, under the field's id.
const LIST_SALT: &str = "completion";

/// Whether a key, a button or a box was pressed in a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pressed {
    /// Pressed.
    Yes,
    /// Not pressed.
    No,
}

/// The keys a field takes before its text box sees them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Keys {
    /// Escape: closes the list, or cancels the edit.
    pub(crate) escape: Pressed,
    /// Ctrl+Space: opens the list on demand.
    pub(crate) open: Pressed,
    /// Arrow down presses while the list is open.
    pub(crate) down: usize,
    /// Arrow up presses while the list is open.
    pub(crate) up: usize,
    /// Enter or Tab while the list is open: insert the chosen row.
    pub(crate) take: Pressed,
}

impl Keys {
    /// No key taken.
    pub(crate) const NONE: Keys = Keys { escape: Pressed::No, open: Pressed::No, down: 0, up: 0, take: Pressed::No };
}

/// The keys of an edited field without a list: Escape alone.
pub(crate) fn keys_without_list(ui: &Ui) -> Keys {
    Keys { escape: consume(ui, Key::Escape, Modifiers::NONE), ..Keys::NONE }
}

/// The keys of an edited field with a list. They are taken before the text box draws: while the list is open the
/// arrows, Enter and Tab belong to it, otherwise a row could not be chosen from the keyboard.
pub(crate) fn keys(ui: &Ui, id: Id, edit: &Editing, drivers: &Drivers<'_>) -> Keys {
    let escape = consume(ui, Key::Escape, Modifiers::NONE);
    if !ui.memory(|memory| memory.has_focus(id)) {
        return Keys { escape, ..Keys::NONE };
    }
    let open = consume(ui, Key::Space, Modifiers::COMMAND);
    let ListState::Open(row) = edit.list else {
        return Keys { escape, open, ..Keys::NONE };
    };
    let down = ui.input_mut(|input| input.count_and_consume_key(Modifiers::NONE, Key::ArrowDown));
    let up = ui.input_mut(|input| input.count_and_consume_key(Modifiers::NONE, Key::ArrowUp));
    let untouched = row == ListRow::First && down == 0 && up == 0;
    let enter =
        if untouched && typed_in_full(edit, drivers) { Pressed::No } else { consume(ui, Key::Enter, Modifiers::NONE) };
    let tab = consume(ui, Key::Tab, Modifiers::NONE);
    let take = if enter == Pressed::Yes || tab == Pressed::Yes { Pressed::Yes } else { Pressed::No };
    Keys { escape, open, down, up, take }
}

/// Opens the list on Ctrl+Space and moves its chosen row by the arrows, within the rows shown.
pub(crate) fn move_row(edit: &mut Editing, keys: &Keys, drivers: &Drivers<'_>) {
    if keys.open == Pressed::Yes && edit.list == ListState::Closed {
        edit.list = ListState::Open(ListRow::First);
    }
    let ListState::Open(row) = edit.list else {
        return;
    };
    if keys.down == 0 && keys.up == 0 {
        return;
    }
    let shown = drivers_matching(drivers.rows, word_at(&edit.text, edit.caret)).len().min(LIST_MAX_ROWS);
    let at = match row {
        ListRow::First => 0,
        ListRow::Chosen(at) => at,
    };
    let at = at.saturating_add(keys.down).min(shown.saturating_sub(1)).saturating_sub(keys.up);
    edit.list = ListState::Open(ListRow::Chosen(at));
}

/// Keeps Escape, the arrows and (while the list is open) Tab with the field for the next frame. Otherwise the toolkit
/// takes the focus away on Escape before any widget runs (measured: on the frame carrying Escape the field was already
/// unfocused, so a cancel looked like leaving, that is like agreement), and Tab would walk to the next field instead of
/// inserting the chosen row.
pub(crate) fn hold_keys(ui: &Ui, id: Id, list: ListState) {
    let tab = match list {
        ListState::Open(_) => true,
        ListState::Closed => false,
    };
    let filter = EventFilter { tab, horizontal_arrows: true, vertical_arrows: true, escape: true };
    ui.memory_mut(|memory| memory.set_focus_lock_filter(id, filter));
}

/// What the list did in a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Picked {
    /// Nothing was chosen.
    Nothing,
    /// A name was put in place of the word at the caret.
    Name,
}

/// Where the list stands and what it shows.
pub(crate) struct Around<'a> {
    /// The field's id; the list's area is told apart under it.
    pub(crate) id: Id,
    /// The field's text box: the list opens under it.
    pub(crate) field: Rect,
    /// Enter or Tab was pressed for the list.
    pub(crate) take: Pressed,
    /// The rows offered.
    pub(crate) drivers: Drivers<'a>,
    /// The words and the rest of the field's context.
    pub(crate) ctx: &'a FieldContext<'a>,
}

/// Shows the open list of an edited field and puts a name chosen by a click, Enter or Tab in place of the word at the
/// caret. The list closes when nothing matches the word. It is drawn above the windows of the tools: a list in the
/// same layer as a tool's box went behind it.
pub(crate) fn show(ui: &Ui, edit: &mut Editing, around: &Around<'_>) -> Picked {
    let ListState::Open(row) = edit.list else {
        return Picked::Nothing;
    };
    let hits = drivers_matching(around.drivers.rows, word_at(&edit.text, edit.caret));
    if hits.is_empty() {
        edit.list = ListState::Closed;
        return Picked::Nothing;
    }
    let last = hits.len().min(LIST_MAX_ROWS) - 1;
    let row = match row {
        ListRow::First => ListRow::First,
        ListRow::Chosen(at) => ListRow::Chosen(at.min(last)),
    };
    let chosen_at = match row {
        ListRow::First => 0,
        ListRow::Chosen(at) => at,
    };
    let mut clicked = None;
    let below = around.field.left_bottom() + egui::vec2(0.0, LIST_GAP);
    let _area = Area::new(around.id.with(LIST_SALT)).order(Order::Tooltip).fixed_pos(below).constrain(true).show(
        ui.ctx(),
        |ui| {
            Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_min_width(around.field.width().max(LIST_MIN_WIDTH));
                ScrollArea::vertical().max_height(LIST_MAX_HEIGHT).show(ui, |ui| {
                    for (at, hit) in hits.iter().take(LIST_MAX_ROWS).enumerate() {
                        let mark = if at == chosen_at { Mark::Chosen } else { Mark::Plain };
                        if list_row(ui, hit, mark, around) == Pressed::Yes {
                            clicked = Some(at);
                        }
                    }
                    if hits.len() > LIST_MAX_ROWS {
                        let more = Phrase::new(key!("par-more")).with("n", Arg::count(hits.len() - LIST_MAX_ROWS));
                        ui.label(RichText::new(around.ctx.words.say(&more)).small().weak());
                    }
                });
            });
        },
    );
    let taken = match around.take {
        Pressed::Yes => Some(chosen_at),
        Pressed::No => None,
    };
    if let Some(hit) = clicked.or(taken).and_then(|at| hits.get(at)) {
        insert(edit, hit.name.as_str());
        Picked::Name
    } else {
        edit.list = ListState::Open(row);
        Picked::Nothing
    }
}

/// Whether a row is the one Enter takes: it is highlighted, or the arrows move something invisible.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mark {
    Chosen,
    Plain,
}

/// One row: the name, the path that tells namesakes apart, the number. Answers whether it was clicked.
fn list_row(ui: &mut Ui, hit: &DriverRow, mark: Mark, around: &Around<'_>) -> Pressed {
    let words = around.ctx.words;
    ui.horizontal(|ui| {
        let name = ui.selectable_label(mark == Mark::Chosen, RichText::new(hit.name.as_str()).strong());
        if !hit.path.steps.is_empty() {
            ui.label(RichText::new(path_words(hit, around)).small().weak());
        }
        let number = row_number(hit, words);
        let _number = ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(number).small().weak());
        });
        if name.clicked() { Pressed::Yes } else { Pressed::No }
    })
    .inner
}

/// The number of a row as its own field shows it: the digits and the unit of the value's quantity (`12.5 mm`,
/// `30.0 deg`, `3`), or why it has none.
fn row_number(hit: &DriverRow, words: &Words) -> String {
    match &hit.value {
        Ok(value) => words.value(hit.quantity, *value),
        Err(_) => words.say_key(key!("par-no-value")),
    }
}

/// The path of a value in words, outermost record first ([`qymcad_doc::path_phrase`]).
fn path_words(hit: &DriverRow, around: &Around<'_>) -> String {
    qymcad_doc::path_phrase(around.drivers.view, &hit.path)
        .map(|place| around.ctx.words.say(&place))
        .unwrap_or_default()
}

/// The word that ends at the caret: what the rows are matched against.
pub(crate) fn word_at(text: &str, caret: Caret) -> &str {
    caret_word(text, byte_of(text, caret.head)).text
}

/// Whether the first row is the word at the caret typed in full.
fn typed_in_full(edit: &Editing, drivers: &Drivers<'_>) -> bool {
    let word = word_at(&edit.text, edit.caret);
    drivers_matching(drivers.rows, word).first().is_some_and(|first| first.name.as_str() == word)
}

/// Puts `name` in place of the whole word at the caret, keeping what follows it: choosing `len` in `10+le*2` gives
/// `10+len*2`, not `10+len`. The caret lands right after the name, so typing carries on from there.
fn insert(edit: &mut Editing, name: &str) {
    let caret = byte_of(&edit.text, edit.caret.head);
    let start = caret_word(&edit.text, caret).start;
    let end = word_end(&edit.text, WordAt { start, caret });
    let mut text = String::with_capacity(edit.text.len() + name.len());
    text.push_str(edit.text.get(..start).unwrap_or_default());
    text.push_str(name);
    text.push_str(edit.text.get(end..).unwrap_or_default());
    edit.caret = Caret::at(chars_of(&text, start + name.len()));
    edit.text = text;
    edit.typed = Typed::Yes;
    edit.list = ListState::Closed;
}

/// A word being typed: the byte where it starts and the byte the caret stands at, the caret not before the start.
#[derive(Clone, Copy)]
struct WordAt {
    start: usize,
    caret: usize,
}

/// The end of the word that starts at `at.start` and runs through `at.caret`: the word goes on past the caret while
/// each further character keeps it one name by the language's own rule.
fn word_end(text: &str, at: WordAt) -> usize {
    let WordAt { start, caret } = at;
    let mut end = caret;
    for (offset, character) in text.get(caret..).unwrap_or_default().char_indices() {
        let next = caret + offset + character.len_utf8();
        let word = caret_word(text, next);
        if word.start == start && word.text.len() == next - start {
            end = next;
        } else {
            break;
        }
    }
    end
}

/// Takes one press of `key` with exactly `modifiers` from the frame's input.
fn consume(ui: &Ui, key: Key, modifiers: Modifiers) -> Pressed {
    if ui.input_mut(|input| input.consume_key(modifiers, key)) { Pressed::Yes } else { Pressed::No }
}
