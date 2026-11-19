//! THE PARAMETERS WINDOW: every number of the document a person named, in one table - the parameters of the document
//! (a name, a formula, the number it comes to) and the named values of sketches, operations and joints (a name, where
//! the value lives, its formula, its number). A search over names and paths stands above the table; the reasons a row
//! has no number stand under it across the whole width, since the narrowest column is no place for a sentence.
//!
//! Every field is the program's one value field ([`qymcad_ui::expr_field`]): what is typed lives in the field until
//! Enter, Tab or a click elsewhere commits it, so the document never holds half a name or half a formula; a text the
//! document's own check refuses stays as typed with the reason under it. Each commit is one request of the edit door,
//! one step of the history. The fields share the width of the window: a long name is typed in full, not under the
//! edge.

use qymcad_ui::glyph_words;
use std::collections::HashMap;

use egui_phosphor::regular as ph;
use qymcad_doc::{DocView, DriverRow, Evaluation, ParamRec, ValueKey, check_rename};
use qymcad_notice::Notice;
use qymcad_ops::{OpRequest, OpsSettle, ParamDraft, SetValue, ValueOp};
use qymcad_phrase::{Arg, Phrase, Tone, key};
use qymcad_shell::{Dialog, DialogId, DialogOutcome, Modality, PanelView};
use qymcad_ui::{
    Completion, Drivers, FieldContext, FieldEvent, FieldState, Focus, Judged, NoticeSize, StoredField, expr_field,
    say as voice, stored_field, tone_colour_in,
};
use qymcad_value::{Ident, Quantity, Rename};

use super::bench::DocValues;
use super::dialogs::PARAMS;
use super::named::named_values;
use crate::ask::Ask;
use crate::program::Program;

/// The width the window opens at, points, as the released program's.
const WINDOW_WIDTH: f32 = 360.0;
/// The narrowest name field, points: a name of a dozen letters stays whole in a narrow window.
const NAME_MIN: f32 = 90.0;
/// The narrowest formula field, points.
const EXPR_MIN: f32 = 120.0;
/// The share of the width of the table a name field takes.
const NAME_SHARE: f32 = 0.30;
/// The share of the width of the table a formula field takes.
const EXPR_SHARE: f32 = 0.38;
/// The tallest the table stands before it scrolls, points: 150 rows would run the window and its Add button off the
/// screen.
const ROWS_MAX_HEIGHT: f32 = 420.0;
/// The shortest the table stands, points.
const ROWS_MIN_HEIGHT: f32 = 120.0;
/// The width of the search field, points.
const SEARCH_WIDTH: f32 = 160.0;

/// The field of the name of the row Add opened.
const DRAFT_NAME: &str = "param-name-draft";
/// The field of the value of the row Add opened.
const DRAFT_VALUE: &str = "param-formula-draft";

/// THE PARAMETERS WINDOW: what is searched, and the state of every field being typed into.
#[derive(Default)]
pub(crate) struct Parameters {
    search: String,
    fields: HashMap<egui::Id, FieldState>,
    /// The row Add opened, while its name or its value is still to come.
    draft: Option<ParamDraft>,
}

/// What a row of the table is about: a parameter of the document or a named value elsewhere.
#[derive(Clone, Copy)]
enum RowOf<'a> {
    /// A parameter.
    Param(&'a ParamRec),
    /// A named value of a sketch, an operation, a joint.
    Named(&'a DriverRow),
}

/// What the table is drawn with.
struct Table<'a> {
    doc: DocView<'a>,
    specs: &'a OpsSettle,
    rows: &'a [DriverRow],
    evaluation: &'a Evaluation,
    program: &'a Program,
    widths: Widths,
}

/// What the rows answered: the requests, and the reasons rows have no number, said under the table.
#[derive(Default)]
struct Answered {
    asks: Vec<Ask>,
    reasons: Vec<Notice>,
}

