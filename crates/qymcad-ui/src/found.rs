//! THE SEARCH OVER ROWS DRAWN AS A TREE: the field over the rows, and which rows what is typed leaves. The one job
//! owned here: that field, drawn the same over the tree of the document and over a list of a panel of a workbench, and
//! the rule of what it keeps.
//!
//! A row is found by the name it shows and by the note after it, through the one search rule of the words
//! ([`Words::matches_name`]: case does not matter, a made name is found in English too), so what is shown is what is
//! found. A row found keeps the rows above it, or it would stand alone with nothing saying where it is. Spaces alone
//! search for nothing and hide nothing; a query nothing holds hides every row, which is more honest than showing
//! something like it.

use egui_phosphor::regular as ph;
use qymcad_phrase::{DisplayName, Key, Phrase, key};
use qymcad_words::{Query, Words};

/// The narrowest the field is drawn, points: a field narrower cannot be aimed at.
const FIELD_LEAST: f32 = 80.0;

/// Whether a row stands under what is typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kept {
    /// It is shown.
    Shown,
    /// The query hides it.
    Hidden,
}

/// A row as the search reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoundRow<'a> {
    /// How many rows it stands under.
    pub depth: u16,
    /// The name it shows.
    pub name: FoundName<'a>,
    /// What it says after its name, if it does: found as the name is.
    pub also: Option<&'a Phrase>,
}

impl FoundRow<'_> {
    /// Whether the row says what `query` asks.
    fn found(&self, query: &Query, words: &Words) -> bool {
        self.name.found(query, words) || self.also.is_some_and(|also| FoundName::Phrase(also).found(query, words))
    }
}

/// The name a row shows: a phrase, found by its English words too, or a name as the program names a record.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FoundName<'a> {
    /// A phrase.
    Phrase(&'a Phrase),
    /// A name of a record, typed or made.
    Record(&'a DisplayName),
}

impl FoundName<'_> {
    /// Whether the name holds what `query` asks.
    fn found(self, query: &Query, words: &Words) -> bool {
        match self {
            FoundName::Phrase(phrase) => words.matches(query, phrase).is_some(),
            FoundName::Record(name) => words.matches_name(query, name).is_some(),
        }
    }
}

/// WHICH ROWS STAND under what is `typed`: every row when nothing is searched; else the rows found and the rows above
/// each of them. One pass from the last row up: a row found asks for the rows shallower than it before it.
#[must_use]
pub fn kept_rows<'a>(rows: impl Iterator<Item = FoundRow<'a>>, typed: &str, words: &Words) -> Vec<Kept> {
    let Some(query) = Query::new(typed) else { return rows.map(|_| Kept::Shown).collect() };
    let rows: Vec<FoundRow<'_>> = rows.collect();
    let mut kept = vec![Kept::Hidden; rows.len()];
    // how deep the row kept last stands: a shallower one before it stands over it
    let mut over = 0;
    for (row, slot) in rows.iter().zip(kept.iter_mut()).rev() {
        if row.depth < over || row.found(&query, words) {
            *slot = Kept::Shown;
            over = row.depth;
        }
    }
    kept
}

/// The field of a search.
#[derive(Clone, Copy)]
pub struct SearchField<'a> {
    /// What names the field.
    pub id: egui::Id,
    /// What it says while nothing is typed.
    pub hint: Key,
    /// The words of the person's language.
    pub words: &'a Words,
    /// How wide it is.
    pub width: FieldWidth,
}

/// How wide the field of a search is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FieldWidth {
    /// The rest of its line, the room of its cross left.
    Row,
    /// Points.
    Points(f32),
}

impl SearchField<'_> {
    /// The field over the rows, `typed` edited in it, with its cross while something is typed. Esc in the field takes
    /// what is typed away and goes no further; with nothing typed it is left to what stands behind the field.
    pub fn draw(&self, ui: &mut egui::Ui, typed: &mut String) {
        let _row = ui.horizontal(|ui| {
            ui.label(ph::MAGNIFYING_GLASS);
            // The width of a field as wide as its line is the panel's less the cross, never read back from the field:
            // a field taking the width the panel had the frame before widened the panel by itself at every letter.
            let cross = ui.spacing().interact_size.y;
            let width = match self.width {
                FieldWidth::Row => (ui.available_width() - cross - ui.spacing().item_spacing.x).max(FIELD_LEAST),
                FieldWidth::Points(width) => width,
            };
            let hint = self.words.say_key(self.hint);
            let field =
                ui.add(egui::TextEdit::singleline(typed).id(self.id).hint_text(hint.clone()).desired_width(width));
            field.widget_info(|| {
                let mut info = egui::WidgetInfo::text_edit(true, typed.as_str(), typed.as_str(), &hint);
                info.label = Some(hint.clone());
                info
            });
            if typed.is_empty() {
                return;
            }
            let crossed = ui.small_button(ph::X).on_hover_text(self.words.say_key(key!("tree-search-clear"))).clicked();
            let escaped =
                field.lost_focus() && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
            if crossed || escaped {
                typed.clear();
            }
        });
    }
}
