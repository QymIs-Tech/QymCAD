//! THE SEARCH OVER THE TREE: the field over the rows, and which rows it keeps.
//!
//! A row is found by the name it shows ([`super::row_name`]), through the one search rule of the words
//! ([`qymcad_words::Words::matches_name`]: case does not matter, a made name is found in English too), so what is
//! shown is what is found. A row found keeps the rows above it, or it would stand alone with nothing saying where it
//! is. Spaces alone search for nothing and hide nothing; a query nothing holds hides every row, which is more honest
//! than showing something like it. Every section of the tree is searched alike: components, sketches, nodes.
//!
//! The query is about the context it was typed in, so it is let go when the person steps into a component or out of
//! one. Reported behaviour: inside a part the query typed about the components of the assembly found nothing, and the
//! tree looked broken.

use egui_phosphor::regular as ph;
use qymcad_doc::{ComponentRec, Id};
use qymcad_phrase::key;
use qymcad_words::{Query, Words};

use super::seen::SeenRow;
use crate::program::World;

/// The narrowest the field is drawn, points: a field narrower cannot be aimed at.
const FIELD_LEAST: f32 = 80.0;

/// Whether a row stands in the tree under the query.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kept {
    /// It is shown.
    Shown,
    /// The query hides it.
    Hidden,
}

/// THE SEARCH: what is typed, and the context it was typed in.
#[derive(Default)]
pub(super) struct Search {
    typed: String,
    context: Option<Id<ComponentRec>>,
}

impl Search {
    /// The field over the tree, with its cross while something is typed. The query goes when the context changes.
    pub(super) fn field(&mut self, ui: &mut egui::Ui, world: &World, context: Option<Id<ComponentRec>>) {
        if self.context != context {
            self.context = context;
            self.typed.clear();
        }
        let words = &world.words;
        let _row = ui.horizontal(|ui| {
            ui.label(ph::MAGNIFYING_GLASS);
            // The width of the field is the panel's less the cross, never read back from the field: a field taking the
            // width the panel had the frame before widened the panel by itself at every letter.
            let cross = ui.spacing().interact_size.y;
            let width = (ui.available_width() - cross - ui.spacing().item_spacing.x).max(FIELD_LEAST);
            let hint = words.say_key(key!("tree-search"));
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.typed)
                    .id(egui::Id::new("tree-search-field"))
                    .hint_text(hint.clone())
                    .desired_width(width),
            );
            field.widget_info(|| {
                let mut info = egui::WidgetInfo::text_edit(true, self.typed.as_str(), self.typed.as_str(), &hint);
                info.label = Some(hint.clone());
                info
            });
            if !self.typed.is_empty()
                && ui.small_button(ph::X).on_hover_text(words.say_key(key!("tree-search-clear"))).clicked()
            {
                self.typed.clear();
            }
        });
    }

    /// WHICH ROWS STAND: every row when nothing is searched; else the rows found and the rows above each of them.
    pub(super) fn kept(&self, rows: &[SeenRow], words: &Words) -> Vec<Kept> {
        let Some(query) = Query::new(&self.typed) else { return vec![Kept::Shown; rows.len()] };
        let found: Vec<bool> = rows.iter().map(|row| words.matches_name(&query, &row.look.words).is_some()).collect();
        let mut kept = vec![Kept::Hidden; rows.len()];
        for (at, row) in rows.iter().enumerate() {
            let below = rows.iter().zip(&found).skip(at + 1).take_while(|(under, _)| under.row.depth > row.row.depth);
            let holds = found.get(at).copied().unwrap_or(false) || below.into_iter().any(|(_, hit)| *hit);
            if holds && let Some(slot) = kept.get_mut(at) {
                *slot = Kept::Shown;
            }
        }
        kept
    }
}