/// The widths of the two kinds of field.
#[derive(Clone, Copy)]
struct Widths {
    name: f32,
    formula: f32,
}

impl Dialog<Ask> for Parameters {
    fn id(&self) -> DialogId {
        DialogId::new(PARAMS)
    }

    fn modality(&self) -> Modality {
        Modality::Modeless
    }

    fn title(&self, view: &dyn PanelView) -> String {
        super::titled(view, ph::FUNCTION, key!("win-params"))
    }

    fn size(&self) -> egui::Vec2 {
        egui::vec2(WINDOW_WIDTH, ROWS_MAX_HEIGHT)
    }

    fn show(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> DialogOutcome<Ask> {
        let Some(program) = Program::of(view) else { return DialogOutcome::Closed(Vec::new()) };
        let world = &program.world;
        let words = &world.words;
        let read = world.session.read();
        let doc = read.doc();
        let specs = OpsSettle::new(world.pool.budget());
        let evaluation = &read.state().evaluation;
        let rows = named_values(world);
        let mut out = Answered::default();
        ui.label(egui::RichText::new(words.say_key(key!("par-hint"))).weak().small());
        ui.separator();
        let _search = ui.horizontal(|ui| {
            ui.label(ph::MAGNIFYING_GLASS);
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .desired_width(SEARCH_WIDTH)
                    .hint_text(words.say_key(key!("par-search"))),
            )
        });
        let available = ui.available_width();
        let widths =
            Widths { name: (available * NAME_SHARE).max(NAME_MIN), formula: (available * EXPR_SHARE).max(EXPR_MIN) };
        let table = Table { doc, specs: &specs, rows: &rows, evaluation, program, widths };
        let query = qymcad_words::Query::new(&self.search);
        let found = |text: &str| query.as_ref().is_none_or(|q| words.matches_given(q, text).is_some());
        let height = ui.available_height().clamp(ROWS_MIN_HEIGHT, ROWS_MAX_HEIGHT);
        let _scrolled = egui::ScrollArea::vertical().max_height(height).auto_shrink([false, true]).show(ui, |ui| {
            egui::Grid::new("params-grid").num_columns(4).spacing([8.0, 4.0]).striped(true).show(ui, |ui| {
                ui.strong(words.say_key(key!("pp-name")));
                ui.strong(words.say_key(key!("par-expression")));
                ui.strong(words.say_key(key!("par-value")));
                ui.label("");
                ui.end_row();
                for param in doc.params().iter() {
                    if !found(param.name.as_str()) {
                        continue;
                    }
                    self.row(ui, &table, RowOf::Param(param), &mut out);
                }
                // the row Add opened stands under the parameters and above the values named elsewhere, as released
                self.draft_row(ui, &table, &mut out);
                for row in rows.iter().filter(|row| !matches!(row.key, ValueKey::Param(_))) {
                    let path = path_words(&table.program.world.words, table.doc, &row.path);
                    if found(row.name.as_str()) || found(&path) {
                        self.row(ui, &table, RowOf::Named(row), &mut out);
                    }
                }
            });
        });
        for reason in &out.reasons {
            let _said = voice(ui, reason, NoticeSize::Small, &world.looks.palette, words);
        }
        ui.separator();
        // an empty row to fill: its name and its first value typed into it make the parameter, one step of undo
        if ui.button(glyph_words(ph::PLUS, &words.say_key(key!("win-add-param")))).clicked() {
            self.draft = Some(ParamDraft::default());
        }
        DialogOutcome::Open(out.asks)
    }
}

