//! A LIST OF A DECLARED PANEL, drawn: its items in sight one row of a field high each, with their marks, icons, words,
//! values, buttons and deletes, and the carry of an item to another place. The one job owned here: how an item of a
//! list is laid and what a press on it answers; the other kinds of rows are drawn by [`crate::declared_panel`].

use std::collections::BTreeSet;

use egui::{RichText, ScrollArea, Ui};
use egui_phosphor::regular as ph;
use qymcad_doc::{ItemRef, LaidRef};
use qymcad_notice::Notice;
use qymcad_phrase::{Phrase, Tone, key};
use qymcad_select::Picked;
use qymcad_tool::{
    Fold, ItemButton, ItemCell, ItemChosen, ItemDelete, ItemGlyph, ItemLit, ItemSaid, ItemTick, ItemUnder, ListCarried,
    ListCarry, ListItem, ListPicked, ListRow, PictureOf, RowCode, UiEvent, WorkState,
};
use qymcad_words::Words;

use crate::carry::{CarryNews, Drops, LaidRow};
use crate::declared::{
    DeclaredEvent, DeclaredLook, DeclaredState, ItemLetGo, ItemRenamed, ItemRenaming, ItemSelected, MenuPlace,
    PictureAsk, PictureSide, ROW_ICON, RenameOpen, fold_caret, note, value_field,
};
use crate::drawing::drawing;
use crate::field::Pressed;
use crate::found::{FieldWidth, FoundName, FoundRow, Kept, SearchField, kept_rows};
use crate::icon::icon_widget;
use crate::list_heads::{HeadsOf, heads_row, heads_widths, sorted};
use crate::look::{left_out, work_look};
use crate::rename_row::{RenameLook, RenameNews, RowRename};
use crate::voice::{NoticeSize, notice_job, tone_mark};

/// How far an item under another of a tree is set in, in points: the step of the tree of the document.
const INDENT: f32 = 14.0;
/// The gap before a column on the right of the items, in points.
pub(crate) const COLUMN_GAP: f32 = 8.0;
/// How much of the words of an item its columns leave whole, in points: some fourteen letters, the names the items are
/// given by themselves ("Contour 12") and the short ones a person gives.
const NAME_KEPT: f32 = 96.0;
/// The least width of the field a name is typed over in, in points.
const RENAME_LEAST: f32 = 60.0;

/// How high an item with a picture of a body stands, in points: the picture told apart from its neighbours' at a
/// glance, some ten items in a window.
const PICTURE_ROW: f32 = 36.0;

