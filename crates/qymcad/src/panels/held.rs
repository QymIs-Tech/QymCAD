//! THE QUESTION BEFORE WHAT IS HELD FOR A YES ([`crate::program::held`]): how many files of the same names the folder
//! chosen holds already, asked once for all of them, or the file of the person's own about to be deleted. Yes (Enter)
//! does it, No (Esc) leaves everything as it is.

use egui_phosphor::regular as ph;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_shell::{Dialog, DialogId, DialogOutcome, Modality, PanelView};

use super::dialogs::HELD;
use super::question::{Answers, yes_or_no};
use crate::ask::{Ask, HeldAnswer, YesNo};
use crate::program::Program;
use crate::program::held::{Held, ReplaceWhy};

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
        let changed = matches!(held, Held::Replace(files) if matches!(files.why, ReplaceWhy::Changed { .. }));
        let phrase = match held {
            Held::Replace(files) => match &files.why {
                ReplaceWhy::There { count } => Phrase::new(key!("replace-files-there"))
                    .with("count", Arg::count(*count))
                    .with("folder", Arg::path(&files.ask.folder)),
                ReplaceWhy::Changed { names } => Phrase::new(key!("replace-files-changed"))
                    .with("names", Arg::List(names.iter().cloned().map(Arg::Text).collect()))
                    .with("folder", Arg::path(&files.ask.folder)),
            },
            Held::Remove(gone) => Phrase::new(key!("confirm-delete-what")).with("what", Arg::from(gone.name.clone())),
        };
        ui.label(words.say(&phrase));
        let mut answer = yes_or_no(ui, words, Answers { yes: key!("confirm-yes"), no: key!("confirm-no") }).map(
            |answer| match answer {
                YesNo::Yes => HeldAnswer::Yes,
                YesNo::No => HeldAnswer::No,
            },
        );
        // files changed outside the program may be kept and the rest written
        if changed && ui.button(words.say_key(key!("replace-keep-changed"))).clicked() {
            answer = Some(HeldAnswer::KeepChanged);
        }
        match answer {
            Some(answer) => DialogOutcome::Closed(vec![Ask::Held(answer)]),
            None => DialogOutcome::Open(Vec::new()),
        }
    }
}
