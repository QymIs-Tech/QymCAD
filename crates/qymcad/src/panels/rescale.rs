//! AN IMPORT SCALED AGAIN, asked from its node, as the released window asked it again: the file it came from, its
//! factor as it stands now, the steps between millimetres, centimetres and metres and a field for any other. The view
//! shows the model at every factor chosen while the window asks, a try that is no step; Enter or Apply keeps the
//! factor as one step of undo, every body that came in from the file moved with it; Esc or Cancel leaves the import as
//! it was.

use egui_phosphor::regular as ph;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_session::Factors;
use qymcad_shell::{Dialog, DialogId, DialogOutcome, Modality, PanelView};

use crate::ask::{Ask, RescaleAsk};
use crate::program::Program;

/// The window of an import scaled again.
pub(crate) const RESCALE: &str = "import-rescale";

/// The windows of this module.
pub(crate) fn all() -> Vec<Box<dyn Dialog<Ask>>> {
    vec![Box::new(RescaleWindow::default())]
}

/// The window and the factor it shows, for the asking it was opened by.
#[derive(Default)]
struct RescaleWindow {
    /// The asking the factor was set for; 0 once the window closed, so the next asking is taken afresh.
    number: u64,
    /// The factor shown.
    factor: f64,
    /// The factor the view was last asked to show the model at; `None` before the first try.
    tried: Option<f64>,
}

impl Dialog<Ask> for RescaleWindow {
    fn id(&self) -> DialogId {
        DialogId::new(RESCALE)
    }

    fn modality(&self) -> Modality {
        Modality::Modeless
    }

    fn title(&self, view: &dyn PanelView) -> String {
        super::titled(view, ph::RULER, key!("import-scale-title"))
    }

    fn show(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> DialogOutcome<Ask> {
        let Some(program) = Program::of(view) else { return DialogOutcome::Closed(Vec::new()) };
        let Some(asked) = &program.hand.rescaling else { return DialogOutcome::Closed(Vec::new()) };
        let words = &program.world.words;
        if self.number != asked.number {
            *self = RescaleWindow { number: asked.number, factor: asked.start, tried: Some(asked.start) };
        }
        ui.label(words.say(&Phrase::new(key!("import-scale-file")).with("file", Arg::Text(asked.file.clone()))));
        super::landing::factor_row(ui, words, &mut self.factor);
        ui.separator();
        let mut keep = ui.input(|input| input.key_pressed(egui::Key::Enter));
        let mut leave = ui.input(|input| input.key_pressed(egui::Key::Escape));
        let _buttons = ui.horizontal(|ui| {
            keep |= ui.button(words.say_key(key!("import-scale-apply"))).clicked();
            leave |= ui.button(words.say_key(key!("nav-cancel"))).clicked();
        });
        if leave {
            self.number = 0;
            return DialogOutcome::Closed(vec![Ask::Rescale(RescaleAsk::Leave)]);
        }
        if keep {
            self.number = 0;
            return DialogOutcome::Closed(vec![Ask::Rescale(RescaleAsk::Keep(self.factor))]);
        }
        if self.tried.is_some_and(|tried| (Factors { set: self.factor, with: tried }).same()) {
            return DialogOutcome::Open(Vec::new());
        }
        self.tried = Some(self.factor);
        DialogOutcome::Open(vec![Ask::Rescale(RescaleAsk::Try(self.factor))])
    }

    /// The window closed by its cross leaves the import as it was, as Esc does: the factors tried are dropped.
    fn crossed(&mut self, _view: &dyn PanelView) -> Vec<Ask> {
        self.number = 0;
        vec![Ask::Rescale(RescaleAsk::Leave)]
    }
}
