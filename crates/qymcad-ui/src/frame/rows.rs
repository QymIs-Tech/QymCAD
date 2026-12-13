//! THE ROWS OF A BOX, laid out as the tool's layout says ([`BoxLayout`]): the fields no row names first, a row each
//! under its own caption; then the sections, each under its title - a button with a caret that folds it, or that
//! switches what it holds on (the second direction of a pattern) - and their rows; then the options of the foot under a
//! line. Every row stands in one grid of the box, so its columns line up down all of it: the caption, the value - one
//! field, or several each after its short tag (X, Y, Z), with the options of the row - the unit, and for a value that
//! can be named "Driver" and its name. A row of several values each with a name of its own is its caption on a line of
//! its own and each value a line under it, its tag for a caption: on one line the names stood in a heap at its far end
//! and which was whose could not be told.
//!
//! A value the tool can make a reference ("ref.") shows, while it is one, its value in brackets in the place of its
//! field, weak: nothing is typed into a reference.

use egui::{Button, RichText, Ui};
use egui_phosphor::regular as ph;
use qymcad_phrase::{Phrase, key};
use qymcad_tool::{
    BoxCell, BoxField, BoxLayout, BoxOption, BoxRow, FieldSpec, FieldValue, Fold, FoldIs, Lit, ModeGroup, ModeIs,
    Opens, PerItemField, SwitchIs, Tag, ToolEvent, ToolView, section_open,
};

use super::ToolFrameState;
use super::bar::{Among, GroupCaption, OptionLook, draw_option, option_shown};
use super::boxed::{BoxLook, FIELD_WIDTH, Items, item_rows, name_refused, name_row, one_field, quantity_of};

/// The gap between the rows of a box, points: the toolkit's own 3, as the released box laid its rows.
const ROW_GAP: f32 = 3.0;
/// The room between the columns of a row and between the rows, points.
const GAP: f32 = 6.0;
/// The narrowest the options of the foot wrap at; wider rows give them their own width. A sentence of a readout stood
/// as one line of 632 points, and the box laid by the rule for its first size came to stand over what it sizes.
const FOOT_WIDTH: f32 = 200.0;

/// What the rows of a box are drawn from.
struct Laying<'a, 'v> {
    view: &'a ToolView<'v>,
    shown: &'a [&'a FieldSpec],
    look: &'a BoxLook<'a>,
    /// Whether the grid holds the columns of a name.
    named: bool,
    /// Which box.
    whole: Whole,
    /// The columns as wide as the frame before measured them, which this frame lines its rows up by.
    was: Columns,
    /// The columns as this frame measures them.
    now: std::cell::Cell<Columns>,
}

/// THE WIDTHS OF THE COLUMNS OF A BOX, points: the caption, as wide as the widest caption; the value, as wide as the
/// widest value of a row with a driver. A row with no driver (X, Y and Z of a shift, a row of choices) runs as long as
/// it is and pushes no driver to its far end, as the released box laid them (`layout.rs`: "the name column is lined up
/// by the rows that have one"). Measured as each row is laid, kept for the next frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Columns {
    caption: f32,
    value: f32,
}

impl Laying<'_, '_> {
    /// Where the value of a row starts, from the left of the box.
    fn value_at(&self) -> f32 {
        self.was.caption + GAP
    }

    /// Takes the width of a caption laid.
    fn caption_laid(&self, width: f32) {
        let now = self.now.get();
        self.now.set(Columns { caption: now.caption.max(width), ..now });
    }

    /// Takes the width of the value of a row with a driver.
    fn value_laid(&self, width: f32) {
        let now = self.now.get();
        self.now.set(Columns { value: now.value.max(width), ..now });
    }

    /// The field `key`, when it is one of the fields this box shows now.
    fn shown(&self, key: &qymcad_tool::FieldKey) -> Option<&FieldSpec> {
        self.shown.iter().copied().find(|field| field.key == *key)
    }

