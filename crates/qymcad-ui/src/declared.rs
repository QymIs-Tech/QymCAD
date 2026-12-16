//! THE DECLARED PANELS AND CARDS OF A WORKBENCH, drawn from their rows ([`DeclaredPanel`], [`DeclaredCard`]) with the
//! widgets of this crate. A workbench holds no widget: it declares rows, and every row is drawn here the one way its
//! kind is drawn, and answers a [`DeclaredEvent`] the program routes - a row event back to the workbench
//! (`Workbench::ui_event`), a command to the one door of commands, a value edited as the document's one request for a
//! value ([`value_request`]), so a card cannot set a value the field of a tool would refuse.
//!
//! What the drawing keeps between frames - the state of each value field, which groups are folded - is a
//! [`DeclaredState`] the caller owns, never a record in the toolkit's memory.

use std::collections::BTreeMap;

use egui::{Button, Id, RichText, ScrollArea, Ui};
use egui_phosphor::regular as ph;
use qymcad_doc::{AnyId, ValueInput, ValueKey};
use qymcad_notice::Notice;
use qymcad_ops::{GiveName, OpRequest, ValueOp};
use qymcad_phrase::{DisplayName, Phrase, Tone, key};
use qymcad_scheme::Palette;
use qymcad_tool::{
    ButtonDoes, ButtonRow, ChoiceMade, CommandId, DeclaredCard, DeclaredPanel, Fold, ItemButton, ItemChosen,
    ItemDelete, ItemGlyph, ItemLit, ListCarried, ListCarry, ListPicked, ListRow, Lit, NameRow, NumberRow, Numbered,
    Renamed, RowCode, ToggleRow, Toggled, UiEvent, UiRow, ValueRow, value_request,
};
use qymcad_value::{Ident, Quantity};
use qymcad_words::Words;

use crate::carry::{CarryNews, Drops, LaidRow, RowCarry};
use crate::choice::{ChoiceList, Labelled, choice};
use crate::field::{Completion, FieldContext, FieldEvent, FieldState, Focus, Judged, expr_field};
use crate::frame::ToolIcons;
use crate::icon::{Shape, icon_widget, worded_button};
use crate::look::role_colour;
use crate::number::{NumberView, Step, number_field};
use crate::text_rows::{TypedText, buttons_row, code_row, columns_row, text_row};
use crate::voice::{NoticeSize, notice_job, say, tone_mark};

/// The width of the text box of a value row, in points: the width of a number of the settings window.
const VALUE_WIDTH: f32 = 90.0;
/// The size of the icon of a button or of an item of a list, in points: the height of a line of body text.
const ROW_ICON: f32 = 16.0;

/// What a declared row asks the program to do.
#[derive(Clone, Debug, PartialEq)]
pub enum DeclaredEvent {
    /// A row event, for the workbench that declared the row.
    Row(UiEvent),
    /// A command to run through the one door of commands.
    Command(CommandId),
    /// A value edited in a row: the document's one request for a value, boxed (a request is large beside the other
    /// events).
    Operation(Box<OpRequest>),
    /// The record an item of a list stands for, under the pointer: lit in the view.
    Hovered(AnyId),
    /// Something to tell the person: a carry of an item given up.
    Said(Notice),
}

/// What only the caller knows about the values of the rows: what the document holds and how a text is judged, by the
/// document's own check of the value.
pub trait DeclaredValues {
    /// The text of what the document holds for `key`.
    fn stored(&self, key: &ValueKey) -> String;
    /// The judgement of `text` for `key`.
    fn judge(&self, key: &ValueKey, text: &str) -> Judged;
    /// What the value measures.
    fn quantity(&self, key: &ValueKey) -> Quantity;
    /// The name the document gives the value of `key`, when it has one.
    fn name(&self, key: &ValueKey) -> Option<Ident>;
    /// The judgement of `text` typed as the name of the value of `key`: an empty text takes the name away, the name
    /// held stands; another is judged by the document's check of a name (taken, or no name).
    fn judge_name(&self, key: &ValueKey, text: &str) -> Judged;
}

