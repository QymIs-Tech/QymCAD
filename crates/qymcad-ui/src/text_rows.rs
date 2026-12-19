//! THE ROWS OF A WINDOW THAT WORKS ON A TEXT, drawn: the text edited with its lines numbered and the line at fault
//! marked, words read line by line, the parts of a window beside each other, buttons on one line. The one job owned
//! here: these kinds of [`qymcad_tool::UiRow`] laid by the size their container has; the rows inside a part are drawn
//! by the one drawing of declared rows ([`crate::declared_panel`]).

use std::sync::Arc;

use egui::text::{LayoutJob, TextFormat};
use egui::{Align, FontId, Id, Label, RichText, ScrollArea, TextEdit, TextStyle, Ui, UiBuilder};
use qymcad_scheme::Role;
use qymcad_tool::{ButtonsRow, CodeRow, ColumnHeight, ColumnsRow, TextGiven, TextRow, UiEvent};

use crate::declared::{DeclaredEvent, DeclaredLook, DeclaredState, button_row, rows};
use crate::look::role_colour;

/// The height of a row of text, or of parts beside each other, in a container that ends nowhere (a panel that
/// scrolls), points: some twenty lines.
const ENDLESS_HEIGHT: f32 = 360.0;
/// How much of the colour of an error the line at fault is laid over with: the words on it stay read.
const FAULT_WASH: f32 = 0.35;

/// A text being edited in a text row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TypedText {
    /// What it is of.
    of: String,
    /// The text.
    text: String,
}

/// The height a row that takes what is left has in `ui`.
fn height_left(ui: &Ui) -> f32 {
    let left = ui.available_height();
    if left.is_finite() { left } else { ENDLESS_HEIGHT }
}

/// The digits the numbers of `lines` lines are written with.
fn digits_of(lines: usize) -> usize {
    lines.max(1).to_string().len()
}

/// The text `text` laid unwrapped in letters of `font`, the line `fault` (from 1) washed.
fn laid_text(text: &str, font: &FontId, colour: egui::Color32, fault: Option<Washed>) -> LayoutJob {
    let plain = TextFormat::simple(font.clone(), colour);
    let mut job = LayoutJob::default();
    for (at, line) in text.split_inclusive('\n').enumerate() {
        let mut format = plain.clone();
        if let Some(wash) = fault.filter(|wash| wash.line == at + 1) {
            format.background = wash.colour;
        }
        job.append(line, 0.0, format);
    }
    job
}

/// A line washed with a colour.
#[derive(Clone, Copy, Debug)]
struct Washed {
    /// The line, from 1.
    line: usize,
    /// The colour.
    colour: egui::Color32,
}

/// A text row: the text typed in place beside the numbers of its lines, given at every key that changes it. While
/// nobody types it shows the text held; another thing named by the row ([`TextRow::of`]) shows its own text at once,
/// with an undo of its own, as the toolkit keeps an undo by the field.
pub(crate) fn text_row(
    ui: &mut Ui,
    row: &TextRow,
    look: &DeclaredLook<'_>,
    state: &mut DeclaredState,
) -> Vec<DeclaredEvent> {
    let id = state.id.with(("text", row.id.as_str(), row.of.as_str()));
    let held = || TypedText { of: row.of.clone(), text: row.text.as_ref().to_owned() };
    let typed = state.texts.entry(row.id.clone()).or_insert_with(held);
    let typing = ui.memory(|memory| memory.has_focus(id));
    if typed.of != row.of || (!typing && typed.text != *row.text) {
        *typed = held();
    }
    let font = TextStyle::Monospace.resolve(ui.style());
    let colour = ui.visuals().text_color();
    let fault = row
        .fault
        .map(|line| Washed { line, colour: role_colour(look.palette, Role::Error).gamma_multiply(FAULT_WASH) });
    let mut layouter = |ui: &Ui, text: &dyn egui::TextBuffer, _width: f32| -> Arc<egui::Galley> {
        let job = laid_text(text.as_str(), &font, colour, fault);
        ui.ctx().fonts_mut(|fonts| fonts.layout_job(job))
    };
    let height = height_left(ui);
    let changed = egui::Frame::new()
        .fill(ui.visuals().text_edit_bg_color())
        .show(ui, |ui| {
            ScrollArea::both()
                .id_salt(id)
                .auto_shrink([false, false])
                .max_height(height)
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        let lines = typed.text.split('\n').count();
                        let digits = digits_of(lines);
                        let numbers: Vec<String> = (1..=lines).map(|line| format!("{line:>digits$}")).collect();
                        ui.add(Label::new(RichText::new(numbers.join("\n")).monospace().weak()).selectable(false));
                        let width = ui.clip_rect().right() - ui.cursor().left();
                        ui.add(
                            TextEdit::multiline(&mut typed.text)
                                .id(id)
                                .code_editor()
                                .frame(egui::Frame::NONE)
                                .margin(egui::Margin::ZERO)
                                .desired_width(width.max(0.0))
                                .layouter(&mut layouter),
                        )
                        .changed()
                    })
                    .inner
                })
                .inner
        })
        .inner;
    if changed {
        let text = typed.text.clone();
        vec![DeclaredEvent::Row(UiEvent::TextGiven(TextGiven { row: row.id.clone(), of: row.of.clone(), text }))]
    } else {
        Vec::new()
    }
}

