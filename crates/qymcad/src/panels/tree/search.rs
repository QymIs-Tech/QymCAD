//! THE SEARCH OVER THE TREE: what is typed over its rows, by the one field and the one rule of a search over a tree
//! ([`qymcad_ui::kept_rows`]). Every section of the tree is searched alike: components, sketches, nodes.
//!
//! The query is about the context it was typed in, so it is let go when the person steps into a component or out of
//! one. Reported behaviour: inside a part the query typed about the components of the assembly found nothing, and the
//! tree looked broken.

use qymcad_doc::{ComponentRec, Id};
use qymcad_phrase::key;
use qymcad_ui::{FieldWidth, FoundName, FoundRow, Kept, SearchField, kept_rows};
use qymcad_words::Words;

use super::seen::SeenRow;
use crate::program::World;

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
        let id = egui::Id::new("tree-search-field");
        SearchField { id, hint: key!("tree-search"), words: &world.words, width: FieldWidth::Row }
            .draw(ui, &mut self.typed);
    }

    /// WHICH ROWS STAND: every row when nothing is searched; else the rows found and the rows above each of them.
    pub(super) fn kept(&self, rows: &[SeenRow], words: &Words) -> Vec<Kept> {
        let rows = rows.iter().map(|row| FoundRow {
            depth: row.row.depth,
            name: FoundName::Record(&row.look.words),
            also: None,
        });
        kept_rows(rows, &self.typed, words)
    }
}