/// What declared rows are drawn with.
#[derive(Clone, Copy)]
pub struct DeclaredLook<'a> {
    /// The words of the person's language.
    pub words: &'a Words,
    /// The colours of the scheme.
    pub palette: &'a Palette,
    /// The values of the value rows.
    pub values: &'a dyn DeclaredValues,
    /// The names offered while a name is typed into a value row.
    pub completion: Completion<'a>,
    /// The icons a button or an item of a list declares, as the icon themes resolved them.
    pub icons: &'a dyn ToolIcons,
    /// The record a glyph of the view under the pointer stands for: the item of a list that stands for it is drawn
    /// lit, as the released list of joints lit the row of the glyph the pointer was over.
    pub pointed: Option<AnyId>,
}

/// What the drawing of declared rows keeps between frames: the state of each value field and the fold of each group
/// a person opened or closed. Owned by the caller, one per panel or card.
#[derive(Clone, Debug, PartialEq)]
pub struct DeclaredState {
    /// What names the panel or card: its fields are told apart under it.
    pub(crate) id: Id,
    values: BTreeMap<ValueKey, FieldState>,
    folds: BTreeMap<RowCode, Fold>,
    /// The names being typed into name rows, by row.
    names: BTreeMap<RowCode, String>,
    /// The state of the field of each number row, by row.
    numbers: BTreeMap<RowCode, FieldState>,
    /// The carry of each list whose items are carried, by row.
    carries: BTreeMap<RowCode, RowCarry<RowCode>>,
    /// The texts being edited in text rows, by row.
    pub(crate) texts: BTreeMap<RowCode, TypedText>,
}

impl DeclaredState {
    /// The state of rows not drawn yet; `id` names the panel or card, its fields are told apart under it.
    #[must_use]
    pub fn new(id: Id) -> DeclaredState {
        DeclaredState {
            id,
            values: BTreeMap::new(),
            folds: BTreeMap::new(),
            names: BTreeMap::new(),
            numbers: BTreeMap::new(),
            carries: BTreeMap::new(),
            texts: BTreeMap::new(),
        }
    }

    /// The fold of group `group`, as a person left it; `None` while it stands as declared.
    #[must_use]
    pub fn fold(&self, group: &RowCode) -> Option<Fold> {
        self.folds.get(group).copied()
    }
}

/// Draws a declared panel into the container `ui` is bounded by; a list in it takes what height is left and scrolls.
pub fn declared_panel(
    ui: &mut Ui,
    panel: &DeclaredPanel,
    look: &DeclaredLook<'_>,
    state: &mut DeclaredState,
) -> Vec<DeclaredEvent> {
    rows(ui, &panel.rows, look, state)
}

/// Draws a declared card: its title, then its rows.
pub fn declared_card(
    ui: &mut Ui,
    card: &DeclaredCard,
    look: &DeclaredLook<'_>,
    state: &mut DeclaredState,
) -> Vec<DeclaredEvent> {
    ui.label(RichText::new(look.words.say(&card.title)).strong());
    ui.separator();
    rows(ui, &card.rows, look, state)
}

/// The rows, top to bottom.
pub(crate) fn rows(
    ui: &mut Ui,
    rows: &[UiRow],
    look: &DeclaredLook<'_>,
    state: &mut DeclaredState,
) -> Vec<DeclaredEvent> {
    let mut events = Vec::new();
    for row in rows {
        events.extend(one_row(ui, row, look, state));
    }
    events
}

