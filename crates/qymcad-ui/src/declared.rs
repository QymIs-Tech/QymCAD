//! THE DECLARED PANELS AND CARDS OF A WORKBENCH, drawn from their rows ([`DeclaredPanel`], [`DeclaredCard`]) with the
//! widgets of this crate. A workbench holds no widget: it declares rows, and every row is drawn here the one way its
//! kind is drawn, and answers a [`DeclaredEvent`] the program routes - a row event back to the workbench
//! (`Workbench::ui_event`), a command to the one door of commands, a value edited as the document's one request for a
//! value ([`value_request`]), so a card cannot set a value the field of a tool would refuse.
//!
//! What the drawing keeps between frames - the state of each value field, which groups are folded - is a
//! [`DeclaredState`] the caller owns, never a record in the toolkit's memory.

use std::collections::BTreeMap;

use egui::{Button, Id, RichText, Ui};
use egui_phosphor::regular as ph;
use qymcad_doc::{AnyId, BodyRef, LaidRef, ValueInput, ValueKey};
use qymcad_notice::Notice;
use qymcad_ops::{GiveName, OpRequest, ValueOp};
use qymcad_phrase::{DisplayName, Phrase, key};
use qymcad_scheme::Palette;
use qymcad_select::Picked;
use qymcad_tool::{
    ButtonCan, ButtonDoes, ButtonRow, ChoiceLook, ChoiceMade, CommandId, DeclaredCard, DeclaredPanel, Fold, ListPicked,
    Lit, NameEmpty, NameRow, NumberRow, Numbered, PictureRow, Renamed, RowCode, ToggleRow, Toggled, UiEvent, UiRow,
    ValueRow, value_request,
};
use qymcad_value::{Ident, Quantity};
use qymcad_words::Words;

use crate::carry::RowCarry;
use crate::choice::{ChoiceList, Labelled, choice};
use crate::field::{Completion, FieldContext, FieldEvent, FieldState, Focus, Judged, expr_field};
use crate::frame::ToolIcons;
use crate::icon::{Shape, worded_button};
use crate::list_heads::ListSort;
use crate::list_rows::{PicturePlace, list_row, picture_missing};
use crate::look::role_colour;
use crate::number::{NumberGiven, NumberView, Step, number_field};
use crate::rename_row::RowRename;
use crate::tab_strip::{Shown, Tab, tab_strip};
use crate::text_rows::{TypedText, buttons_row, code_row, columns_row, text_row};
use crate::voice::{NoticeSize, say};

/// The width of the text box of a value row, in points: the width of a number of the settings window.
const VALUE_WIDTH: f32 = 90.0;
/// The size of the icon of a button or of an item of a list, in points: the height of a line of body text.
pub(crate) const ROW_ICON: f32 = 16.0;

/// The largest side of the picture of a body in a row of its own, in points: the pixels it is drawn with.
const PICTURE_MOST: f32 = 256.0;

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
    /// An item that stands for a record of an add-on, clicked: it joins the selection as the keys held say.
    Selected(ItemSelected),
    /// The right button on such an item: it is selected unless it is already, and the menu of the selection opens.
    MenuAsked(MenuPlace),
    /// The name of such an item typed over, and the field closed.
    Renamed(ItemRenamed),
    /// Something to tell the person: a carry of an item given up.
    Said(Notice),
    /// An item of a list carried out of it ([`qymcad_tool::ListCarry::OntoView`]) and let go: the program says whether
    /// the view stands there.
    LetGo(ItemLetGo),
}

/// An item of a list let go beside the list.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemLetGo {
    /// The item.
    pub picked: ListPicked,
    /// Where the pointer let it go.
    pub at: egui::Pos2,
}

/// Where the pictures of the bodies of declared rows come from: the program, which draws them off the window's thread.
pub trait BodyPictures {
    /// The picture `ask` asks; `None` until it is drawn, and for a body with nothing to draw.
    fn body(&self, ctx: &egui::Context, ask: PictureAsk) -> Option<egui::TextureId>;
}