    /// Whether `row` has anything to show in this box now: a field this box shows; in the box of the tool, an option
    /// shown by its condition.
    fn row_shows(&self, row: &BoxRow) -> bool {
        row.cells.iter().any(|cell| match cell {
            BoxCell::Field(field) => self.shown(&field.key).is_some(),
            BoxCell::Option(option) => self.whole == Whole::Tool && option_shown(self.view, option),
            // a lead stands before the fields it leads, never alone
            BoxCell::Lead(_) => false,
        })
    }

    fn options(&self) -> OptionLook<'_> {
        OptionLook {
            words: self.look.words,
            palette: self.look.palette,
            tips: self.look.tips,
            caption: GroupCaption::Said,
            among: Among::Box,
        }
    }
}

/// What a box lays: the fields it shows, the layout they are laid out by (an empty layout lays each a row of its own),
/// and which box it is.
pub(super) struct BoxRows<'a> {
    pub(super) shown: &'a [&'a FieldSpec],
    pub(super) layout: &'a BoxLayout,
    pub(super) whole: Whole,
}

/// Which box the rows are laid in: the rows that hold only options, the sections opened by a switch with nothing shown
/// yet and the foot stand in the box of the tool; a box at a place of the geometry lays only the rows of its own
/// fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Whole {
    /// The box of the tool, with its ends.
    Tool,
    /// A box at a place of the geometry.
    Place,
}

/// THE ROWS OF THE BOX: the fields, the options the layout places, the foot.
pub(super) fn fields(
    ui: &mut Ui,
    view: &ToolView<'_>,
    rows: &BoxRows<'_>,
    look: &BoxLook<'_>,
    state: &mut ToolFrameState,
) -> Vec<ToolEvent> {
    let BoxRows { shown, layout, whole } = *rows;
    let mut events = Vec::new();
    let named = shown.iter().any(|field| field.naming.has_row());
    let kept = state.id.with(("columns", shown.first().map_or("", |f| f.key.as_str())));
    let was = Columns {
        caption: super::kept::kept(ui, kept.with("caption")).unwrap_or_default(),
        value: super::kept::kept(ui, kept.with("value")).unwrap_or_default(),
    };
    let laying = Laying { view, shown, look, named, whole, was, now: std::cell::Cell::new(Columns::default()) };
    let _rows = ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = ROW_GAP;
        for field in shown.iter().copied().filter(|field| !layout.names(&field.key)) {
            let row = BoxRow {
                caption: None,
                cells: vec![BoxCell::Field(BoxField { key: field.key.clone(), tag: None, reference: None })],
            };
            events.extend(row_line(ui, &laying, &row, state));
        }
        for (at, section) in layout.sections.iter().enumerate() {
            let rows: Vec<&BoxRow> = section.rows.iter().filter(|row| laying.row_shows(row)).collect();
            // a section that switches its fields on stands, folded, with none of them shown - in the box of the tool,
            // while its switch is offered (the third direction of a pattern once the second is on)
            let offered = match &section.opens {
                Opens::BySwitch(key) => whole == Whole::Tool && option_shown(view, &BoxOption::Switch(key.clone())),
                Opens::Open | Opens::Folded => false,
            };
            if rows.is_empty() && !offered {
                continue;
            }
            let at = qymcad_value::count32(at);
            if let Some(title) = &section.title {
                let open = section_open(view.spec, view.state, at);
                events.extend(title_line(ui, &laying, &SectionLine { at, opens: &section.opens, open, title }));
                if !open {
                    continue;
                }
            }
            for row in rows {
                events.extend(row_lines(ui, &laying, row, state));
            }
        }
    });
    // the widths measured this frame line the rows up in the next
    let now = laying.now.get();
    super::kept::keep(ui, kept.with("caption"), now.caption, super::kept::Keep::Moved);
    super::kept::keep(ui, kept.with("value"), now.value, super::kept::Keep::Moved);
    let foot: Vec<&BoxOption> =
        layout.foot.iter().filter(|option| whole == Whole::Tool && option_shown(view, option)).collect();
    if !foot.is_empty() {
        ui.separator();
        let wide = ui.min_rect().width().max(FOOT_WIDTH);
        let _foot = ui.horizontal_wrapped(|ui| {
            ui.set_max_width(wide);
            // a line between the buttons of the foot, as the released box parted them
            for (at, option) in foot.into_iter().enumerate() {
                if at > 0 {
                    let _line = ui.separator();
                }
                events.extend(draw_option(ui, view, option, &laying.options()));
            }
        });
    }
    events
}