/// A list: the field of its search over it, where it has one; each item its tick, its mark, its icon and its words
/// (said further under the pointer, a weak note and what it says of its state after them), a click on it the pick of
/// the item, the pointer over it the record it stands for lit in the view; then the field of its value, the cells of
/// its columns, the mark of its state, its own button and its delete - a cross or a trash, pressed the delete of the
/// item ([`UiEvent::ListDeleted`]); an item lit stands lit. It takes the height of its items, up to what its container
/// has left, and scrolls past it: a list under others in the place of the cards leaves room for what follows it. Each
/// item stands one row of a field high. An item with items under it folds them by the arrow before it.
pub(crate) fn list_row(
    ui: &mut Ui,
    list: &ListRow,
    look: &DeclaredLook<'_>,
    state: &mut DeclaredState,
) -> Vec<DeclaredEvent> {
    let mut events = Vec::new();
    let id = state.id.with(("list", list.id.as_str()));
    let items = searched(ui, &Searched { list, id }, look.words, state);
    let items = sorted(list, items, look.words, state);
    let pictured = list.items.iter().any(|item| item.extras.picture.is_some());
    // only the items in sight are laid out, as the released list of a sketch laid them: every item of the 1 089
    // constraints of the sample of the report laid out took 0.68 s of each frame of the test build at rest, its words
    // said again for each
    let height = if pictured { PICTURE_ROW } else { ui.spacing().interact_size.y };
    let columns = laid_columns(ui, list, &items, look.words, height);
    if let Some(heads) = &list.heads {
        heads_row(ui, &HeadsOf { list, heads, columns: &columns, words: look.words }, state);
    }
    let _list = ScrollArea::vertical().id_salt(id).auto_shrink([false, true]).show_rows(
        ui,
        height,
        items.len(),
        |ui, in_sight| {
            ui.spacing_mut().interact_size.y = height;
            let mut laid: Vec<LaidRow<RowCode>> = Vec::new();
            let selectable: Vec<LaidRef> = items.iter().filter_map(|item| item.extras.selects).collect();
            let step = step_of(list);
            let ticks = TickRoom::of(&items, height);
            let items = items.get(in_sight).unwrap_or_default();
            let drawn = RowsDrawn { list, look, columns, selectable: &selectable, step, ticks: &ticks };
            for item in items {
                let row = ui.horizontal(|ui| events.extend(drawn.item(ui, item, state)));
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

/// A list with a search over it, and what names the list.
struct Searched<'a> {
    list: &'a ListRow,
    id: egui::Id,
}

/// The field of the search of a list, where it has one, and the items that stand under it ([`standing`]); nothing
/// found is said in their place.
fn searched<'a>(ui: &mut Ui, of: &Searched<'a>, words: &Words, state: &mut DeclaredState) -> Vec<&'a ListItem> {
    let Searched { list, id } = *of;
    if let Some(hint) = list.search {
        let typed = state.searches.entry(list.id.clone()).or_default();
        SearchField { id: id.with("search"), hint, words, width: FieldWidth::Row }.draw(ui, typed);
    }
    let items = standing(list, words, state);
    if items.is_empty() && !list.items.is_empty() {
        note(ui, &Phrase::new(key!("settings-search-empty")), words);
    }
    items
}

/// The items of a list that stand: those its search keeps while something is typed into it, however they were folded;
/// else those no folded item hides.
fn standing<'a>(list: &'a ListRow, words: &Words, state: &DeclaredState) -> Vec<&'a ListItem> {
    let typed = state.searches.get(&list.id).filter(|typed| !typed.trim().is_empty());
    let Some(typed) = typed else { return unfolded(list, state) };
    let rows = list.items.iter().map(|item| FoundRow {
        depth: u16::from(item.extras.place.depth),
        name: FoundName::Phrase(&item.text),
        also: item.extras.note.as_ref(),
    });
    let kept = kept_rows(rows, typed, words);
    list.items.iter().zip(kept).filter(|(_, kept)| *kept == Kept::Shown).map(|(item, _)| item).collect()
}

/// How the items under `item` stand: as the person left them by its arrow, else as declared; `None` for an item with
/// none under it.
fn fold_of(list: &ListRow, item: &ListItem, state: &DeclaredState) -> Option<Fold> {
    let left = || state.item_folds.get(&list.id)?.get(&item.id).copied();
    match item.extras.place.under {
        ItemUnder::Nothing => None,
        ItemUnder::Items(fold) => Some(left().unwrap_or(fold)),
    }
}

/// The items of a list no folded item hides: those under one, deeper than it, up to the next as high.
fn unfolded<'a>(list: &'a ListRow, state: &DeclaredState) -> Vec<&'a ListItem> {
    let mut folded: Option<u8> = None;
    let mut shown = Vec::with_capacity(list.items.len());
    for item in &list.items {
        let depth = item.extras.place.depth;
        if folded.is_some_and(|over| depth > over) {
            continue;
        }
        folded = (fold_of(list, item, state) == Some(Fold::Folded)).then_some(depth);
        shown.push(item);
    }
    shown
}

/// The columns on the right of the items of a list, the same for every item of it: a list scrolled keeps them.
pub(crate) struct Columns {
    /// How wide each column of cells shown is: its widest cell, or its head where it is wider.
    pub(crate) cells: Vec<f32>,
    /// How many columns before those shown gave their room to the words of the items.
    pub(crate) gone: usize,
    /// The room of the marks of the states; none where no item has one.
    state: f32,
    /// The room of the buttons and the deletes after them: the widest of an item's.
    pub(crate) buttons: f32,
}

impl Columns {
    /// THE WORDS OF THE ITEMS COME BEFORE THE COLUMNS: where the list is too narrow for both, the first columns are let
    /// go one by one until `names` - the room the items take up to the end of their words - stands before the rest.
    fn give_way(&mut self, ui: &Ui, names: f32) {
        let room = row_edge(ui) - ui.max_rect().left();
        while !self.cells.is_empty() && names + self.kept(ui) > room {
            let _gone = self.cells.remove(0);
            self.gone += 1;
        }
    }