/// A picture of a body asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PictureAsk {
    /// The body.
    pub body: BodyRef,
    /// How large.
    pub side: PictureSide,
}

/// How large a picture of a body is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PictureSide {
    /// On an item of a list.
    Row,
    /// In a row of its own.
    Whole,
}

/// An item that stands for a record of an add-on, clicked, among the items of its list that stand for one too.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemSelected {
    /// The record the item stands for.
    pub item: LaidRef,
    /// Those of the items no fold hides, top to bottom: the run Shift takes is cut from them.
    pub shown: Vec<LaidRef>,
}

/// An item that stands for a record of an add-on whose name is typed over in its row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemRenaming {
    /// The record the item stands for.
    pub item: LaidRef,
    /// The name it shows: what the field opens on.
    pub shown: String,
}

/// How the name of an item typed over ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemRenamed {
    /// The record the item stands for.
    pub item: LaidRef,
    /// The name given; `None` for a name given up, left empty or as it was.
    pub name: Option<String>,
}

/// Where the menu of an item is asked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuPlace {
    /// The record the item stands for.
    pub item: LaidRef,
    /// Where the pointer is.
    pub at: egui::Pos2,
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
    /// What is selected: the item that stands for a record of an add-on among it is drawn lit.
    pub selected: &'a [Picked],
    /// The item whose name is typed over: the field stands in place of its words.
    pub renaming: Option<&'a ItemRenaming>,
    /// The pictures of bodies; `None` where no row asks one.
    pub pictures: Option<&'a dyn BodyPictures>,
}

/// What the drawing of declared rows keeps between frames: the state of each value field and the fold of each group
/// a person opened or closed. Owned by the caller, one per panel or card.
#[derive(Clone, Debug, PartialEq)]
pub struct DeclaredState {
    /// What names the panel or card: its fields are told apart under it.
    pub(crate) id: Id,
    values: BTreeMap<ValueKey, FieldState>,
    folds: BTreeMap<RowCode, Fold>,
    /// The folds of the items of the lists drawn as trees, by the list and the item.
    pub(crate) item_folds: BTreeMap<RowCode, BTreeMap<RowCode, Fold>>,
    /// The names being typed into name rows, by row.
    names: BTreeMap<RowCode, String>,
    /// The state of the field of each number row, by row.
    numbers: BTreeMap<RowCode, FieldState>,
    /// The carry of each list whose items are carried, by row.
    pub(crate) carries: BTreeMap<RowCode, RowCarry<RowCode>>,
    /// The texts being edited in text rows, by row.
    pub(crate) texts: BTreeMap<RowCode, TypedText>,
    /// What is typed into the search of each list that has one, by row.
    pub(crate) searches: BTreeMap<RowCode, String>,
    /// The order a person put each list with heads in, by row.
    pub(crate) sorts: BTreeMap<RowCode, ListSort>,
    /// The name of an item being typed over.
    pub(crate) renaming: Option<RenameOpen>,
}

/// The field of the name of an item, open.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RenameOpen {
    /// The record the item stands for.
    pub(crate) item: LaidRef,
    /// What is typed.
    pub(crate) field: RowRename,
}

impl DeclaredState {
    /// What is typed into the searches taken away: a window opened again shows its lists whole.
    pub fn searches_cleared(&mut self) {
        self.searches.clear();
    }

    /// The state of rows not drawn yet; `id` names the panel or card, its fields are told apart under it.
    #[must_use]
    pub fn new(id: Id) -> DeclaredState {
        DeclaredState {
            id,
            values: BTreeMap::new(),
            folds: BTreeMap::new(),
            item_folds: BTreeMap::new(),
            names: BTreeMap::new(),
            numbers: BTreeMap::new(),
            carries: BTreeMap::new(),
            texts: BTreeMap::new(),
            searches: BTreeMap::new(),
            sorts: BTreeMap::new(),
            renaming: None,
        }
    }