/// Words read line by line beside the numbers of the lines. Only the lines in sight are laid out: the program of a
/// pocket runs to a hundred thousand of them.
pub(crate) fn code_row(ui: &mut Ui, row: &CodeRow, under: Id) {
    ui.scope(|ui| code_lines(ui, row, under));
}

/// The lines of a code row in a container of their own, whose spacing is theirs alone.
fn code_lines(ui: &mut Ui, row: &CodeRow, under: Id) {
    let height = height_left(ui);
    let line = ui.text_style_height(&TextStyle::Monospace);
    let digits = digits_of(row.lines.len());
    // each line stands a line of text high, as the lines of the text beside it do: the rows out of sight are counted
    // by that height
    ui.spacing_mut().interact_size.y = line;
    ui.spacing_mut().item_spacing.y = 0.0;
    ScrollArea::both()
        .id_salt(under.with(("code", row.id.as_str())))
        .auto_shrink([false, false])
        .max_height(height)
        .show_rows(ui, line, row.lines.len(), |ui, in_sight| {
            let first = in_sight.start;
            for (at, words) in row.lines.get(in_sight).unwrap_or_default().iter().enumerate() {
                ui.horizontal(|ui| {
                    let number = format!("{:>digits$}", first + at + 1);
                    ui.add(Label::new(RichText::new(number).monospace().weak()).selectable(false));
                    ui.add(Label::new(RichText::new(words).monospace()).extend());
                });
            }
        });
}

/// Parts beside each other, each of its share of the width and as high as what is left, each clipped to its own room:
/// what one holds never widens it, so the window keeps the size it was dragged to. A part of [`ColumnHeight::Scrolled`]
/// scrolls where its rows stand taller than it.
pub(crate) fn columns_row(
    ui: &mut Ui,
    row: &ColumnsRow,
    look: &DeclaredLook<'_>,
    state: &mut DeclaredState,
) -> Vec<DeclaredEvent> {
    let gap = ui.spacing().item_spacing.x * 2.0;
    let gaps = (1..row.columns.len()).fold(0.0, |sum, _| sum + gap);
    let shares: f32 = row.columns.iter().map(|column| f32::from(column.share.get())).sum();
    let size = egui::vec2(ui.available_width(), height_left(ui));
    let (_id, room) = ui.allocate_space(size);
    let mut left = room.left();
    let mut events = Vec::new();
    for (at, column) in row.columns.iter().enumerate() {
        let width = (room.width() - gaps).max(0.0) * f32::from(column.share.get()) / shares.max(1.0);
        let part = egui::Rect::from_min_size(egui::pos2(left, room.top()), egui::vec2(width, room.height()));
        let builder = UiBuilder::new()
            .id_salt(state.id.with(("column", row.id.as_str(), at)))
            .max_rect(part)
            .layout(egui::Layout::top_down(Align::Min));
        let mut inside = ui.new_child(builder);
        inside.shrink_clip_rect(part);
        events.extend(match column.height {
            ColumnHeight::Held => rows(&mut inside, &column.rows, look, state),
            ColumnHeight::Scrolled => {
                let salt = state.id.with(("column-scroll", row.id.as_str(), at));
                let area = ScrollArea::vertical().id_salt(salt).auto_shrink([false, false]);
                area.show(&mut inside, |ui| rows(ui, &column.rows, look, state)).inner
            }
        });
        left += width + gap;
    }
    events
}

/// Buttons on one line, wrapped where the width ends.
pub(crate) fn buttons_row(ui: &mut Ui, row: &ButtonsRow, look: &DeclaredLook<'_>) -> Vec<DeclaredEvent> {
    ui.horizontal_wrapped(|ui| row.buttons.iter().flat_map(|button| button_row(ui, button, look)).collect()).inner
}
