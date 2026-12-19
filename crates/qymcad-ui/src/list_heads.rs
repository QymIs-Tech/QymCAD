//! THE HEADS OF THE COLUMNS OF A LIST and the order they put its items in: a list that declares its heads
//! ([`ListHeads`]) is drawn under a row of them - the head of the names on the left, the head of each column over it -
//! and a click on a head orders the items by it, a second click the other way. The one job owned here: the heads of a
//! list and the order a person chose by them; the items themselves are drawn by [`crate::list_rows`].

use std::cmp::Ordering;

use egui::{Sense, Ui};
use egui_phosphor::regular as ph;
use qymcad_phrase::{Key, LanguageCode, Phrase};
use qymcad_tool::{ItemUnder, ListHeads, ListItem, ListRow};
use qymcad_words::Words;

use crate::declared::{DeclaredState, ROW_ICON};
use crate::field::Pressed;
use crate::list_rows::{COLUMN_GAP, Columns, row_edge};

/// The gap between the words of a head and the arrow of the way the list is ordered by it, points.
const ARROW_GAP: f32 = 2.0;

/// The order a person put the items of a list in by a head of it, and the order it came to last.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ListSort {
    /// The head and the way chosen.
    chosen: SortChosen,
    /// The items ordered last and their order: the same items in another frame are put in it with no word said again,
    /// as the words of every item said in each frame cost a list of a thousand items most of its frame.
    kept: Option<KeptOrder>,
}

/// The head a list is ordered by and which way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SortChosen {
    /// The head clicked.
    by: SortBy,
    /// Which way.
    way: SortWay,
}

/// The items a list was ordered as, in the language they were said in, and where each of them came in the order.
#[derive(Clone, Debug, PartialEq)]
struct KeptOrder {
    items: Vec<ListItem>,
    language: LanguageCode,
    /// The places among `items`, in the order.
    order: Vec<usize>,
}

/// The head a list is ordered by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SortBy {
    /// The words of the items.
    Name,
    /// The column at this place among the cells of the items.
    Cell(usize),
}

/// Which way a list is ordered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SortWay {
    /// The least first.
    Rising,
    /// The most first.
    Falling,
}

/// An item with what it is ordered by, said once.
struct Keyed {
    /// Its place among the items.
    place: usize,
    words: String,
    order: Option<f64>,
}

/// `items` of `list` in the order a person chose by its heads; as they came where none was chosen, the list has no
/// heads or it is a tree (its order is the order of the tree).
pub(crate) fn sorted<'a>(
    list: &ListRow,
    items: Vec<&'a ListItem>,
    words: &Words,
    state: &mut DeclaredState,
) -> Vec<&'a ListItem> {
    let tree = list.items.iter().any(|item| item.extras.place.under != ItemUnder::Nothing);
    let Some(sort) = state.sorts.get_mut(&list.id).filter(|_| list.heads.is_some() && !tree) else {
        return items;
    };
    let same = |kept: &&KeptOrder| kept.language == *words.language() && kept.items.iter().eq(items.iter().copied());
    let order = if let Some(kept) = sort.kept.as_ref().filter(same) {
        kept.order.clone()
    } else {
        let order = order_of(&items, sort.chosen, words);
        let held = items.iter().map(|item| (*item).clone()).collect();
        sort.kept = Some(KeptOrder { items: held, language: words.language().clone(), order: order.clone() });
        order
    };
    order.into_iter().filter_map(|place| items.get(place).copied()).collect()
}

/// The places of `items` in the order `sort` puts them in.
fn order_of(items: &[&ListItem], sort: SortChosen, words: &Words) -> Vec<usize> {
    let mut keyed: Vec<Keyed> = items
        .iter()
        .enumerate()
        .map(|(place, item)| {
            let said = match sort.by {
                SortBy::Name => Some(&item.text),
                SortBy::Cell(at) => item.extras.cells.get(at).map(|cell| &cell.words),
            };
            let order = match sort.by {
                SortBy::Name => None,
                SortBy::Cell(at) => item.extras.cells.get(at).and_then(|cell| cell.order),
            };
            Keyed { place, words: said.map(|said| words.say(said).to_lowercase()).unwrap_or_default(), order }
        })
        .collect();
    keyed.sort_by(|one, other| {
        let ordered = one.against(other);
        match sort.way {
            SortWay::Rising => ordered,
            SortWay::Falling => ordered.reverse(),
        }
    });
    keyed.into_iter().map(|one| one.place).collect()
}

impl Keyed {
    /// This item against `other`: by their numbers where both have one, else by their words.
    fn against(&self, other: &Keyed) -> Ordering {
        if let Some(first) = self.order
            && let Some(second) = other.order
        {
            return first.total_cmp(&second).then_with(|| self.words.cmp(&other.words));
        }
        self.words.cmp(&other.words)
    }
}