    /// The room they take of a row, the gap before each in it.
    pub(crate) fn width(&self) -> f32 {
        self.cells.iter().map(|cell| cell + COLUMN_GAP).sum::<f32>() + self.state
    }

    /// The room of a row kept for them and the buttons after them, with the gap before them.
    fn kept(&self, ui: &Ui) -> f32 {
        self.width() + self.buttons + ui.spacing().item_spacing.x
    }
}

/// How far an item under another of `list` is set in: none in a plain list.
fn step_of(list: &ListRow) -> f32 {
    let tree = list.items.iter().any(|item| item.extras.place.under != ItemUnder::Nothing);
    if tree { INDENT } else { 0.0 }
}

/// The columns the `items` of `list` are laid with, each at least as wide as its head, the first let go where the
/// words of the items need their room ([`Columns::give_way`]); `height` is the height of an item.
fn laid_columns(ui: &Ui, list: &ListRow, items: &[&ListItem], words: &Words, height: f32) -> Columns {
    let mut columns = columns_of(ui, items, words);
    if let Some(heads) = &list.heads {
        let widths = heads_widths(ui, heads, words);
        for (column, head) in columns.cells.iter_mut().zip(widths) {
            *column = column.max(head);
        }
    }
    if !columns.cells.is_empty() {
        let ticks = TickRoom::of(items, height);
        columns.give_way(ui, names_room(ui, items, &NameLaid { words, step: step_of(list), ticks: &ticks }));
    }
    columns
}

/// The columns the `items` of a list are laid with.
fn columns_of(ui: &Ui, items: &[&ListItem], words: &Words) -> Columns {
    let mut cells: Vec<f32> = Vec::new();
    for item in items {
        for (at, cell) in item.extras.cells.iter().enumerate() {
            let wide = cell_text(ui, cell, words).size().x;
            match cells.get_mut(at) {
                Some(column) => *column = column.max(wide),
                None => cells.push(wide),
            }
        }
    }
    let marked = items.iter().any(|item| item.extras.state.is_some());
    let buttons = items.iter().map(|item| buttons_room(ui, item)).fold(0.0, f32::max);
    Columns { cells, gone: 0, state: if marked { ROW_ICON + COLUMN_GAP } else { 0.0 }, buttons }
}

/// The room the note and the field of the value of `item` take after its words.
fn after_words(ui: &Ui, item: &ListItem, words: &Words) -> f32 {
    let gap = ui.spacing().item_spacing.x;
    let note = item.extras.note.as_ref().map_or(0.0, |said| small_text(ui, said, words).size().x + gap);
    let value = if item.extras.value.is_some() { ui.spacing().text_edit_width + gap } else { 0.0 };
    note + value
}

/// What the words of the items of a list are laid with.
struct NameLaid<'a> {
    words: &'a Words,
    /// How far an item under another is set in, and the room of the arrow before each; none in a plain list.
    step: f32,
    /// The room of the ticks.
    ticks: &'a TickRoom,
}

/// THE ROOM OF THE TICKS of the items shown: kept before every item of a depth of the tree some item of which has one,
/// so the words of a depth stand level - an item above those with ticks, or over a fold that hides them, gives none of
/// its line away.
struct TickRoom {
    /// The depths of the items with a tick.
    depths: BTreeSet<u8>,
    /// How wide a tick stands.
    side: f32,
}

impl TickRoom {
    /// Of the `items` shown, a tick as wide as a line of `side`.
    fn of(items: &[&ListItem], side: f32) -> TickRoom {
        let ticked = items.iter().filter(|item| item.extras.tick != ItemTick::Absent);
        TickRoom { depths: ticked.map(|item| item.extras.place.depth).collect(), side }
    }

    /// The room before `item`; `None` where its depth has no ticks.
    fn before(&self, item: &ListItem) -> Option<f32> {
        self.depths.contains(&item.extras.place.depth).then_some(self.side)
    }
}