/// One row, drawn by its kind.
fn one_row(ui: &mut Ui, row: &UiRow, look: &DeclaredLook<'_>, state: &mut DeclaredState) -> Vec<DeclaredEvent> {
    let words = look.words;
    match row {
        UiRow::Heading(phrase) => {
            ui.label(RichText::new(words.say(phrase)).strong());
            Vec::new()
        }
        UiRow::Say(notice) => {
            let _said = say(ui, notice, NoticeSize::Small, look.palette, words);
            Vec::new()
        }
        UiRow::Note(phrase) => {
            note(ui, phrase, words);
            Vec::new()
        }
        UiRow::Tinted(tinted) => {
            let colour = role_colour(look.palette, tinted.role);
            let shown = ui.label(RichText::new(words.say(&tinted.words)).color(colour).small());
            if let Some(hint) = &tinted.hint {
                let _hint = shown.on_hover_text(words.say(hint));
            }
            Vec::new()
        }
        UiRow::Line => {
            ui.separator();
            Vec::new()
        }
        UiRow::Readout(readout) => {
            let _row = ui.horizontal(|ui| {
                ui.label(words.say(&Phrase::of_key(readout.caption.clone())));
                ui.label(RichText::new(words.say(&readout.reads)).weak());
            });
            Vec::new()
        }
        UiRow::Value(value) => value_row(ui, value, look, state),
        UiRow::Choice(row) => {
            let items: Vec<Labelled<qymcad_tool::ChoiceKey>> = row
                .choices
                .iter()
                .map(|c| Labelled {
                    value: c.key.clone(),
                    label: DisplayName::Made(Phrase::of_key(c.word.clone())),
                    hint: None,
                })
                .collect();
            let id = state.id.with(("choice", row.id.as_str()));
            ui.horizontal(|ui| {
                ui.label(words.say(&Phrase::of_key(row.caption.clone())));
                choice(ui, &ChoiceList { id, current: &row.chosen, items: &items, words })
                    .map(|picked| {
                        DeclaredEvent::Row(UiEvent::ChoiceMade(ChoiceMade { row: row.id.clone(), choice: picked }))
                    })
                    .into_iter()
                    .collect()
            })
            .inner
        }
        UiRow::Toggle(row) => toggle_row(ui, row, words),
        UiRow::Button(row) => button_row(ui, row, look),
        UiRow::List(list) => list_row(ui, list, look, state),
        UiRow::Name(row) => name_row(ui, row, look, state),
        UiRow::Number(row) => number_row(ui, row, look, state),
        UiRow::Text(row) => text_row(ui, row, look, state),
        UiRow::Code(row) => {
            code_row(ui, row, state.id);
            Vec::new()
        }
        UiRow::Columns(row) => columns_row(ui, row, look, state),
        UiRow::Buttons(row) => buttons_row(ui, row, look),
        UiRow::Group(group) => {
            let fold = state.folds.get(&group.id).copied().unwrap_or(group.fold);
            let caret = match fold {
                Fold::Open => ph::CARET_DOWN,
                Fold::Folded => ph::CARET_RIGHT,
            };
            let title = format!("{caret} {}", words.say(&group.title));
            if ui.add(Button::new(RichText::new(title).strong()).frame(false)).clicked() {
                let flipped = match fold {
                    Fold::Open => Fold::Folded,
                    Fold::Folded => Fold::Open,
                };
                let _was = state.folds.insert(group.id.clone(), flipped);
            }
            match fold {
                Fold::Open => {
                    ui.indent(state.id.with(("group", group.id.as_str())), |ui| rows(ui, &group.rows, look, state))
                        .inner
                }
                Fold::Folded => Vec::new(),
            }
        }
    }
}

/// An on/off row: its box and words, what it says under the pointer; a click flips it.
fn toggle_row(ui: &mut Ui, row: &ToggleRow, words: &Words) -> Vec<DeclaredEvent> {
    let mut on = row.is == Lit::On;
    let toggle = ui.checkbox(&mut on, words.say(&Phrase::of_key(row.word.clone())));
    let toggle = match &row.hint {
        Some(hint) => toggle.on_hover_text(words.say(&Phrase::of_key(hint.clone()))),
        None => toggle,
    };
    if toggle.clicked() {
        vec![DeclaredEvent::Row(UiEvent::Toggled(Toggled { row: row.id.clone(), is: row.is.flipped() }))]
    } else {
        Vec::new()
    }
}

