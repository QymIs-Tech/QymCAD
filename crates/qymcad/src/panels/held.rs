//! THE QUESTION BEFORE WHAT IS HELD FOR A YES ([`crate::program::held`]): how many files of the same names the folder
//! chosen holds already, asked once for all of them, or the file of the person's own about to be deleted. Yes (Enter)
//! does it, No (Esc) leaves everything as it is.

use egui_phosphor::regular as ph;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_shell::{Dialog, DialogId, DialogOutcome, Modality, PanelView};

use super::dialogs::HELD;
use super::question::{Answers, yes_or_no};
use crate::ask::Ask;
use crate::program::Program;
use crate::program::held::Held;

/// The question about what is held.
pub(crate) struct HeldQuestion;

impl Dialog<Ask> for HeldQuestion {
    fn id(&self) -> DialogId {
        DialogId::new(HELD)
    }

    fn modality(&self) -> Modality {
        Modality::Modal
    }

    fn title(&self, view: &dyn PanelView) -> String {
        match Program::of(view).and_then(|program| program.hand.held.as_ref()) {
            Some(Held::Remove(_)) => super::titled(view, ph::TRASH, key!("win-delete-q")),
            Some(Held::Replace(_)) | None => super::titled(view, ph::WARNING, key!("win-replace-q")),
        }
    }

    fn show(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> DialogOutcome<Ask> {
        let Some(program) = Program::of(view) else { return DialogOutcome::Closed(Vec::new()) };
        let Some(held) = &program.hand.held else { return DialogOutcome::Closed(Vec::new()) };
        let words = &program.world.words;
        let phrase = match held {
            Held::Replace(files) => Phrase::new(key!("replace-files-there"))
                .with("count", Arg::count(files.there))
                .with("folder", Arg::path(&files.ask.folder)),
            Held::Remove(gone) => Phrase::new(key!("confirm-delete-what")).with("what", Arg::from(gone.name.clone())),
        };
        ui.label(words.say(&phrase));
        match yes_or_no(ui, words, Answers { yes: key!("confirm-yes"), no: key!("confirm-no") }) {
            Some(answer) => DialogOutcome::Closed(vec![Ask::Held(answer)]),
            None => DialogOutcome::Open(Vec::new()),
        }
    }
}