impl Parameters {
    /// ONE ROW: the name (a parameter's typed in place, a named value's with where it lives), the formula, the number
    /// or the words "no value" with the reason under the table, the delete.
    fn row(&mut self, ui: &mut egui::Ui, table: &Table<'_>, row: RowOf<'_>, out: &mut Answered) {
        let words = &table.program.world.words;
        let key = match row {
            RowOf::Param(param) => ValueKey::Param(param.id),
            RowOf::Named(named) => named.key.clone(),
        };
        let name = match row {
            RowOf::Param(param) => param.name.clone(),
            RowOf::Named(named) => named.name.clone(),
        };
        match row {
            RowOf::Param(param) => {
                if let Some(to) = self.name_field(ui, table, param) {
                    let rename = Rename { from: param.name.clone(), to };
                    out.asks.push(Ask::Operation(OpRequest::Value(ValueOp::RenameName(rename))));
                }
            }
            RowOf::Named(named) => {
                // A PATH IS A ROAD, NOT A CAPTION: a click leads to the sketch or the operation the value lives in, as
                // the released table led. Namesakes carry the warning colour: a bare name in a formula is ambiguous
                // for them.
                let namesakes = table.rows.iter().filter(|other| other.name == named.name).count() > 1;
                let _named = ui.horizontal(|ui| {
                    ui.strong(named.name.as_str());
                    let path =
                        egui::RichText::new(path_words(&table.program.world.words, table.doc, &named.path)).small();
                    let palette = &table.program.world.looks.palette;
                    let path =
                        if namesakes { path.color(tone_colour_in(Tone::Warning, palette, ui)) } else { path.weak() };
                    let hint = if namesakes { key!("par-driver-ambiguous") } else { key!("par-driver-goto") };
                    let road = ui
                        .add(egui::Label::new(path).sense(egui::Sense::click()))
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(words.say_key(hint));
                    if road.clicked()
                        && let Some(record) = qymcad_doc::value_record(&named.key)
                    {
                        out.asks.extend(super::faults::road_to(table.doc, record));
                    }
                });
            }
        }
        if let Some(input) = self.formula_field(ui, table, &key) {
            out.asks.push(Ask::Operation(OpRequest::Value(ValueOp::SetValue(SetValue { key: key.clone(), input }))));
        }
        match table.evaluation.number(&key) {
            Ok(number) => {
                let quantity =
                    table.rows.iter().find(|row| row.key == key).map_or(Quantity::Length, |row| row.quantity);
                ui.label(words.value(quantity, number));
            }
            Err(fault) => no_value(ui, table, &NoValue { name: name.as_str(), reason: Notice::of(&fault).phrase }, out),
        }
        let trash = match row {
            RowOf::Param(_) => key!("par-delete"),
            RowOf::Named(_) => key!("par-drop-driver"),
        };
        let request = match row {
            RowOf::Param(param) => ValueOp::RemoveParam(param.id),
            RowOf::Named(named) => ValueOp::UnnameValue(named.name.clone()),
        };
        if ui.button(ph::TRASH).on_hover_text(words.say_key(trash)).clicked() {
            out.asks.push(Ask::Operation(OpRequest::Value(request)));
        }
        ui.end_row();
    }