/// A button: its icon (a glyph of the font of icons or a theme's icon) and words, what it says under the pointer; a
/// press runs its command or sends its event.
pub(crate) fn button_row(ui: &mut Ui, row: &ButtonRow, look: &DeclaredLook<'_>) -> Vec<DeclaredEvent> {
    let words = look.words;
    let icon = row.icon.as_ref().and_then(|icon| look.icons.icon(icon));
    let button =
        worded_button(ui, icon, words.say(&Phrase::of_key(row.word.clone())), Shape { size: ROW_ICON, lit: Lit::Off });
    let button = match &row.hint {
        Some(hint) => button.on_hover_text(words.say(&Phrase::of_key(hint.clone()))),
        None => button,
    };
    if button.clicked() {
        vec![match &row.does {
            ButtonDoes::Command(command) => DeclaredEvent::Command(command.clone()),
            ButtonDoes::Event(code) => DeclaredEvent::Row(UiEvent::Button(code.clone())),
        }]
    } else {
        Vec::new()
    }
}

/// Words weak and small: a row of a note, the note after an item's words.
fn note(ui: &mut Ui, phrase: &Phrase, words: &Words) {
    ui.label(RichText::new(words.say(phrase)).weak().small());
}

/// A list: each item its mark, its icon and its words (said further under the pointer, a weak note and what it says of
/// its state after them), a click
/// on it the pick of the item, the pointer over it the record it stands for lit in the view; then the field of its
/// value, its own button and its delete - a cross or a trash, pressed the delete of the item
/// ([`UiEvent::ListDeleted`]); an item lit stands lit. It takes the height of its items, up to what its container has
/// left, and scrolls past it: a list under others in the place of the cards leaves room for what follows it. Each item
/// stands one row of a field high.
fn list_row(ui: &mut Ui, list: &ListRow, look: &DeclaredLook<'_>, state: &mut DeclaredState) -> Vec<DeclaredEvent> {
    let words = look.words;
    let mut events = Vec::new();
    let id = state.id.with(("list", list.id.as_str()));
    // only the items in sight are laid out, as the released list of a sketch laid them: every item of the 1 089
    // constraints of the sample of the report laid out took 0.68 s of each frame of the test build at rest, its words
    // said again for each
    let height = ui.spacing().interact_size.y;
    let _list = ScrollArea::vertical().id_salt(id).auto_shrink([false, true]).show_rows(
        ui,
        height,
        list.items.len(),
        |ui, in_sight| {
            let mut laid: Vec<LaidRow<RowCode>> = Vec::new();
            for item in list.items.get(in_sight).unwrap_or_default() {
                let icon = item.icon.as_ref().and_then(|icon| look.icons.icon(icon));
                let named = || ListPicked { row: list.id.clone(), item: item.id.clone() };
                let row = ui.horizontal(|ui| {
                    if let Some(mark) = &item.extras.mark {
                        let _mark = tone_mark(ui, mark, look.palette, words);
                    }
                    if let Some(icon) = icon {
                        let _shown = icon_widget(ui, icon, ROW_ICON);
                    }
                    let pointed = item.about.is_some() && item.about == look.pointed;
                    let text = words.say(&item.text);
                    let mut label = ui.selectable_label(item.lit == ItemLit::Lit || pointed, &text);
                    label = carry_item(label, Carried { list, item: &item.id, text: &text }, state);
                    if let Some(hint) = &item.extras.hint {
                        label = label.on_hover_text(words.say(hint));
                    }
                    if let Some(said) = &item.extras.note {
                        note(ui, said, words);
                    }
                    for said in &item.extras.said {
                        // one line high, as every item of the list is: cut to the room the panel shows right of it,
                        // the delete kept in it, never wrapped and never widening the panel (laid to the width the
                        // line offers, a fault of 90 characters pushed the panel's left edge 200 points into the view)
                        let job = notice_job(ui, &said.notice, NoticeSize::Small, look.palette, words);
                        let room = ui.clip_rect().right() - ui.cursor().left() - ui.spacing().interact_size.x;
                        let shown = ui
                            .scope(|ui| {
                                ui.set_max_width(room.max(0.0));
                                ui.add(egui::Label::new(job).truncate())
                            })
                            .inner;
                        // under the pointer what to do; the words in full where they were cut the toolkit shows itself
                        if let Some(hint) = &said.hint {
                            let _hint = shown.on_hover_text(words.say(hint));
                        }
                    }
                    if label.double_clicked() {
                        events.push(DeclaredEvent::Row(UiEvent::ListOpened(named())));
                    } else if label.clicked() {
                        events.push(DeclaredEvent::Row(UiEvent::ListPicked(named())));
                    }
                    if let Some(key) = &item.extras.value {
                        events.extend(value_field(ui, key, look, state));
                    }
                    if let Some(button) = &item.extras.button {
                        events.extend(item_button(ui, button, words, &named));
                    }
                    let deleted = match item.delete {
                        ItemDelete::Offered => {
                            let hint = words.say_key(key!("props-delete"));
                            ui.small_button(ph::X).on_hover_text(hint).clicked()
                        }
                        ItemDelete::Trash => {
                            let hint = words.say_key(key!("sk-delete"));
                            ui.small_button(ph::TRASH).on_hover_text(hint).clicked()
                        }
                        ItemDelete::Kept => false,
                    };
                    if deleted {
                        events.push(DeclaredEvent::Row(UiEvent::ListDeleted(named())));
                    }
                });
                laid.push(LaidRow { key: item.id.clone(), rect: row.response.rect });
                // the whole row under the pointer lights what it stands for, as the released list lit the constraint of
                // the row the pointer was over
                if ui.rect_contains_pointer(row.response.rect)
                    && let Some(about) = item.about
                {
                    events.push(DeclaredEvent::Hovered(about));
                }
            }
            if let Some(drops) = drops_of(list.carry)
                && let Some(carry) = state.carries.get_mut(&list.id)
            {
                events.extend(carried(list, carry.follow(ui, &laid, drops)));
            }
        },
    );
    events
}

