//! THE QUESTION "UNLINK?" before a tied component is moved by hand ([`crate::program::unlink`]): what it is tied to,
//! by name - the face or the edge of which other part - what unlinking does, and two answers. Yes (Enter) unlinks and
//! moves it, No (Esc) leaves it where it was.

use egui_phosphor::regular as ph;
use qymcad_doc::{AnyId, ExternalSource};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_shell::{Dialog, DialogId, DialogOutcome, Modality, PanelView};

use super::dialogs::UNLINK;
use super::question::{Answers, yes_or_no};
use crate::ask::Ask;
use crate::program::Program;

/// THE QUESTION "UNLINK?".
pub(crate) struct UnlinkQuestion;

impl Dialog<Ask> for UnlinkQuestion {
    fn id(&self) -> DialogId {
        DialogId::new(UNLINK)
    }

    fn modality(&self) -> Modality {
        Modality::Modal
    }

    fn title(&self, view: &dyn PanelView) -> String {
        super::titled(view, ph::LINK_BREAK, key!("win-unlink-q"))
    }

    fn show(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> DialogOutcome<Ask> {
        let Some(program) = Program::of(view) else { return DialogOutcome::Closed(Vec::new()) };
        let Some(held) = &program.hand.unlinking else { return DialogOutcome::Closed(Vec::new()) };
        let words = &program.world.words;
        let doc = program.world.session.read().doc();
        for tie in &held.ties {
            let Some(record) = doc.external_ref(*tie) else { continue };
            let part = qymcad_doc::display_name_arg(&doc, AnyId::Component(record.consumer));
            let what = match record.source {
                ExternalSource::Face { .. } => key!("unlink-a-face"),
                ExternalSource::Edge { .. } => key!("unlink-an-edge"),
                ExternalSource::Vertex { .. } => key!("unlink-a-vertex"),
                ExternalSource::Body { .. } => key!("unlink-a-body"),
                ExternalSource::Sketch { .. } => key!("unlink-a-sketch"),
            };
            let other = qymcad_doc::source_part_name(&doc, &record.source);
            let phrase = Phrase::new(key!("unlink-tied"))
                .with("part", part)
                .with("what", Arg::Phrase(Box::new(Phrase::new(what))))
                .with("other", other.map_or_else(|| Arg::Text(String::new()), Arg::from));
            ui.label(words.say(&phrase));
        }
        ui.weak(words.say_key(key!("unlink-what-it-does")));
        match yes_or_no(ui, words, Answers { yes: key!("unlink-yes"), no: key!("unlink-no") }) {
            Some(ask) => DialogOutcome::Closed(vec![Ask::Unlink(ask)]),
            None => DialogOutcome::Open(Vec::new()),
        }
    }
}