/// The room the widest of `items` takes from the left edge to the end of its words, words past [`NAME_KEPT`] cut to it:
/// its place in the tree, its arrow, its mark and its icon before them, its note and its field after.
fn names_room(ui: &Ui, items: &[&ListItem], laid: &NameLaid<'_>) -> f32 {
    let gap = ui.spacing().item_spacing.x;
    let one = |item: &&ListItem| {
        let depth = laid.step * f32::from(item.extras.place.depth);
        let arrow = if laid.step > 0.0 { laid.step + gap } else { 0.0 };
        let pictured = item.extras.picture.is_some();
        let tick = laid.ticks.before(item).map_or(0.0, |side| side + gap);
        let shown = usize::from(item.extras.mark.is_some()) + usize::from(item.icon.is_some() && !pictured);
        let icons =
            std::iter::repeat_n(ROW_ICON + gap, shown).sum::<f32>() + if pictured { PICTURE_ROW + gap } else { 0.0 };
        let font = egui::TextStyle::Button.resolve(ui.style());
        let words = ui.painter().layout_no_wrap(laid.words.say(&item.text), font, ui.visuals().text_color());
        let after = after_words(ui, item, laid.words);
        depth + arrow + tick + icons + words.size().x.min(NAME_KEPT) + 2.0 * ui.spacing().button_padding.x + after
    };
    items.iter().map(one).fold(0.0, f32::max)
}

/// The words of a cell laid on one line, small and weak.
fn cell_text(ui: &Ui, cell: &ItemCell, words: &Words) -> std::sync::Arc<egui::Galley> {
    small_text(ui, &cell.words, words)
}

/// `said` laid on one line, small and weak.
fn small_text(ui: &Ui, said: &Phrase, words: &Words) -> std::sync::Arc<egui::Galley> {
    let font = egui::TextStyle::Small.resolve(ui.style());
    ui.painter().layout_no_wrap(words.say(said), font, ui.visuals().weak_text_color())
}

/// What the items of a list in sight are drawn with.
struct RowsDrawn<'a> {
    list: &'a ListRow,
    look: &'a DeclaredLook<'a>,
    columns: Columns,
    /// The records the items no fold hides stand for, top to bottom.
    selectable: &'a [LaidRef],
    /// How far an item under another is set in, and the room of the arrow before each; none in a plain list.
    step: f32,
    /// The room of the ticks, kept on an item with none beside those with one.
    ticks: &'a TickRoom,
}