    /// The fold of group `group`, as a person left it; `None` while it stands as declared.
    #[must_use]
    pub fn fold(&self, group: &RowCode) -> Option<Fold> {
        self.folds.get(group).copied()
    }

    /// The fold of `group` left by a person at `fold`.
    pub(crate) fn fold_as(&mut self, group: &RowCode, fold: Fold) {
        let _was = self.folds.insert(group.clone(), fold);
    }
}

/// Draws a declared panel into the container `ui` is bounded by; a list in it takes what height is left and scrolls.
pub fn declared_panel(
    ui: &mut Ui,
    panel: &DeclaredPanel,
    look: &DeclaredLook<'_>,
    state: &mut DeclaredState,
) -> Vec<DeclaredEvent> {
    values_first(rows(ui, &panel.rows, look, state))
}

/// `events` WITH WHAT WAS TYPED BEFORE WHAT WAS PRESSED: a click on a button ends the typing in a field, and the button
/// drawn above the field is told of first in the frame both happen in.
fn values_first(events: Vec<DeclaredEvent>) -> Vec<DeclaredEvent> {
    let typed = |event: &DeclaredEvent| {
        matches!(event, DeclaredEvent::Row(UiEvent::Numbered(_) | UiEvent::Renamed(_) | UiEvent::TextGiven(_)))
    };
    let mut first = Vec::new();
    let mut rest = Vec::new();
    for event in events {
        if typed(&event) { first.push(event) } else { rest.push(event) }
    }
    first.append(&mut rest);
    first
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
    values_first(rows(ui, &card.rows, look, state))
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

/// The bar of `row`: its share done filled, its words and its count on it; the window drawn again while it shows, as
/// the work goes on. It answers no event.
fn progress_row(ui: &mut Ui, row: &qymcad_tool::ProgressRow, words: &Words) -> Vec<DeclaredEvent> {
    let done = row.done.min(row.of);
    let share = if row.of == 0 { 0.0 } else { f64::from(done) / f64::from(row.of) };
    // the caption a label of its own beside the bar: its words, the counts within, come from the catalogue
    ui.label(words.say(&row.caption));
    ui.add(egui::ProgressBar::new(qymcad_math::single(share)));
    ui.ctx().request_repaint();
    Vec::new()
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
        UiRow::Progress(row) => progress_row(ui, row, words),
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
                let picked = match row.look {
                    ChoiceLook::Tabs => tabs(ui, &row.chosen, &items, words),
                    ChoiceLook::List => {
                        ui.label(words.say(&Phrase::of_key(row.caption.clone())));
                        choice(ui, &ChoiceList { id, current: &row.chosen, items: &items, words })
                    }
                };
                picked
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
        UiRow::Picture(row) => {
            picture_row(ui, row, look);
            Vec::new()
        }
        UiRow::Profile(row) => {
            crate::profile_row::profile_row(ui, row);
            Vec::new()
        }
        UiRow::Group(group) => {
            let fold = state.folds.get(&group.id).copied().unwrap_or(group.fold);
            let title = format!("{} {}", fold_caret(fold), words.say(&group.title));
            if ui.add(Button::new(RichText::new(title).strong()).frame(false)).clicked() {
                state.fold_as(&group.id, fold.flipped());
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

/// The picture of a body, a square as wide as the panel gives, up to [`PICTURE_MOST`]; a cube while there is none.
fn picture_row(ui: &mut Ui, row: &PictureRow, look: &DeclaredLook<'_>) {
    let side = ui.available_width().min(PICTURE_MOST);
    let ask = row.body.map(|body| PictureAsk { body, side: PictureSide::Whole });
    if let Some(rect) = picture_missing(ui, look, PicturePlace { ask, side }) {
        let font = egui::FontId::proportional(side / 4.0);
        let _cube = ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            ph::CUBE,
            font,
            ui.visuals().weak_text_color(),
        );
    }
}

/// The arrow before what folds by it.
pub(crate) fn fold_caret(fold: Fold) -> &'static str {
    match fold {
        Fold::Open => ph::CARET_DOWN,
        Fold::Folded => ph::CARET_RIGHT,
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
/// press runs its command or sends its event. One that may not be pressed stands greyed and says why under the pointer.
pub(crate) fn button_row(ui: &mut Ui, row: &ButtonRow, look: &DeclaredLook<'_>) -> Vec<DeclaredEvent> {
    let words = look.words;
    let icon = row.icon.as_ref().and_then(|icon| look.icons.icon(icon));
    let said = words.say(&Phrase::of_key(row.word.clone()));
    let pressable = matches!(row.can, ButtonCan::Pressable);
    let button =
        ui.add_enabled_ui(pressable, |ui| worded_button(ui, icon, said, Shape { size: ROW_ICON, lit: Lit::Off }));
    let button = match &row.hint {
        Some(hint) => button.inner.on_hover_text(words.say(&Phrase::of_key(hint.clone()))),
        None => button.inner,
    };
    let button = match &row.can {
        ButtonCan::Closed { why } => button.on_disabled_hover_text(words.say(&Phrase::of_key(why.clone()))),
        ButtonCan::Pressable => button,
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
pub(crate) fn note(ui: &mut Ui, phrase: &Phrase, words: &Words) {
    ui.label(RichText::new(words.say(phrase)).weak().small());
}

/// The choices of a row as the strip of tabs of a window ([`crate::tab_strip`]); the one clicked when it is another.
fn tabs(
    ui: &mut Ui,
    current: &qymcad_tool::ChoiceKey,
    items: &[Labelled<qymcad_tool::ChoiceKey>],
    words: &Words,
) -> Option<qymcad_tool::ChoiceKey> {
    let names: Vec<String> = items.iter().map(|item| words.name(&item.label)).collect();
    let mut strip: Vec<Tab<'_>> = Vec::with_capacity(items.len());
    for item in items {
        let shown = if item.value == *current { Shown::Yes } else { Shown::No };
        let place = strip.len();
        strip.push(Tab { words: &names[place], shown });
    }
    let place = tab_strip(ui, &strip)?;
    items.get(place).map(|item| item.value.clone())
}

/// A name row: its caption and the name typed in place, given at every key that changes it, as the released field of
/// a name gave it (`name_edit` -> `changed()`), when it is not the name held and not empty where an empty one is none.
fn name_row(ui: &mut Ui, row: &NameRow, look: &DeclaredLook<'_>, state: &mut DeclaredState) -> Vec<DeclaredEvent> {
    let held = look.words.name(&row.name);
    let typed = state.names.entry(row.id.clone()).or_insert_with(|| held.clone());
    let field = ui
        .horizontal(|ui| {
            ui.label(look.words.say(&Phrase::of_key(row.caption.clone())));
            ui.add(egui::TextEdit::singleline(typed).desired_width(f32::INFINITY))
        })
        .inner;
    let emptied = row.empty == NameEmpty::Given && typed.trim().is_empty() && !held.is_empty();
    let given = TypedName { text: typed, shown: &held }.given().or_else(|| emptied.then(String::new));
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
                empty: row.empty,
                step: Step::None,
                width: VALUE_WIDTH,
                words: look.words,
                palette: look.palette,
            };
            number_field(ui, &view)
        })
        .inner;
    let value = given.followed(field).map(NumberGiven::number);
    // a number given as it stood is no change
    let changed = value.filter(|value| match (value, row.value) {
        (Some(given), Some(held)) => given.total_cmp(&held).is_ne(),
        (None, None) => false,
        (Some(_), None) | (None, Some(_)) => true,
    });
    changed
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
pub(crate) fn value_field(
    ui: &mut Ui,
    key: &ValueKey,
    look: &DeclaredLook<'_>,
    state: &mut DeclaredState,
) -> Vec<DeclaredEvent> {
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
