//! THE UNITS AND THE SCALE OF A FILE BROUGHT IN, answered before it lands: a model whose file names no unit (STL, OBJ,
//! PLY), or whose size is past what any part is, waits on the session ([`qymcad_session::PendingLanding`]) until the
//! person says what the file is drawn in and by what factor to take it. The window starts in the unit remembered for
//! the file's format, and the view shows the model at every factor chosen while it asks. Enter or Import lands it at
//! that factor, one step of undo; Esc or Cancel drops it and nothing comes in.

use egui_phosphor::regular as ph;
use qymcad_doc::ValueInput;
use qymcad_io::{FileUnit, FileUnitSeen};
use qymcad_math::Vec3;
use qymcad_ops::ImportScale;
use qymcad_phrase::{Arg, DisplayName, Phrase, key};
use qymcad_session::{Factors, ModelSize, PendingAnswer, PendingQuestion, ScaleQuestion, unit_by_factor};
use qymcad_shell::{Dialog, DialogId, DialogOutcome, Modality, PanelView};
use qymcad_ui::{ChoiceList, Labelled, choice};
use qymcad_value::Quantity;
use qymcad_words::Words;

use crate::ask::Ask;
use crate::program::Program;

/// The window about the scale of a file brought in.
pub(crate) const IMPORT_SCALE: &str = "import-scale";

/// The factors offered in a list, beside the field for any other: the steps between millimetres, centimetres and
/// metres both ways.
const FACTORS: [f64; 7] = [0.001, 0.01, 0.1, 1.0, 10.0, 100.0, 1000.0];

/// The least and the most factor the field takes: a millionth to a million, past every unit a file is drawn in.
const LEAST_FACTOR: f64 = 1e-6;
/// The most factor the field takes.
const MOST_FACTOR: f64 = 1e6;

/// How fast a drag of the field of the factor changes it, per point.
const FACTOR_SPEED: f64 = 0.01;

/// The window and the answer it is building: the factor shown, for the file it was shown for.
#[derive(Default)]
pub(crate) struct ImportScaleWindow {
    /// The file the factor belongs to: another file waiting starts at its own factor.
    file: String,
    /// The factor shown.
    factor: f64,
    /// The factor the view was last asked to show the model at.
    tried: f64,
}

impl Dialog<Ask> for ImportScaleWindow {
    fn id(&self) -> DialogId {
        DialogId::new(IMPORT_SCALE)
    }

    fn modality(&self) -> Modality {
        Modality::Modeless
    }

    fn title(&self, view: &dyn PanelView) -> String {
        super::titled(view, ph::RULER, key!("import-scale-title"))
    }

    fn size(&self) -> egui::Vec2 {
        egui::vec2(WIDTH, HEIGHT)
    }

