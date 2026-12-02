//! THE QUESTION "UNLINK?" before a tied component is moved by hand ([`crate::program::unlink`]): what it is tied to,
//! by name - the face or the edge of which other part - what unlinking does, and two answers. Yes (Enter) unlinks and
//! moves it, No (Esc) leaves it where it was.

use egui_phosphor::regular as ph;
use qymcad_doc::{AnyId, ExternalSource};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_shell::{Dialog, DialogId, DialogOutcome, Modality, PanelView};

use super::dialogs::UNLINK;
use crate::ask::{Ask, UnlinkAsk};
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
        let mut answer = None;
        if ui.input(|input| input.key_pressed(egui::Key::Enter)) {
            answer = Some(UnlinkAsk::Yes);
        } else if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            answer = Some(UnlinkAsk::No);
        }
        let _row = ui.horizontal(|ui| {
            if ui.button(words.say_key(key!("unlink-yes"))).clicked() {
                answer = Some(UnlinkAsk::Yes);
            }
            if ui.button(words.say_key(key!("unlink-no"))).clicked() {
                answer = Some(UnlinkAsk::No);
            }
            ui.weak(words.say_key(key!("confirm-keys")));
        });
        match answer {
            Some(ask) => DialogOutcome::Closed(vec![Ask::Unlink(ask)]),
            None => DialogOutcome::Open(Vec::new()),
        }
    }
}