/// How wide the head of each column stands with the mark of its order: the columns are made at least as wide.
pub(crate) fn heads_widths(ui: &Ui, heads: &ListHeads, words: &Words) -> Vec<f32> {
    heads.cells.iter().map(|head| pressed_size(ui, &head_text(ui, *head, words)).x + ROW_ICON).collect()
}

/// The size of the button of a head of the words `text`: the words and the padding of a button round them.
fn pressed_size(ui: &Ui, text: &egui::Galley) -> egui::Vec2 {
    text.size() + egui::vec2(2.0 * ui.spacing().button_padding.x, 0.0)
}

/// The head `key` laid on one line, small.
fn head_text(ui: &Ui, key: Key, words: &Words) -> std::sync::Arc<egui::Galley> {
    let font = egui::TextStyle::Small.resolve(ui.style());
    ui.painter().layout_no_wrap(words.say(&Phrase::new(key)), font, ui.visuals().text_color())
}

/// A list with heads, as its columns are laid.
pub(crate) struct HeadsOf<'a> {
    /// The list.
    pub(crate) list: &'a ListRow,
    /// The heads it declares.
    pub(crate) heads: &'a ListHeads,
    /// Its columns as its items are laid with them: each head stands over its column.
    pub(crate) columns: &'a Columns,
    /// The words of the person's language.
    pub(crate) words: &'a Words,
}

/// The row of the heads over the items: the head of the names on the left, the head of each column shown over it,
/// right-aligned as its cells; the head the list is ordered by carries an arrow of the way. A click orders by it.
pub(crate) fn heads_row(ui: &mut Ui, of: &HeadsOf<'_>, state: &mut DeclaredState) {
    let chosen = state.sorts.get(&of.list.id).map(|sort| sort.chosen);
    let mut clicked: Option<SortBy> = None;
    let _row = ui.horizontal(|ui| {
        let height = ui.spacing().interact_size.y;
        ui.spacing_mut().item_spacing.x = 0.0;
        let name = head_text(ui, of.heads.name, of.words);
        let size = pressed_size(ui, &name);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(size.x + ROW_ICON, height), Sense::hover());
        let place = egui::Align2::LEFT_CENTER.anchor_size(rect.left_center(), size);
        if head(ui, &Head { place, text: name, sort: way_of(chosen, SortBy::Name) }) == Pressed::Yes {
            clicked = Some(SortBy::Name);
        }
        let from = row_edge(ui) - of.columns.width() - of.columns.buttons;
        ui.add_space((from - ui.cursor().left()).max(0.0));
        for (at, column) in of.columns.cells.iter().enumerate() {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(column + COLUMN_GAP, height), Sense::hover());
            let index = of.columns.gone + at;
            let Some(key) = of.heads.cells.get(index) else { continue };
            let text = head_text(ui, *key, of.words);
            let place = egui::Align2::RIGHT_CENTER.anchor_size(rect.right_center(), pressed_size(ui, &text));
            if head(ui, &Head { place, text, sort: way_of(chosen, SortBy::Cell(index)) }) == Pressed::Yes {
                clicked = Some(SortBy::Cell(index));
            }
        }
    });
    ui.separator();
    if let Some(by) = clicked {
        let way = match chosen {
            Some(SortChosen { by: was, way: SortWay::Rising }) if was == by => SortWay::Falling,
            Some(_) | None => SortWay::Rising,
        };
        let _was = state.sorts.insert(of.list.id.clone(), ListSort { chosen: SortChosen { by, way }, kept: None });
    }
}

/// The way `by` orders the list, where it is the head chosen.
fn way_of(chosen: Option<SortChosen>, by: SortBy) -> Option<SortWay> {
    chosen.filter(|sort| sort.by == by).map(|sort| sort.way)
}

/// One head as it is drawn.
struct Head {
    /// Where its words stand.
    place: egui::Rect,
    text: std::sync::Arc<egui::Galley>,
    /// The way the list is ordered by it, where it is.
    sort: Option<SortWay>,
}

/// One head: its words, pressed by a click, with the arrow of the way after them where the list is ordered by it;
/// whether it was clicked.
fn head(ui: &mut Ui, head: &Head) -> Pressed {
    let words = head.text.text().to_owned();
    // the place holds the words and the padding of the button round them; laid on one line, never wrapped
    let button = egui::Button::new(words).small().frame(false).wrap_mode(egui::TextWrapMode::Extend);
    let pressed = ui.put(head.place, button).clicked();
    if let Some(way) = head.sort {
        let arrow = match way {
            SortWay::Rising => ph::CARET_UP,
            SortWay::Falling => ph::CARET_DOWN,
        };
        let at = egui::pos2(head.place.right() + ARROW_GAP, head.place.center().y);
        let font = egui::TextStyle::Small.resolve(ui.style());
        let _arrow = ui.painter().text(at, egui::Align2::LEFT_CENTER, arrow, font, ui.visuals().weak_text_color());
    }
    if pressed { Pressed::Yes } else { Pressed::No }
}
