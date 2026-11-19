//! THE QUESTION BEFORE A DELETE: what goes, by name; what is built on it, by name (the first eight, then how many
//! more); a tick deciding its fate - by default it stays, red with its reason, for the person to repair; ticked, it
//! goes too. Yes (Enter) deletes, No (Esc) leaves everything as it was. A general line saying "with what depends on
//! it" is true but does not answer "what am I about to lose"; the names do, and they come from the delete the tick
//! runs ([`qymcad_ops::built_on`]), so the question names exactly what the tick takes. What goes is named as the
//! released question named it ("the feature", "the sketch ...", "the part ... with everything in it", "the body ..."),
//! both read from the one door of a delete ([`qymcad_tree::deletion`]), which also says what a body's delete takes.

use egui_phosphor::regular as ph;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_shell::{Dialog, DialogId, DialogOutcome, Modality, PanelView};
use qymcad_ui::glyph_words;

use super::dialogs::DELETE;
use crate::ask::{Ask, DeleteAsk};
use crate::program::Program;

/// How many records built on what goes are named; past it, how many more.
const NAMED_MOST: usize = 8;

/// Whether what is built on the records goes with them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum WithDependents {
    /// It stays, red with its reason.
    #[default]
    Stays,
    /// It goes too.
    Goes,
}

/// THE QUESTION BEFORE A DELETE.
#[derive(Default)]
pub(crate) struct DeleteQuestion {
    dependents: WithDependents,
    /// The question as last read and what it was read for: a frame of the open question walks neither the bodies nor
    /// the timeline again.
    kept: Option<KeptQuestion>,
}

/// The question before a delete as read for a revision and a list of what is asked about.
struct KeptQuestion {
    seen: super::tree::seen::SeenKey,
    doomed: Vec<qymcad_doc::ItemRef>,
    question: qymcad_tree::DeleteQuestion,
}

impl Dialog<Ask> for DeleteQuestion {
    fn id(&self) -> DialogId {
        DialogId::new(DELETE)
    }

    fn modality(&self) -> Modality {
        Modality::Modal
    }

    fn title(&self, view: &dyn PanelView) -> String {
        super::titled(view, ph::TRASH, key!("win-delete-q"))
    }

    fn show(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> DialogOutcome<Ask> {
        let Some(program) = Program::of(view) else { return DialogOutcome::Closed(Vec::new()) };
        let world = &program.world;
        let words = &world.words;
        let doomed = &program.hand.deleting;
        if doomed.is_empty() {
            return DialogOutcome::Closed(Vec::new());
        }
        let seen = super::tree::seen::SeenKey::of(world.session.read());
        let kept = match self.kept.take() {
            Some(kept) if kept.seen == seen && kept.doomed == *doomed => kept,
            Some(_) | None => KeptQuestion {
                seen,
                doomed: doomed.clone(),
                question: crate::panels::tree::seen::with_input(world, |input| {
                    qymcad_tree::deletion(input, doomed).question
                }),
            },
        };
        let question = kept.question.clone();
        self.kept = Some(kept);
        let what = Arg::List(question.what.into_iter().map(|phrase| Arg::Phrase(Box::new(phrase))).collect());
        ui.label(words.say(&Phrase::new(key!("confirm-delete-what")).with("what", what)));
        let built = question.built_on;
        if built.is_empty() {
            ui.weak(words.say_key(key!("confirm-cascade")));
        } else {
            let mut goes = self.dependents == WithDependents::Goes;
            if ui.checkbox(&mut goes, words.say_key(key!("confirm-with-dependents"))).changed() {
                self.dependents = if goes { WithDependents::Goes } else { WithDependents::Stays };
            }
            if self.dependents == WithDependents::Stays {
                ui.weak(words.say_key(key!("confirm-dependents-stay")));
            }
            ui.weak(words.say(&Phrase::new(key!("confirm-cascade-n")).with("n", Arg::count(built.len()))));
            for name in built.iter().take(NAMED_MOST) {
                ui.weak(glyph_words(ph::DOT, &words.name(name)));
            }
            if built.len() > NAMED_MOST {
                ui.weak(
                    words.say(
                        &Phrase::new(key!("confirm-cascade-more"))
                            .with("n", Arg::count(built.len().saturating_sub(NAMED_MOST))),
                    ),
                );
            }
        }
        let mut answer = None;
        if ui.input(|input| input.key_pressed(egui::Key::Enter)) {
            answer = Some(self.yes());
        } else if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            answer = Some(DeleteAsk::Cancel);
        }
        let _row = ui.horizontal(|ui| {
            if ui.button(words.say_key(key!("confirm-yes"))).clicked() {
                answer = Some(self.yes());
            }
            if ui.button(words.say_key(key!("confirm-no"))).clicked() {
                answer = Some(DeleteAsk::Cancel);
            }
            ui.weak(words.say_key(key!("confirm-keys")));
        });
        match answer {
            Some(ask) => {
                self.dependents = WithDependents::Stays;
                DialogOutcome::Closed(vec![Ask::Delete(ask)])
            }
            None => DialogOutcome::Open(Vec::new()),
        }
    }
}

impl DeleteQuestion {
    /// The answer yes, as the tick stands.
    fn yes(&self) -> DeleteAsk {
        match self.dependents {
            WithDependents::Stays => DeleteAsk::Alone,
            WithDependents::Goes => DeleteAsk::WithDependents,
        }
    }
}