/// An item of a list as its carry takes it: the list, the item, its words.
#[derive(Clone, Copy)]
struct Carried<'a> {
    list: &'a ListRow,
    item: &'a RowCode,
    text: &'a str,
}

/// The label of an item of a carried list, sensing drags too (a selectable label senses clicks only), taken by the
/// list's carry when its drag begins; the label as it was for a list whose items are not carried.
fn carry_item(label: egui::Response, item: Carried<'_>, state: &mut DeclaredState) -> egui::Response {
    if drops_of(item.list.carry).is_none() {
        return label;
    }
    let label = label.interact(egui::Sense::click_and_drag());
    state.carries.entry(item.list.id.clone()).or_default().take(&label, item.item.clone(), item.text);
    label
}

/// How a list takes a carried item; `None` for a list whose items are not carried.
fn drops_of(carry: ListCarry) -> Option<Drops> {
    match carry {
        ListCarry::Fixed => None,
        ListCarry::Between => Some(Drops::Between),
        ListCarry::BetweenAndInto => Some(Drops::BetweenAndInto),
    }
}

/// The event of what the carry of an item of `list` answered: the item let go on another, or the carry given up in
/// words. An item let go on itself moves nowhere.
fn carried(list: &ListRow, news: CarryNews<RowCode>) -> Option<DeclaredEvent> {
    match news {
        CarryNews::Landed(landed) if landed.taken != landed.aim.target => {
            Some(DeclaredEvent::Row(UiEvent::ListCarried(ListCarried {
                row: list.id.clone(),
                item: landed.taken,
                onto: landed.aim.target,
                zone: landed.aim.zone,
            })))
        }
        CarryNews::GivenUp => {
            Some(DeclaredEvent::Said(Notice { tone: Tone::Info, phrase: Phrase::new(key!("row-carry-given-up")) }))
        }
        CarryNews::Landed(_) | CarryNews::Nothing => None,
    }
}