/// The title line of a section.
struct SectionLine<'a> {
    at: u32,
    opens: &'a Opens,
    open: bool,
    title: &'a qymcad_tool::SectionTitle,
}

/// THE TITLE OF A SECTION: a button with a caret, down while it is open; pressed, it folds or opens the section, or
/// switches the tool's switch a section opened by a switch stands for.
fn title_line(ui: &mut Ui, laying: &Laying<'_, '_>, line: &SectionLine<'_>) -> Vec<ToolEvent> {
    let mark = if line.open { ph::CARET_DOWN } else { ph::CARET_RIGHT };
    let words = laying.look.words.say(&line.title.phrase(&laying.view.derived.names));
    let pressed = ui.add(Button::new(RichText::new(crate::glyph_words(mark, &words)).strong()).frame(false)).clicked();
    if !pressed {
        return Vec::new();
    }
    vec![match line.opens {
        Opens::BySwitch(key) => ToolEvent::Switched(SwitchIs { key: key.clone(), is: laying.view.lit(key).flipped() }),
        Opens::Open | Opens::Folded => {
            let fold = if line.open { Fold::Folded } else { Fold::Open };
            ToolEvent::Folded(FoldIs { section: line.at, fold })
        }
    }]
}

/// THE LINES OF A ROW: the row itself, or, where it holds several values each with a name of its own, its caption on a
/// line of its own and each value on a line under it, its tag for a caption.
fn row_lines(ui: &mut Ui, laying: &Laying<'_, '_>, row: &BoxRow, state: &mut ToolFrameState) -> Vec<ToolEvent> {
    let named = row
        .cells
        .iter()
        .filter(|cell| {
            matches!(cell, BoxCell::Field(field)
                if laying.shown(&field.key).is_some_and(|spec| spec.naming.has_row()))
        })
        .count();
    if named < 2 {
        return row_line(ui, laying, row, state);
    }
    if let Some(caption) = &row.caption {
        ui.label(RichText::new(laying.look.words.say(&Phrase::of_key(caption.clone()))).weak());
    }
    let mut events = Vec::new();
    for cell in &row.cells {
        let line = match cell {
            BoxCell::Field(field) => {
                BoxRow { caption: None, cells: vec![BoxCell::Field(BoxField { tag: None, ..field.clone() })] }
            }
            BoxCell::Option(option) => BoxRow { caption: None, cells: vec![BoxCell::Option(option.clone())] },
            BoxCell::Lead(mode) => BoxRow { caption: None, cells: vec![BoxCell::Lead(mode.clone())] },
        };
        let tag = match cell {
            BoxCell::Field(field) => field.tag.as_ref(),
            BoxCell::Option(_) | BoxCell::Lead(_) => None,
        };
        events.extend(one_line(ui, laying, &Line { row: &line, caption: Caption::Tag(tag) }, state));
    }
    events
}

/// One row on one line, under its own caption.
fn row_line(ui: &mut Ui, laying: &Laying<'_, '_>, row: &BoxRow, state: &mut ToolFrameState) -> Vec<ToolEvent> {
    one_line(ui, laying, &Line { row, caption: Caption::Row }, state)
}

/// What a line of the grid is captioned by.
enum Caption<'a> {
    /// The caption of the row, or of its first field shown.
    Row,
    /// The tag of a value of a row of several (none: nothing).
    Tag(Option<&'a Tag>),
}

/// A line of the grid.
struct Line<'a> {
    row: &'a BoxRow,
    caption: Caption<'a>,
}

