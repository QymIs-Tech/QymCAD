//! What the windows of words show of the program: the rows of the settings window, the reference of the keys, the
//! languages of the catalogue and the articles of the help.

use super::{Harness, Phrase};

/// A row of the settings window and the value it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingShown {
    /// The row.
    pub row: qymcad_settings::SettingRow,
    /// The value.
    pub value: qymcad_settings::SettingValue,
}

/// ONE ROW OF THE REFERENCE OF THE KEYS as the window shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyRowSeen {
    /// The caption of its area, in the language of the program.
    pub area: String,
    /// The action.
    pub action: qymcad_settings::hotkeys::ActionId,
    /// Its key as this system writes it; empty when it has none.
    pub key: String,
    /// What it does, in the language of the program.
    pub what: String,
    /// Whether the person may change its key.
    pub rebind: qymcad_settings::hotkeys::Rebind,
}

impl Harness {
    /// THE REFERENCE OF THE KEYS as the window builds it from the program: every row of every area, in order.
    #[must_use]
    pub fn key_reference(&self) -> Vec<KeyRowSeen> {
        let Some(program) = self.frontend.program() else { return Vec::new() };
        let world = &program.world;
        let keys = &world.store.settings().hotkeys;
        let all = crate::help_tables::every_key_row(world);
        crate::help_tables::key_areas(world)
            .into_iter()
            .flat_map(|area| {
                let caption = world.words.say(&area.caption);
                let rows: Vec<KeyRowSeen> = area
                    .rows
                    .iter()
                    .map(|row| KeyRowSeen {
                        area: caption.clone(),
                        action: row.action.clone(),
                        key: world.words.key_label(&keys.binding(&all, &row.action).portable()),
                        what: world.words.say(&Phrase::of_key(row.what.clone())),
                        rebind: row.rebind,
                    })
                    .collect();
                rows
            })
            .collect()
    }

    /// The codes of the general actions the program answers when their key is pressed.
    #[must_use]
    pub fn general_actions(&self) -> Vec<String> {
        crate::program::keys::GeneralAction::ALL.iter().map(|action| action.code().to_owned()).collect()
    }

    /// The languages of the catalogue as the settings list them, each by its own name, in the catalogue's order.
    #[must_use]
    pub fn language_names(&self) -> Vec<String> {
        self.frontend.program().map_or_else(Vec::new, |program| {
            program.world.catalogue.languages().into_iter().map(|language| language.self_name).collect()
        })
    }

    /// The code of the language the help is read in: the one the settings choose for it, else the interface's, else
    /// English when the help has no articles in it.
    #[must_use]
    pub fn help_language(&self) -> Option<qymcad_phrase::LanguageCode> {
        let program = self.frontend.program()?;
        Some(crate::panels::dialogs::help_language(program).code().clone())
    }

    /// WHETHER `text` IS WORDS OF AN ARTICLE OF THE HELP, in the language the help is read in: a word an article sets
    /// in bold ("a **double-click** places the last one", the released article of the spline) is drawn alone on the
    /// help window, and kebab-case there is the article's own word, no key of the catalogue.
    #[must_use]
    pub fn is_help_words(&self, text: &str) -> bool {
        self.frontend.program().is_some_and(|program| {
            let world = &program.world;
            let language = crate::panels::dialogs::help_language(program);
            let sections = crate::help_tables::help_sections(world);
            let text = text.trim();
            !world.help.search(&language, &sections, &|forms| forms.shown.contains(text)).is_empty()
        })
    }

    /// AN ARTICLE OF THE HELP as the help window shows it: its text and what the program writes into it, in the
    /// language the help is read in; `None` for an article the help lacks.
    #[must_use]
    pub fn help_article(&self, id: &qymcad_help::ArticleId) -> Option<Vec<qymcad_help::Block>> {
        let program = self.frontend.program()?;
        let world = &program.world;
        let language = crate::panels::dialogs::help_language(program);
        let article = world.help.article(&language, id, &crate::help_tables::help_sections(world))?;
        Some(crate::help_tables::article_blocks(world, &article, &language))
    }
}