/// The button of its own of an item: a press, or a menu of its entries, the entry picked closing it.
fn item_button(
    ui: &mut Ui,
    button: &ItemButton,
    words: &Words,
    named: &dyn Fn() -> ListPicked,
) -> Option<DeclaredEvent> {
    if button.menu.is_empty() {
        let pressed = ui.small_button(glyph_of(button.glyph)).on_hover_text(words.say(&button.hint)).clicked();
        return pressed.then(|| DeclaredEvent::Row(UiEvent::ListPressed(named())));
    }
    let mut chosen = None;
    let _menu = ui
        .menu_button(glyph_of(button.glyph), |ui| {
            for entry in &button.menu {
                let mut shown = ui.button(words.say(&entry.words));
                if let Some(hint) = &entry.hint {
                    shown = shown.on_hover_text(words.say(hint));
                }
                if shown.clicked() {
                    chosen = Some(entry.code.clone());
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text(words.say(&button.hint));
    chosen.map(|choice| DeclaredEvent::Row(UiEvent::ListChosen(ItemChosen { item: named(), choice })))
}

/// The glyph of the toolkit's font of icons drawn for `glyph`.
#[must_use]
pub fn glyph_of(glyph: ItemGlyph) -> &'static str {
    match glyph {
        ItemGlyph::Ruler => ph::RULER,
        ItemGlyph::Function => ph::FUNCTION,
        ItemGlyph::Link => ph::LINK,
        ItemGlyph::Pencil => ph::PENCIL_SIMPLE,
        ItemGlyph::Trash => ph::TRASH,
        ItemGlyph::Stop => ph::ARROWS_IN_LINE_HORIZONTAL,
        ItemGlyph::Lock => ph::LOCK,
        ItemGlyph::LockOpen => ph::LOCK_OPEN,
        ItemGlyph::Swap => ph::SWAP,
        ItemGlyph::Flip => ph::ARROWS_DOWN_UP,
        ItemGlyph::Polygon => ph::POLYGON,
        ItemGlyph::Cube => ph::CUBE,
        ItemGlyph::Move => ph::ARROWS_OUT_CARDINAL,
        ItemGlyph::Place => ph::ARROW_SQUARE_OUT,
        ItemGlyph::Turn => ph::ARROW_CLOCKWISE,
        ItemGlyph::Aim => ph::CROSSHAIR,
        ItemGlyph::Play => ph::PLAY,
        ItemGlyph::Pause => ph::PAUSE,
        ItemGlyph::ToStart => ph::ARROW_LINE_LEFT,
        ItemGlyph::ToEnd => ph::ARROW_LINE_RIGHT,
        ItemGlyph::StepBack => ph::SKIP_BACK,
        ItemGlyph::StepOn => ph::SKIP_FORWARD,
        ItemGlyph::Back => ph::REWIND,
        ItemGlyph::On => ph::FAST_FORWARD,
        ItemGlyph::Write => ph::FILE_ARROW_DOWN,
    }
}

/// A name row: its caption and the name typed in place, given at every key that changes it, as the released field of
/// a name gave it (`name_edit` -> `changed()`), when it is not empty and not the name held.
fn name_row(ui: &mut Ui, row: &NameRow, look: &DeclaredLook<'_>, state: &mut DeclaredState) -> Vec<DeclaredEvent> {
    let held = look.words.name(&row.name);
    let typed = state.names.entry(row.id.clone()).or_insert_with(|| held.clone());
    let field = ui
        .horizontal(|ui| {
            ui.label(look.words.say(&Phrase::of_key(row.caption.clone())));
            ui.add(egui::TextEdit::singleline(typed).desired_width(f32::INFINITY))
        })
        .inner;
    let given = TypedName { text: typed, shown: &held }.given();
    if !field.has_focus() {
        // the name held, while nobody types: a rename made elsewhere shows at once
        typed.clone_from(&held);
    }
    match given {
        Some(text) if field.changed() => {
            vec![DeclaredEvent::Row(UiEvent::Renamed(Renamed { row: row.id.clone(), text }))]
        }
        Some(_) | None => Vec::new(),
    }
}

/// A number row: its caption and the field of the number ([`number_field`]), given when it is another than it held.
fn number_row(ui: &mut Ui, row: &NumberRow, look: &DeclaredLook<'_>, state: &mut DeclaredState) -> Vec<DeclaredEvent> {
    let id = state.id.with(("number", &row.id));
    let field = state.numbers.entry(row.id.clone()).or_insert_with(|| FieldState::new(id));
    let given = ui
        .horizontal(|ui| {
            ui.label(look.words.say(&Phrase::of_key(row.caption.clone())));
            let view = NumberView {
                field: &*field,
                value: row.value,
                spec: row.spec,
                step: Step::None,
                width: VALUE_WIDTH,
                words: look.words,
                palette: look.palette,
            };
            number_field(ui, &view)
        })
        .inner;
    given
        .followed(field)
        .filter(|value| value.total_cmp(&row.value).is_ne())
        .map(|value| DeclaredEvent::Row(UiEvent::Numbered(Numbered { row: row.id.clone(), value })))
        .into_iter()
        .collect()
}

/// A value row: its caption and the field of the value.
fn value_row(ui: &mut Ui, row: &ValueRow, look: &DeclaredLook<'_>, state: &mut DeclaredState) -> Vec<DeclaredEvent> {
    ui.horizontal(|ui| {
        ui.label(look.words.say(&Phrase::of_key(row.caption.clone())));
        value_field(ui, &row.key, look, state)
    })
    .inner
}

/// The mark before the field of a number a formula may give: the same in every language, no word.
const FORMULA_MARK: &str = "\u{192}=";

/// The [`stored_field`] of a number, led by the mark of a formula on its line, as the released number of a card and
/// of a feature (`dim_expr_field_in`); the released table of parameters draws its formulas without it.
pub fn stored_number(ui: &mut Ui, field: &mut FieldState, value: &StoredField<'_>) -> Option<ValueInput> {
    ui.horizontal(|ui| {
        ui.label(RichText::new(FORMULA_MARK).weak());
        stored_field(ui, field, value)
    })
    .inner
}

/// The field of the value `key` of a row or of an item of a list ([`stored_field`]), a commit made the document's one
/// request for the value ([`value_request`]).
fn value_field(ui: &mut Ui, key: &ValueKey, look: &DeclaredLook<'_>, state: &mut DeclaredState) -> Vec<DeclaredEvent> {
    let id = state.id.with(("value", key));
    let field = state.values.entry(key.clone()).or_insert_with(|| FieldState::new(id));
    let value = StoredField {
        key,
        values: look.values,
        completion: look.completion,
        width: VALUE_WIDTH,
        words: look.words,
        palette: look.palette,
    };
    stored_number(ui, field, &value)
        .map(|input| DeclaredEvent::Operation(Box::new(value_request(key.clone(), input))))
        .into_iter()
        .collect()
}

/// What the field of a value the document stores is drawn with.
pub struct StoredField<'a> {
    /// The value.
    pub key: &'a ValueKey,
    /// The document's values: the text it holds, the judge of a text, what the value measures.
    pub values: &'a dyn DeclaredValues,
    /// The names offered while a name is typed.
    pub completion: Completion<'a>,
    /// The width of the field, points.
    pub width: f32,
    /// The words of the person's language.
    pub words: &'a Words,
    /// The colours of the scheme.
    pub palette: &'a Palette,
}

/// THE FIELD OF A VALUE THE DOCUMENT STORES - a declared row, a number of a card, a formula of the parameters: the
/// formula or number the document holds, judged by the document's own check while typed, names offered; on a commit of
/// a text other than the one stored, the input to set (a commit of the same text changes nothing and makes no step).
/// The field's state follows what was done.
pub fn stored_field(ui: &mut Ui, field: &mut FieldState, value: &StoredField<'_>) -> Option<ValueInput> {
    let stored = value.values.stored(value.key);
    let judge = |text: &str| value.values.judge(value.key, text);
    let hint = Phrase::new(key!("f-number-or-expr"));
    let context = FieldContext {
        stored: &stored,
        judge: &judge,
        completion: value.completion,
        focus: Focus::Waits,
        width: value.width,
        hint: &hint,
        quantity: value.values.quantity(value.key),
        words: value.words,
        palette: value.palette,
        said: crate::field::SaidAt::UnderField,
    };
    let event = expr_field(ui, field, &context);
    field.follow(&event);
    match event {
        FieldEvent::Commit(text) if text.trim() != stored.trim() => {
            ValueInput::of_shown_text(&text, value.values.quantity(value.key)).ok()
        }
        FieldEvent::Commit(_) | FieldEvent::None | FieldEvent::Typing(_) | FieldEvent::Cancel | FieldEvent::Escaped => {
            None
        }
    }
}

/// THE NAME OF A VALUE THE DOCUMENT STORES, typed by its field - a number of a card: the name held,
/// judged by the document's own check while typed (taken, or no name), the refusal said under the field; on a commit of
/// a text other than the name held, the request that gives the name, or that takes it away for an empty text (a commit
/// of the same text asks nothing), as the released driver name of a number of a card (`dim_expr_field_in`).
pub fn stored_name(ui: &mut Ui, field: &mut FieldState, value: &StoredField<'_>) -> Option<OpRequest> {
    let held = value.values.name(value.key);
    let stored = held.as_ref().map_or_else(String::new, |name| name.as_str().to_owned());
    let judge = |text: &str| value.values.judge_name(value.key, text);
    let hint = Phrase::new(key!("sk-name-placeholder"));
    let context = FieldContext {
        stored: &stored,
        judge: &judge,
        completion: Completion::Not,
        focus: Focus::Waits,
        width: value.width,
        hint: &hint,
        quantity: Quantity::Count,
        words: value.words,
        palette: value.palette,
        said: crate::field::SaidAt::UnderField,
    };
    let event = expr_field(ui, field, &context);
    field.follow(&event);
    let FieldEvent::Commit(text) = event else { return None };
    let text = text.trim();
    if text == stored {
        return None;
    }
    if text.is_empty() {
        return held.map(|name| OpRequest::Value(ValueOp::UnnameValue(name)));
    }
    let name = Ident::new(text).ok()?;
    Some(OpRequest::Value(ValueOp::NameValue(GiveName { key: value.key.clone(), name })))
}

/// A name typed in place of the name shown.
#[derive(Clone, Copy, Debug)]
pub struct TypedName<'a> {
    /// What was typed.
    pub text: &'a str,
    /// The name shown before.
    pub shown: &'a str,
}

impl TypedName<'_> {
    /// THE NAME THE TYPED TEXT GIVES: the text without the spaces around it, none when that is empty or the name shown
    /// - a name field of a card, a row of the tree and a declared name row ask a rename only then.
    #[must_use]
    pub fn given(&self) -> Option<String> {
        let name = self.text.trim();
        (!name.is_empty() && name != self.shown).then(|| name.to_owned())
    }
}