    /// THE ROW ADD OPENED, as the released table opened it: an empty name field, an empty formula field, the number of
    /// what is typed or why it has none, a delete that drops the row. The parameter is asked once both its name and its
    /// value are in, so adding, naming and valuing are one step of the history.
    fn draft_row(&mut self, ui: &mut egui::Ui, table: &Table<'_>, out: &mut Answered) {
        let Some(mut draft) = self.draft.take() else { return };
        let world = &table.program.world;
        let words = &world.words;
        let doc = table.doc;
        let stored = draft.name.as_ref().map_or_else(String::new, |name| name.as_str().to_owned());
        let judge_name = |text: &str| match Ident::new(text.trim()) {
            Ok(name) => match qymcad_doc::check_free_name(&doc, &name) {
                Ok(()) => Judged::Taken,
                Err(refusal) => Judged::of_refusal(&refusal),
            },
            Err(error) => Judged::refused(Notice::of(&error)),
        };
        let name_hint = Phrase::new(key!("par-name-hint"));
        let ctx = FieldContext {
            stored: &stored,
            judge: &judge_name,
            completion: Completion::Not,
            focus: Focus::Waits,
            width: table.widths.name,
            hint: &name_hint,
            quantity: Quantity::Count,
            words,
            palette: &world.looks.palette,
            said: qymcad_ui::SaidAt::UnderField,
        };
        let id = egui::Id::new(DRAFT_NAME);
        let state = self.fields.entry(id).or_insert_with(|| FieldState::new(id));
        let event = expr_field(ui, state, &ctx);
        state.follow(&event);
        // the field commits only a name its judge took: a free one
        let mut asked = match event {
            FieldEvent::Commit(text) => Ident::new(text.trim()).ok().and_then(|name| draft.named(name)),
            FieldEvent::None | FieldEvent::Typing(_) | FieldEvent::Cancel | FieldEvent::Escaped => None,
        };
        let quantity = qymcad_ops::param_spec().quantity;
        // what was typed into the value field, written back as every field writes an input
        let typed = draft
            .value
            .as_ref()
            .map(|input| qymcad_tool::FieldEntry::of_input(input, qymcad_tool::FieldOrigin::Typed).text)
            .unwrap_or_default();
        // the number of a text read against the revision's numbers, as every row's
        let number = |text: &str| -> Result<f64, Notice> {
            let input = qymcad_doc::ValueInput::of_text(text).map_err(|error| Notice::of(&error))?;
            input.number(table.evaluation).map_err(|error| Notice::of(&error))
        };
        let judge_value = |text: &str| match number(text) {
            Ok(value) => Judged::Number(value),
            Err(notice) => Judged::refused(notice),
        };
        let value_hint = Phrase::new(key!("f-number-or-expr"));
        let ctx = FieldContext {
            stored: &typed,
            judge: &judge_value,
            completion: Completion::Offered(Drivers { rows: table.rows, view: doc }),
            focus: Focus::Waits,
            width: table.widths.formula,
            hint: &value_hint,
            quantity,
            words,
            palette: &world.looks.palette,
            said: qymcad_ui::SaidAt::UnderField,
        };
        let id = egui::Id::new(DRAFT_VALUE);
        let state = self.fields.entry(id).or_insert_with(|| FieldState::new(id));
        let event = expr_field(ui, state, &ctx);
        state.follow(&event);
        // the number of what stands in the field: the text being typed, the text committed, else the value taken
        let shown = match &event {
            FieldEvent::Commit(text) => text.clone(),
            FieldEvent::None | FieldEvent::Typing(_) | FieldEvent::Cancel | FieldEvent::Escaped => {
                state.editing().map_or_else(|| typed.clone(), str::to_owned)
            }
        };
        if let FieldEvent::Commit(text) = &event
            && let Ok(input) = qymcad_doc::ValueInput::of_text(text)
            && !text.trim().is_empty()
        {
            asked = asked.or_else(|| draft.valued(input));
        }
        if shown.trim().is_empty() {
            ui.label("");
        } else {
            match number(&shown) {
                Ok(value) => {
                    ui.label(words.value(quantity, value));
                }
                // as every row: "no value" in the tone of an error, the reason under the table
                Err(reason) => {
                    let name = draft.name.as_ref().map_or("", |name| name.as_str());
                    no_value(ui, table, &NoValue { name, reason: reason.phrase }, out);
                }
            }
        }
        let dropped = ui.button(ph::TRASH).on_hover_text(words.say_key(key!("par-delete"))).clicked();
        ui.end_row();
        if let Some(new) = asked {
            out.asks.push(Ask::Operation(OpRequest::Value(ValueOp::AddParam(new))));
        } else if !dropped {
            self.draft = Some(draft);
            return;
        }
        // the row is gone: what was typed into it goes with it, so the next Add opens empty
        self.fields.remove(&egui::Id::new(DRAFT_NAME));
        self.fields.remove(&egui::Id::new(DRAFT_VALUE));
    }