impl RowsDrawn<'_> {
    /// One item, on its line.
    fn item(&self, ui: &mut Ui, item: &ListItem, state: &mut DeclaredState) -> Vec<DeclaredEvent> {
        let words = self.look.words;
        let mut events = Vec::new();
        let named = || ListPicked { row: self.list.id.clone(), item: item.id.clone() };
        self.stands(ui, item, state);
        if self.ticked(ui, item) == Pressed::Yes {
            events.push(DeclaredEvent::Row(UiEvent::ListTicked(named())));
        }
        self.before_words(ui, item);
        let label = match self.look.renaming.filter(|renaming| item.extras.selects == Some(renaming.item)) {
            Some(renaming) => {
                events.extend(self.renamed(ui, renaming, state));
                None
            }
            None => Some(self.label(ui, item, state)),
        };
        if let Some(said) = &item.extras.note {
            note(ui, said, words);
        }
        let said = self.said(ui, item);
        if let Some(label) = label {
            // what it says of its state is a part of the item: a press on it is a press on its words
            let label = said.into_iter().fold(label, |label, said| label.union(said));
            events.extend(self.pressed(&label, item));
        }
        if let Some(key) = &item.extras.value {
            events.extend(value_field(ui, key, self.look, state));
        }
        self.tail(ui, item);
        if let Some(button) = &item.extras.button {
            events.extend(item_button(ui, button, words, &named));
        }
        if deleted(ui, item.delete, words) == Pressed::Yes {
            events.push(DeclaredEvent::Row(UiEvent::ListDeleted(named())));
        }
        events
    }

    /// The tick of an item, or its room kept, pressed.
    fn ticked(&self, ui: &mut Ui, item: &ListItem) -> Pressed {
        if item.extras.tick != ItemTick::Absent {
            return if tick_box(ui, item.extras.tick).clicked() { Pressed::Yes } else { Pressed::No };
        }
        if let Some(side) = self.ticks.before(item) {
            let _kept = ui.allocate_exact_size(egui::Vec2::splat(side), egui::Sense::hover());
        }
        Pressed::No
    }

    /// What stands right before the words of an item: its mark, then the picture of its body or its icon.
    fn before_words(&self, ui: &mut Ui, item: &ListItem) {
        if let Some(mark) = &item.extras.mark {
            let _mark = tone_mark(ui, mark, self.look.palette, self.look.words);
        }
        let icon = item.icon.as_ref().and_then(|icon| self.look.icons.icon(icon));
        if let Some(of) = &item.extras.picture {
            let side = ui.spacing().interact_size.y;
            let place = PicturePlace { of: Some(of), size: PictureSide::Row, side };
            if let Some(rect) = picture_missing(ui, self.look, place)
                && let Some(icon) = icon
            {
                let middle = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(ROW_ICON));
                let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(middle));
                let _shown = icon_widget(&mut inside, icon, ROW_ICON);
            }
        } else if let Some(icon) = icon {
            let _shown = icon_widget(ui, icon, ROW_ICON);
        }
    }

    /// The field of the name of an item in place of its words, as wide as they may be; another item named starts afresh
    /// on the name of that one.
    fn renamed(&self, ui: &mut Ui, renaming: &ItemRenaming, state: &mut DeclaredState) -> Option<DeclaredEvent> {
        let item = renaming.item;
        let fresh = || RenameOpen { item, field: RowRename::open(renaming.shown.clone()) };
        let mut open = state.renaming.take().filter(|open| open.item == item).unwrap_or_else(fresh);
        let caption = self.look.words.say_key(key!("act-rename"));
        let room = row_edge(ui) - ui.cursor().left() - self.columns.kept(ui);
        let look = RenameLook { id: state.id.with("rename"), caption: &caption, width: room.max(RENAME_LEAST) };
        let name = match open.field.draw(ui, &look) {
            RenameNews::Typing => {
                state.renaming = Some(open);
                return None;
            }
            RenameNews::Left => None,
            RenameNews::Given(name) => Some(name),
        };
        Some(DeclaredEvent::Renamed(ItemRenamed { item, name }))
    }

    /// What the item says of its state, one line high, as every item of the list is: cut to the room the columns and
    /// the buttons leave right of it, never wrapped and never widening the panel (laid to the width the line offers, a
    /// fault of 90 characters pushed the panel's left edge 200 points into the view).
    fn said(&self, ui: &mut Ui, item: &ListItem) -> Vec<egui::Response> {
        let words = self.look.words;
        let one = |said: &ItemSaid| {
            let job = notice_job(ui, &said.notice, NoticeSize::Small, self.look.palette, words);
            let room = row_edge(ui) - ui.cursor().left() - self.columns.kept(ui).max(ui.spacing().interact_size.x);
            let shown = ui
                .scope(|ui| {
                    ui.set_max_width(room.max(0.0));
                    ui.add(egui::Label::new(job).truncate().sense(egui::Sense::click()))
                })
                .inner;
            // under the pointer what to do; the words in full where they were cut the toolkit shows itself
            match &said.hint {
                Some(hint) => shown.on_hover_text(words.say(hint)),
                None => shown,
            }
        };
        item.extras.said.iter().map(one).collect()
    }

    /// Where the item stands in its tree: set in under what it is under, the arrow that folds what is under it before
    /// it, the room of an arrow before one with nothing under it. Nothing in a plain list.
    fn stands(&self, ui: &mut Ui, item: &ListItem, state: &mut DeclaredState) {
        if self.step <= 0.0 {
            return;
        }
        ui.add_space(self.step * f32::from(item.extras.place.depth));
        let room = egui::vec2(self.step, ui.spacing().interact_size.y);
        let Some(fold) = fold_of(self.list, item, state) else {
            let _room = ui.allocate_exact_size(room, egui::Sense::hover());
            return;
        };
        if ui.add_sized(room, egui::Button::new(fold_caret(fold)).frame(false)).clicked() {
            let _was =
                state.item_folds.entry(self.list.id.clone()).or_default().insert(item.id.clone(), fold.flipped());
        }
    }

    /// The words of an item, a press of it the press of the item: lit for its state, for what it stands for pointed at
    /// in the view, for the record it selects selected. In a list with columns they take the room the columns leave and
    /// are cut to it, whole under the pointer; what the columns let go for them would say is said there too.
    fn label(&self, ui: &mut Ui, item: &ListItem, state: &mut DeclaredState) -> egui::Response {
        let words = self.look.words;
        let pointed = item.about.is_some() && item.about == self.look.pointed;
        let selected =
            item.extras.selects.is_some_and(|laid| self.look.selected.contains(&Picked::whole(ItemRef::Laid(laid))));
        let lit = item.lit == ItemLit::Lit || pointed || selected;
        let text = words.say(&item.text);
        let suppressed = item.extras.state.as_ref().is_some_and(|said| said.state == WorkState::Suppressed);
        let mut rich = RichText::new(&text);
        if suppressed {
            rich = left_out(rich);
        }
        let label = if self.columns.width() > 0.0 {
            let after = self.columns.kept(ui) + after_words(ui, item, words);
            let room = row_edge(ui) - ui.cursor().left() - after;
            ui.scope(|ui| {
                ui.set_max_width(room.max(0.0));
                ui.add(egui::Button::selectable(lit, rich).truncate())
            })
            .inner
        } else {
            ui.selectable_label(lit, rich)
        };
        let label = carry_item(label, Carried { list: self.list, item: &item.id, text: &text }, state);
        // the cells of the columns that gave their room to the words are said under the pointer: each its words, then
        // what it means - a time of a setup is its clock, then how it was counted. Reported behaviour: in a narrow
        // panel the time of a setup was said by how it is counted alone, its clock nowhere.
        let gone = item
            .extras
            .cells
            .iter()
            .take(self.columns.gone)
            .flat_map(|cell| std::iter::once(&cell.words).chain(cell.hint.as_ref()));
        let said = item.extras.hint.iter().chain(gone);
        said.fold(label, |label, hint| label.on_hover_text(words.say(hint)))
    }

    /// What a press on the words of `item` answers.
    fn pressed(&self, label: &egui::Response, item: &ListItem) -> Vec<DeclaredEvent> {
        let named = || ListPicked { row: self.list.id.clone(), item: item.id.clone() };
        if label.double_clicked() {
            return vec![DeclaredEvent::Row(UiEvent::ListOpened(named()))];
        }
        match item.extras.selects {
            Some(laid) if label.secondary_clicked() => {
                let at = label.interact_pointer_pos().unwrap_or_else(|| label.rect.left_bottom());
                vec![DeclaredEvent::MenuAsked(MenuPlace { item: laid, at })]
            }
            Some(laid) if label.clicked() => {
                vec![DeclaredEvent::Selected(ItemSelected { item: laid, shown: self.selectable.to_vec() })]
            }
            None if label.clicked() => vec![DeclaredEvent::Row(UiEvent::ListPicked(named()))],
            Some(_) | None => Vec::new(),
        }
    }

    /// The columns of `item` at the right edge of the panel: each cell at the right of its column, then the mark of the
    /// state, what each says under the pointer.
    fn tail(&self, ui: &mut Ui, item: &ListItem) {
        let width = self.columns.width();
        if width <= 0.0 {
            return;
        }
        let words = self.look.words;
        let from = row_edge(ui) - width - self.columns.buttons;
        ui.add_space((from - ui.cursor().left()).max(0.0));
        ui.spacing_mut().item_spacing.x = 0.0;
        let height = ui.spacing().interact_size.y;
        for (at, column) in self.columns.cells.iter().enumerate() {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(column + COLUMN_GAP, height), egui::Sense::hover());
            let Some(cell) = item.extras.cells.get(self.columns.gone + at) else { continue };
            let text = cell_text(ui, cell, words);
            let place = egui::Align2::RIGHT_CENTER.anchor_size(rect.right_center(), text.size());
            let shown = ui.put(place, egui::Label::new(text).selectable(false));
            if let Some(hint) = &cell.hint {
                let _hint = shown.on_hover_text(words.say(hint));
            }
        }
        if self.columns.state > 0.0 {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(self.columns.state, height), egui::Sense::hover());
            if let Some(said) = &item.extras.state {
                let look = work_look(said.state, self.look.palette);
                let colour = look.colour.unwrap_or_else(|| ui.visuals().weak_text_color());
                let mark = RichText::new(look.icon.unwrap_or(ph::INFO)).color(colour);
                let shown = ui.put(rect, egui::Label::new(mark).selectable(false));
                let _said = shown.on_hover_text(words.say(&said.said));
            }
        }
    }
}

