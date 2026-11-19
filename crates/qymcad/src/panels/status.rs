//! THE LINE OF MESSAGES at the bottom of the window: what the board says now in its tone's colour and mark, what the
//! workbench worked in shows beside it, and at the right end the unit, where the pointer stands and the faults, laid by
//! the shell's one status line so the badges never go off the end.

use qymcad_doc::AnyId;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_session::Slate;
use qymcad_shell::{LineWords, Panel, PanelView, status_line_beside};
use qymcad_ui::{NoticeSize, colour, notice_job};
use qymcad_view::View;

use crate::ask::Ask;
use crate::program::Program;

/// THE LINE OF MESSAGES.
pub(crate) struct StatusLine;

impl Panel<Ask> for StatusLine {
    fn fill(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> Vec<Ask> {
        let Some(program) = Program::of(view) else { return Vec::new() };
        let world = &program.world;
        let read = world.session.read();
        let board = read.board();
        // what was said last, kept until something new is said, while a tool is in hand too (its hint stands on its
        // plate); with nothing ever said, where to begin on a blank document, else where the person stands
        let kept = read.faults();
        let faults = kept.as_slice();
        // the words of a fault lead where the badges lead: it is the line a person reads first
        let fault_said =
            board.status().is_some_and(|notice| super::faults::is_fault(notice.tone)) && !faults.is_empty();
        // a quiet rebuild running says so over the line in the tone of information, as the released line read
        // "Rebuilding 3 node(s)..." until it ended and the words of the operation it covered came back; a loud one says
        // it on its card and leaves the line alone
        let running = read.running();
        let rebuilding = running
            .iter()
            .find(|job| job.kind == qymcad_jobs::JobKind::Rebuild && job.presence == qymcad_jobs::Presence::Quiet);
        let message = if let Some(job) = &rebuilding {
            let said = qymcad_notice::Notice { tone: qymcad_phrase::Tone::Info, phrase: job.label.clone() };
            egui::WidgetText::from(notice_job(ui, &said, NoticeSize::Line, &world.looks.palette, &world.words))
        } else if let Some(notice) = board.status() {
            // information and a step done are plain words in the colour of the line, as the rest of the line
            egui::WidgetText::from(notice_job(ui, notice, NoticeSize::Line, &world.looks.palette, &world.words))
        } else if read.slate() == Slate::Blank {
            // a blank document says where to begin, as the released program greeted its first minute
            egui::WidgetText::from(world.words.say_key(key!("g-start-hint")))
        } else {
            let doc = read.doc();
            let here = qymcad_ops::component_worked_in(doc, read.context());
            let name = crate::panels::said_name(&world.words, doc, AnyId::Component(here));
            egui::WidgetText::from(world.words.say(&Phrase::new(key!("g-context-is")).with("name", Arg::Text(name))))
        };
        // beside it, what the workbench worked in shows there: the freedom of the sketch open in its colour
        let beside = world
            .active_bench()
            .and_then(|bench| {
                let held = crate::program::tool::held_records(&program.hand.tools);
                world.with_bench(&held, |view| world.registry.status_words(&bench, view))
            })
            .map(|words| {
                let tint = colour(world.looks.palette.colour(words.role));
                egui::WidgetText::from(egui::RichText::new(world.words.say(&words.words)).color(tint))
            });
        let readout = pointer_readout(ui.ctx(), &read.view().view, &world.words);
        let mut noted = None;
        let line = status_line_beside(ui, LineWords { message, beside }, |ui| {
            ui.label(egui::RichText::new(world.words.unit(qymcad_value::Quantity::Length).trim()).weak());
            ui.separator();
            ui.monospace(readout);
            noted = super::updates::note(ui, program);
            ui.separator();
            super::faults::badges(ui, world, faults)
        });
        let words_clicked = fault_said && line.message.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
        if words_clicked || line.inner {
            return super::faults::lead_to_faults(world, faults);
        }
        noted.into_iter().collect()
    }
}

/// THE PLACE UNDER THE POINTER as the line shows it at its right end: the point of the open sketch's sheet under the
/// pointer, through the one display of a length (millimetres, the person's decimals); dashes in the 3D view, where a
/// pointer has no one point, and with the pointer off the sheet.
fn pointer_readout(ctx: &egui::Context, view: &View, words: &qymcad_words::Words) -> String {
    let at = ctx.pointer_hover_pos().map(qymcad_ui::screen_of);
    match (view, at) {
        (View::Flat(sheet), Some(at)) if sheet.viewport.contains(at) => {
            let on = sheet.unproject(at);
            let digits = |mm: f64| words.digits(qymcad_value::Quantity::Length, mm);
            format!("X {}  Y {}", digits(on.x), digits(on.y))
        }
        (View::Flat(_) | View::Space(_), _) => NO_PLACE.to_owned(),
    }
}

/// The readout with no point under the pointer.
const NO_PLACE: &str = "X \u{2014}  Y \u{2014}";