    /// The name of a parameter, typed in place: a name a formula cannot read, or one another value holds, is refused
    /// with the reason under the field; the name committed when it is another.
    fn name_field(&mut self, ui: &mut egui::Ui, table: &Table<'_>, param: &ParamRec) -> Option<Ident> {
        let world = &table.program.world;
        let doc = table.doc;
        let stored = param.name.as_str().to_owned();
        let judge = |text: &str| match Ident::new(text.trim()) {
            Ok(to) if to == param.name => Judged::Taken,
            Ok(to) => match check_rename(&doc, &Rename { from: param.name.clone(), to }) {
                Ok(()) => Judged::Taken,
                Err(refusal) => Judged::of_refusal(&refusal),
            },
            Err(error) => Judged::refused(Notice::of(&error)),
        };
        let hint = Phrase::new(key!("par-name-hint"));
        let ctx = FieldContext {
            stored: &stored,
            judge: &judge,
            completion: Completion::Not,
            focus: Focus::Waits,
            width: table.widths.name,
            hint: &hint,
            quantity: Quantity::Count,
            words: &world.words,
            palette: &world.looks.palette,
            said: qymcad_ui::SaidAt::UnderField,
        };
        let id = egui::Id::new("param-name").with(param.id);
        let state = self.fields.entry(id).or_insert_with(|| FieldState::new(id));
        let event = expr_field(ui, state, &ctx);
        state.follow(&event);
        match event {
            FieldEvent::Commit(text) => Ident::new(text.trim()).ok().filter(|to| *to != param.name),
            FieldEvent::None | FieldEvent::Typing(_) | FieldEvent::Cancel | FieldEvent::Escaped => None,
        }
    }

    /// The formula of a value: offered the names it may read, judged by the document's own check of that value
    /// ([`qymcad_ui::stored_field`]).
    fn formula_field(
        &mut self,
        ui: &mut egui::Ui,
        table: &Table<'_>,
        key: &ValueKey,
    ) -> Option<qymcad_doc::ValueInput> {
        let world = &table.program.world;
        let values = DocValues { doc: table.doc, specs: table.specs };
        let value = StoredField {
            key,
            values: &values,
            completion: Completion::Offered(Drivers { rows: table.rows, view: table.doc }),
            width: table.widths.formula,
            words: &world.words,
            palette: &world.looks.palette,
        };
        let id = egui::Id::new("param-formula").with(format!("{key:?}"));
        let state = self.fields.entry(id).or_insert_with(|| FieldState::new(id));
        stored_field(ui, state, &value)
    }
}

/// A row with no number: its name and why.
struct NoValue<'a> {
    name: &'a str,
    reason: Phrase,
}

/// THE CELL OF A ROW WITH NO NUMBER, as the released table drew it: "no value" in the tone of an error, the reason on
/// hover and said under the table across its whole width, with the row's name.
fn no_value(ui: &mut egui::Ui, table: &Table<'_>, row: &NoValue<'_>, out: &mut Answered) {
    let words = &table.program.world.words;
    let none = Notice { tone: Tone::Error, phrase: Phrase::new(key!("par-no-value")) };
    let _none = voice(ui, &none, NoticeSize::Small, &table.program.world.looks.palette, words)
        .on_hover_text(words.say(&row.reason));
    let named = Phrase::new(key!("par-row-reason"))
        .with("name", Arg::Text(row.name.to_owned()))
        .with("reason", Arg::Phrase(Box::new(row.reason.clone())));
    out.reasons.push(Notice { tone: Tone::Error, phrase: named });
}

/// Where a named value lives, in words, outermost record first ([`qymcad_doc::path_phrase`]).
pub(crate) fn path_words(words: &qymcad_words::Words, doc: DocView<'_>, path: &qymcad_doc::DriverPath) -> String {
    qymcad_doc::path_phrase(doc, path).map(|place| words.say(&place)).unwrap_or_default()
}
