//! THE QUESTION WHEN A STEP TOOK AWAY THE SUPPORT OF A SKETCH OR A DATUM ([`qymcad_session::SeatLostQuestion`]): which
//! sketches and datums stand without their support, what each answer does, and three answers - a plane where each
//! stands (Enter), leave them where they are (Esc), pick the support again ([`crate::program::seats`]).

use egui_phosphor::regular as ph;
use qymcad_doc::AnyId;
use qymcad_phrase::{Phrase, key};
use qymcad_shell::{Dialog, DialogId, DialogOutcome, Modality, PanelView};

use super::dialogs::SEAT_LOST;
use crate::ask::{Ask, SeatLostAsk};
use crate::program::Program;

/// THE QUESTION "THE SUPPORT OF THE SKETCH IS GONE".
pub(crate) struct SeatLostWindow;

impl Dialog<Ask> for SeatLostWindow {
    fn id(&self) -> DialogId {
        DialogId::new(SEAT_LOST)
    }

    fn modality(&self) -> Modality {
        Modality::Modal
    }

    fn title(&self, view: &dyn PanelView) -> String {
        super::titled(view, ph::WARNING, key!("win-seat-lost"))
    }

    fn show(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> DialogOutcome<Ask> {
        let Some(program) = Program::of(view) else { return DialogOutcome::Closed(Vec::new()) };
        let Some(question) = program.world.session.seat_lost() else { return DialogOutcome::Closed(Vec::new()) };
        let read = program.world.session.read();
        let words = &program.world.words;
        let doc = read.doc();
        for sketch in &question.sketches {
            let name = qymcad_doc::display_name_arg(&doc, AnyId::Sketch(*sketch));
            ui.label(words.say(&Phrase::new(key!("seat-lost-sketch")).with("name", name)));
        }
        for datum in &question.datums {
            let name = qymcad_doc::display_name_arg(&doc, AnyId::Node(*datum));
            ui.label(words.say(&Phrase::new(key!("seat-lost-datum")).with("name", name)));
        }
        ui.weak(words.say_key(key!("seat-lost-what")));
        let mut answer = None;
        if ui.input(|input| input.key_pressed(egui::Key::Enter)) {
            answer = Some(SeatLostAsk::Plane);
        } else if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            answer = Some(SeatLostAsk::Leave);
        }
        let _row = ui.horizontal(|ui| {
            if ui.button(words.say_key(key!("seat-lost-plane"))).clicked() {
                answer = Some(SeatLostAsk::Plane);
            }
            if ui.button(words.say_key(key!("seat-lost-leave"))).clicked() {
                answer = Some(SeatLostAsk::Leave);
            }
            if ui.button(words.say_key(key!("seat-lost-repick"))).clicked() {
                answer = Some(SeatLostAsk::Repick);
            }
        });
        match answer {
            Some(ask) => DialogOutcome::Closed(vec![Ask::SeatLost(ask)]),
            None => DialogOutcome::Open(Vec::new()),
        }
    }
}