/// ONE LINE OF THE BOX: the caption, the value - each field after its tag, each option of the row - the unit of its
/// last field, and the driver and name of its one named value; each column started where the columns of the frame
/// before end, so the lines stand lined up down the box ([`Columns`]).
fn one_line(ui: &mut Ui, laying: &Laying<'_, '_>, line: &Line<'_>, state: &mut ToolFrameState) -> Vec<ToolEvent> {
    let fields: Vec<Placed<'_>> = line
        .row
        .cells
        .iter()
        .filter_map(|cell| match cell {
            BoxCell::Field(placed) => laying.shown(&placed.key).map(|spec| Placed { placed, spec }),
            BoxCell::Option(_) | BoxCell::Lead(_) => None,
        })
        .collect();
    let named = fields.iter().find(|field| field.spec.naming.has_row()).filter(|_| laying.named);
    let mut events = Vec::new();
    let _line = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let left = ui.cursor().left();
        let caption = piece(ui, |ui| events.extend(caption_cell(ui, laying, line, &fields)));
        laying.caption_laid(caption);
        up_to(ui, left + laying.value_at());
        let value = piece(ui, |ui| events.extend(value_cell(ui, laying, &Cells { line, fields: &fields }, state)));
        // the driver and its name in a column of their own, apart from the value by twice the gap, as released
        if let Some(Placed { placed, spec }) = named {
            laying.value_laid(value);
            up_to(ui, left + laying.value_at() + laying.was.value + GAP * 2.0);
            let _driver = piece(ui, |ui| {
                let _word = ui
                    .label(laying.look.words.say_key(key!("sk-driver-label")))
                    .on_hover_text(laying.look.words.say_key(key!("sk-driver-name-hint")));
                events.extend(name_row(ui, laying.view, spec, laying.look, state));
                events.extend(reference_switch(ui, laying.view, placed, laying.look));
            });
        } else {
            let _references = piece(ui, |ui| {
                for field in &fields {
                    events.extend(reference_switch(ui, laying.view, field.placed, laying.look));
                }
            });
        }
    });
    said_under_the_row(ui, laying, &fields, state);
    for field in &fields {
        if let FieldValue::PerItem(PerItemField { slot, value: _, grouping }) = &field.spec.value {
            let items = Items { field: field.spec, slot, value_at: laying.value_at() };
            events.extend(match grouping {
                qymcad_tool::Grouping::Each => item_rows(ui, laying.view, &items, laying.look, state),
                qymcad_tool::Grouping::BySet => super::boxed::set_rows(ui, laying.view, &items, laying.look, state),
            });
        }
    }
    events
}

/// The cursor of a line carried on to `x`, where it stands short of it.
pub(super) fn up_to(ui: &mut Ui, x: f32) {
    let short = x - ui.cursor().left();
    if short > 0.0 {
        ui.add_space(short);
    }
}

/// WHAT `draw` LAYS IN A LINE, its pieces `GAP` apart; answers how wide it came out. The line lays its columns with no
/// room of its own between them, so a column starts where the line says, to the point.
fn piece(ui: &mut Ui, draw: impl FnOnce(&mut Ui)) -> f32 {
    let from = ui.cursor().left();
    let _piece = ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        draw(ui);
    });
    ui.cursor().left() - from
}

/// The caption of a line: the lead of the row (the choice in force on a button), or its words.
fn caption_cell(ui: &mut Ui, laying: &Laying<'_, '_>, line: &Line<'_>, fields: &[Placed<'_>]) -> Vec<ToolEvent> {
    let look = laying.look;
    let lead = line.row.cells.iter().find_map(|cell| match cell {
        BoxCell::Lead(mode) => laying.view.spec.mode(mode).filter(|group| group.shown.holds(laying.view.state)),
        BoxCell::Field(_) | BoxCell::Option(_) => None,
    });
    if let Some(group) = lead {
        return lead_button(ui, laying.view, group, look);
    }
    let caption = match &line.caption {
        Caption::Row => line
            .row
            .caption
            .as_ref()
            .map(|caption| Phrase::of_key(caption.clone()))
            .or_else(|| fields.first().map(|field| laying.view.derived.field_words(field.spec)))
            .map(|caption| look.words.say(&caption)),
        Caption::Tag(tag) => tag.map(|tag| tag_words(tag, look)),
    };
    let _caption = ui.label(tinted(laying, fields, RichText::new(caption.unwrap_or_default())));
    Vec::new()
}

