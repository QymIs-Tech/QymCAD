//! THE QUESTION BEFORE FILES OF A FOLDER ARE REPLACED ([`crate::program::replace`]): how many files of the same names
//! the folder chosen holds already, asked once for all of them. Yes (Enter) writes over them, No (Esc) writes nothing.

use egui_phosphor::regular as ph;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_shell::{Dialog, DialogId, DialogOutcome, Modality, PanelView};

use super::dialogs::REPLACE_FILES;
use super::question::{Answers, yes_or_no};
use crate::ask::Ask;
use crate::program::Program;

/// THE QUESTION "REPLACE THE FILES?".
pub(crate) struct ReplaceQuestion;

impl Dialog<Ask> for ReplaceQuestion {
    fn id(&self) -> DialogId {
        DialogId::new(REPLACE_FILES)
    }

    fn modality(&self) -> Modality {
        Modality::Modal
    }

    fn title(&self, view: &dyn PanelView) -> String {
        super::titled(view, ph::WARNING, key!("win-replace-q"))
    }

    fn show(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> DialogOutcome<Ask> {
        let Some(program) = Program::of(view) else { return DialogOutcome::Closed(Vec::new()) };
        let Some(held) = &program.hand.replacing else { return DialogOutcome::Closed(Vec::new()) };
        let words = &program.world.words;
        let phrase = Phrase::new(key!("replace-files-there"))
            .with("count", Arg::count(held.there))
            .with("folder", Arg::path(&held.ask.folder));
        ui.label(words.say(&phrase));
        match yes_or_no(ui, words, Answers { yes: key!("confirm-yes"), no: key!("confirm-no") }) {
            Some(answer) => DialogOutcome::Closed(vec![Ask::ReplaceFiles(answer)]),
            None => DialogOutcome::Open(Vec::new()),
        }
    }
}