/// THE BOX OF A TICK, pressed by itself: half ticked over items of which some are.
pub fn tick_box(ui: &mut Ui, tick: ItemTick) -> egui::Response {
    let mut on = tick == ItemTick::On;
    ui.add(egui::Checkbox::without_text(&mut on).indeterminate(tick == ItemTick::Partly))
}

/// A square a picture is drawn in.
#[derive(Clone, Copy)]
pub(crate) struct PicturePlace<'a> {
    /// What it shows; none keeps the square empty.
    pub(crate) of: Option<&'a PictureOf>,
    /// How large a picture of a body is drawn.
    pub(crate) size: PictureSide,
    /// Its side, in points.
    pub(crate) side: f32,
}

/// THE PICTURE in a square of the line, of a body as the program draws it, of a drawing at once; while there is none,
/// where the square stands, for the caller to show something in its place.
pub(crate) fn picture_missing(ui: &mut Ui, look: &DeclaredLook<'_>, place: PicturePlace<'_>) -> Option<egui::Rect> {
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(place.side), egui::Sense::hover());
    let body = match place.of {
        Some(PictureOf::Drawing(lines)) => {
            drawing(ui, rect, lines);
            return None;
        }
        Some(PictureOf::Body(body)) => *body,
        None => return Some(rect),
    };
    let ask = PictureAsk { body, side: place.size };
    let texture = look.pictures.and_then(|pictures| pictures.body(ui.ctx(), ask));
    let Some(texture) = texture else { return Some(rect) };
    egui::Image::from_texture(egui::load::SizedTexture::new(texture, rect.size())).paint_at(ui, rect);
    None
}