/// The words of a caption, in the colour of the axis of its field where a handle of the gizmo drives it along or about
/// one, as its arrow or ring is drawn ([`qymcad_tool::ToolSpec::axis_of_field`]).
fn tinted(laying: &Laying<'_, '_>, fields: &[Placed<'_>], words: RichText) -> RichText {
    let axis = fields.first().and_then(|field| laying.view.spec.axis_of_field(&field.spec.key));
    match axis {
        Some(axis) => {
            let rgb = qymcad_raster::role_colour(qymcad_raster::OverlayRole::of_axis(axis), laying.look.palette);
            words.color(crate::look::colour(rgb))
        }
        None => words,
    }
}

/// A line of the box and the fields of it this box shows.
struct Cells<'a> {
    line: &'a Line<'a>,
    fields: &'a [Placed<'a>],
}

/// The value of a line: each field after its tag, a reference in brackets in its place, each option of the row, and the
/// unit right after the last field, before what follows it (a lock, a switch), as released (`layout.rs`): "Angle [0] °
/// [lock]", not the lock between the number and its unit.
fn value_cell(ui: &mut Ui, laying: &Laying<'_, '_>, cells: &Cells<'_>, state: &mut ToolFrameState) -> Vec<ToolEvent> {
    let look = laying.look;
    let Cells { line, fields } = *cells;
    let several = fields.len() > 1;
    let unit = fields.last().map(|field| look.words.unit(quantity_of(field.spec, laying.view, look.doc)));
    let last_field = line
        .row
        .cells
        .iter()
        .rposition(|cell| matches!(cell, BoxCell::Field(placed) if laying.shown(&placed.key).is_some()));
    let mut events = Vec::new();
    for (at, cell) in line.row.cells.iter().enumerate() {
        match cell {
            BoxCell::Field(placed) => {
                let Some(spec) = laying.shown(&placed.key) else { continue };
                if several && let Some(tag) = &placed.tag {
                    let _tag = ui.label(RichText::new(tag_words(tag, look)).weak());
                }
                if is_reference(laying.view, placed) {
                    let held = laying.view.state.entry(&spec.key).map_or("", |entry| entry.text.as_str());
                    let shown = RichText::new(format!("({held})")).weak();
                    let _reference =
                        ui.add_sized(egui::vec2(FIELD_WIDTH, ui.spacing().interact_size.y), egui::Label::new(shown));
                } else {
                    // a field the tool does not use as it stands is greyed, its number kept
                    let active = !laying.view.derived.inactive.contains(&spec.key);
                    events.extend(ui.add_enabled_ui(active, |ui| one_field(ui, laying.view, spec, look, state)).inner);
                }
            }
            BoxCell::Option(option) => {
                let look = OptionLook { caption: GroupCaption::Dropped, ..laying.options() };
                events.extend(draw_option(ui, laying.view, option, &look));
            }
            BoxCell::Lead(_) => {}
        }
        if Some(at) == last_field
            && let Some(unit) = unit.as_ref().filter(|unit| !unit.trim().is_empty())
        {
            let _unit = ui.label(RichText::new(unit).weak());
        }
    }
    events
}