    fn show(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> DialogOutcome<Ask> {
        let Some(program) = Program::of(view) else { return DialogOutcome::Closed(Vec::new()) };
        let world = &program.world;
        let words = &world.words;
        let read = world.session.read();
        let Some(pending) = read.pending() else { return DialogOutcome::Closed(Vec::new()) };
        let PendingQuestion::Scale(question) = pending.question() else {
            return DialogOutcome::Closed(Vec::new());
        };
        // a file starts in the unit the session remembered for its format, which the view already shows it in, so
        // Enter lands it there and keeps the unit
        if self.file != pending.file() {
            pending.file().clone_into(&mut self.file);
            self.factor = question.start.map_or(1.0, |unit| unit.length().mm);
            self.tried = self.factor;
        }
        let unitless = question.unit == FileUnitSeen::NotStated;
        ui.label(words.say(&Phrase::new(key!("import-scale-file")).with("file", Arg::Text(self.file.clone()))));
        if unitless {
            ui.label(words.say_key(key!("import-scale-unit")));
            // a factor typed that is no unit's shows no unit in the list
            if let Some(unit) = unit_list(ui, words, unit_by_factor(self.factor)) {
                self.factor = unit.length().mm;
            }
        }
        factor_row(ui, words, &mut self.factor);
        let size = question.size.unwrap_or(Vec3::ZERO);
        let in_file = [size.x, size.y, size.z].map(|side| words.digits(Quantity::Plain, side)).join(" x ");
        let lands = words.sides(&[size.x * self.factor, size.y * self.factor, size.z * self.factor]);
        ui.label(words.say(&Phrase::new(key!("import-scale-in-file")).with("size", Arg::Text(in_file))));
        ui.label(words.say(&Phrase::new(key!("import-scale-lands")).with("size", Arg::Text(lands))));
        let largest = size.x.max(size.y).max(size.z) * self.factor;
        match ModelSize::of(largest) {
            ModelSize::Small => {
                let _small = ui.label(egui::RichText::new(words.say_key(key!("import-scale-small"))).weak());
            }
            ModelSize::Large => {
                let _big = ui.label(egui::RichText::new(words.say_key(key!("import-scale-big"))).weak());
            }
            ModelSize::Usual => {}
        }
        ui.separator();
        let mut take = ui.input(|input| input.key_pressed(egui::Key::Enter));
        let mut drop = ui.input(|input| input.key_pressed(egui::Key::Escape));
        let _buttons = ui.horizontal(|ui| {
            take |= ui.button(words.say_key(key!("import-scale-import"))).clicked();
            drop |= ui.button(words.say_key(key!("io-cancel-import"))).clicked();
        });
        if drop {
            return DialogOutcome::Closed(vec![Ask::Landing(PendingAnswer::Drop)]);
        }
        if take {
            return DialogOutcome::Closed(vec![Ask::Landing(answer(&question, self.factor))]);
        }
        // THE VIEW FOLLOWS THE FACTOR CHOSEN while the window asks, so the size is seen before it is taken, as a try
        // of the session that is no step
        if (Factors { set: self.factor, with: self.tried }).same() {
            return DialogOutcome::Open(Vec::new());
        }
        self.tried = self.factor;
        DialogOutcome::Open(vec![Ask::TryLanding(answer(&question, self.factor))])
    }
}

/// The list of the units a file may be drawn in, showing `now`; the unit picked, when another was.
fn unit_list(ui: &mut egui::Ui, words: &Words, now: Option<FileUnit>) -> Option<FileUnit> {
    let named = |unit: FileUnit| Some(Labelled::of_key(Some(unit), unit_word(unit)?));
    let units: Vec<Labelled<Option<FileUnit>>> = FileUnit::ASKED.into_iter().filter_map(named).collect();
    let id = egui::Id::new("import-scale-unit");
    choice(ui, &ChoiceList { id, current: &now, items: &units, words }).flatten()
}

/// THE ROW OF THE FACTOR: the list of the steps between millimetres, centimetres and metres, and the field for any
/// other, as the window of a file brought in and the window of an import scaled again show it. A factor typed that is
/// no step shows none in the list.
pub(super) fn factor_row(ui: &mut egui::Ui, words: &Words, factor: &mut f64) {
    let _factors = ui.horizontal_wrapped(|ui| {
        ui.label(words.say_key(key!("import-scale-factor")));
        let steps = FACTORS.map(|step| Labelled::new(step, DisplayName::Given(words.digits(Quantity::Scale, step))));
        let now = FACTORS.into_iter().find(|step| Factors { set: *factor, with: *step }.same()).unwrap_or(*factor);
        let id = egui::Id::new("import-scale-factor");
        if let Some(step) = choice(ui, &ChoiceList { id, current: &now, items: &steps, words }) {
            *factor = step;
        }
        let _typed = ui.add(egui::DragValue::new(factor).speed(FACTOR_SPEED).range(LEAST_FACTOR..=MOST_FACTOR));
    });
}

/// The width of the window, points: the size of a model in the file and as it lands in one line each.
const WIDTH: f32 = 460.0;
/// The height of the window, points.
const HEIGHT: f32 = 220.0;

/// The answer for `factor`: a unit the file is drawn in when the factor is one of them and the file names none (so the
/// landing remembers it), else the factor itself; the file's own numbers at one.
fn answer(question: &ScaleQuestion, factor: f64) -> PendingAnswer {
    let unit = unit_by_factor(factor);
    match (question.unit, unit) {
        (FileUnitSeen::NotStated, Some(unit)) => PendingAnswer::Unit(unit),
        (FileUnitSeen::NotStated | FileUnitSeen::Stated(_), _) if unit == Some(FileUnit::Millimetre) => {
            PendingAnswer::Scale(ImportScale::AsFile)
        }
        (FileUnitSeen::NotStated | FileUnitSeen::Stated(_), _) => {
            PendingAnswer::Scale(ImportScale::Factor(ValueInput::Literal(factor)))
        }
    }
}

/// The words of a unit offered ([`FileUnit::ASKED`]); none for a unit only a file names.
fn unit_word(unit: FileUnit) -> Option<qymcad_phrase::Key> {
    Some(match unit {
        FileUnit::Micron => key!("import-unit-micron"),
        FileUnit::Millimetre => key!("import-unit-mm"),
        FileUnit::Centimetre => key!("import-unit-cm"),
        FileUnit::Metre => key!("import-unit-m"),
        FileUnit::Inch => key!("import-unit-inch"),
        FileUnit::Foot => key!("import-unit-foot"),
        FileUnit::Decimetre
        | FileUnit::Yard
        | FileUnit::Kilometre
        | FileUnit::Mile
        | FileUnit::Mil
        | FileUnit::Microinch => return None,
    })
}

/// A scale tried while the window asks: the session shows the model at it as a gesture that is no step.
pub(crate) fn try_landing(world: &mut crate::program::World, answer: &PendingAnswer) {
    let _shown = world.session.try_answer(answer);
}

/// THE UNITS LAST CHOSEN KEPT BETWEEN RUNS: after a file waiting to land is answered, the unit the session remembers
/// for each format whose files name none is written into the state of the machine when it changed, so the next run
/// starts the file of that format in the same unit.
pub(crate) fn remember_units(world: &mut crate::program::World) {
    let codes = world.session.read().import_units().codes();
    if codes != world.store.machine().import_units {
        let _saved = world.store.remember(|machine| machine.import_units = codes);
    }
}