/// The delete of an item, as `delete` offers it, drawn and pressed.
fn deleted(ui: &mut Ui, delete: ItemDelete, words: &Words) -> Pressed {
    let drawn = |ui: &mut Ui, glyph, hint| {
        if ui.small_button(glyph).on_hover_text(words.say_key(hint)).clicked() { Pressed::Yes } else { Pressed::No }
    };
    match delete {
        ItemDelete::Offered => drawn(ui, ph::X, key!("props-delete")),
        ItemDelete::Trash => drawn(ui, ph::TRASH, key!("sk-delete")),
        ItemDelete::Kept => Pressed::No,
    }
}

/// The room the buttons after the columns take on the line of `item`: a glyph on a small button each, the gap before
/// it.
fn buttons_room(ui: &Ui, item: &ListItem) -> f32 {
    let one = ROW_ICON + 2.0 * ui.spacing().button_padding.x + ui.spacing().item_spacing.x;
    let button = if item.extras.button.is_some() { one } else { 0.0 };
    let delete = if item.delete == ItemDelete::Kept { 0.0 } else { one };
    button + delete
}

/// The right edge the panel shows of a row: a list scrolls, so its room may run on past it.
pub(crate) fn row_edge(ui: &Ui) -> f32 {
    ui.clip_rect().right().min(ui.max_rect().right())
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
        ListCarry::OntoView => Some(Drops::Outside),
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
        CarryNews::LetGoOutside(let_go) if list.carry == ListCarry::OntoView => {
            let picked = ListPicked { row: list.id.clone(), item: let_go.taken };
            Some(DeclaredEvent::LetGo(ItemLetGo { picked, at: let_go.at }))
        }
        CarryNews::Landed(_) | CarryNews::LetGoOutside(_) | CarryNews::Nothing => None,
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
            crate::menu_rows(ui);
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
        ItemGlyph::Stack => ph::STACK,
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
        ItemGlyph::Chosen => ph::RADIO_BUTTON,
        ItemGlyph::Unchosen => ph::CIRCLE,
    }
}