/// A VALUE OR A NAME REFUSED says why on a line of its own under the row, from the value's column on and past the
/// columns after it, as the released box did: in the column of the field the words wrapped a word a line.
fn said_under_the_row(ui: &mut Ui, laying: &Laying<'_, '_>, fields: &[Placed<'_>], state: &ToolFrameState) {
    let look = laying.look;
    // the results of formulas first, small and weak, in the value's column: the row stays one line high
    let results: Vec<String> = fields
        .iter()
        .filter_map(|field| {
            let id = state.field_id(&field.spec.key).with(super::boxed::SAID).with(crate::field::COMES_TO);
            ui.data_mut(|data| {
                let kept = data.get_temp::<crate::field::ComesTo>(id);
                data.remove::<crate::field::ComesTo>(id);
                kept
            })
        })
        .map(|kept| kept.said)
        .collect();
    for said in results {
        let _line = ui.horizontal(|ui| {
            ui.add_space(laying.value_at());
            let _said = ui.label(RichText::new(said).small().weak());
        });
    }
    let values = fields.iter().filter_map(|field| {
        let id = state.field_id(&field.spec.key).with(super::boxed::SAID);
        ui.data_mut(|data| {
            let kept = data.get_temp::<crate::field::Refused>(id);
            data.remove::<crate::field::Refused>(id);
            kept
        })
    });
    let names = fields
        .iter()
        .find(|field| field.spec.naming.has_row())
        .filter(|_| laying.named)
        .and_then(|field| name_refused(laying.view, field.spec));
    let refused: Vec<crate::field::Refused> = values.chain(names).collect();
    // the right edge of what the box has laid so far: the words wrap within it
    let right = ui.min_rect().right();
    for refused in &refused {
        let _line = ui.horizontal(|ui| {
            ui.add_space(laying.value_at());
            let room = right - ui.cursor().min.x;
            let said = crate::voice::say_beyond(ui, &refused.notice, crate::voice::NoticeSize::Small, look, room);
            if let Some(hint) = &refused.hint {
                let _hint = said.on_hover_text(look.words.say(hint));
            }
        });
    }
}

/// THE LEAD OF A ROW: the word of the choice in force on a button in the place of the caption, its hint under the
/// pointer; pressed, the next choice is taken (the last one gives way to the first), as the released box switched a
/// round size between "\u{d8}" and "R" by its sign.
fn lead_button(ui: &mut Ui, view: &ToolView<'_>, group: &ModeGroup, look: &BoxLook<'_>) -> Vec<ToolEvent> {
    let current = view.chosen(group);
    let choices = view.derived.choices_of(group);
    let at = choices.iter().position(|choice| choice.key == *current).unwrap_or(0);
    let Some(standing) = choices.get(at) else { return Vec::new() };
    let shown = view.derived.choice_words(&group.key, standing);
    let mut pressed = ui.button(look.words.say(&shown.word));
    if let Some(hint) = &shown.hint {
        pressed = pressed.on_hover_text(look.words.say(hint));
    }
    let next = choices.get(at + 1).or_else(|| choices.first());
    match next {
        Some(next) if pressed.clicked() && next.key != standing.key => {
            vec![ToolEvent::Chose(ModeIs { group: group.key.clone(), choice: next.key.clone() })]
        }
        Some(_) | None => Vec::new(),
    }
}

/// A field of a row and its spec.
struct Placed<'a> {
    placed: &'a BoxField,
    spec: &'a FieldSpec,
}

/// The words of a tag.
fn tag_words(tag: &Tag, look: &BoxLook<'_>) -> String {
    match tag {
        Tag::Word(word) => look.words.say(&Phrase::of_key(word.clone())),
        Tag::Number(number) => number.to_string(),
    }
}

/// Whether the value of `placed` stands as a reference now: its switch is on.
fn is_reference(view: &ToolView<'_>, placed: &BoxField) -> bool {
    placed.stands_as_reference(qymcad_tool::Standing { spec: view.spec, state: view.state, derived: view.derived })
}

/// THE "REF." SWITCH of a value that can be a reference, its meaning under the pointer.
fn reference_switch(ui: &mut Ui, view: &ToolView<'_>, placed: &BoxField, look: &BoxLook<'_>) -> Vec<ToolEvent> {
    let Some(switch) = &placed.reference else { return Vec::new() };
    if !option_shown(view, &BoxOption::Switch(switch.clone())) {
        return Vec::new();
    }
    let lit = view.lit(switch);
    let mut on = lit == Lit::On;
    let pressed = ui
        .checkbox(&mut on, look.words.say_key(key!("sk-ref-short")))
        .on_hover_text(look.words.say_key(key!("sk-driven-hint")))
        .clicked();
    if pressed { vec![ToolEvent::Switched(SwitchIs { key: switch.clone(), is: lit.flipped() })] } else { Vec::new() }
}
