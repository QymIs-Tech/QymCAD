//! The settings window, drawn from the rows of the settings ([`SettingRow`]) and never field by field.
//!
//! Reported behaviour: the window used to be written by hand row after row, with its own ranges beside each slider,
//! and a guard compared its source text with a hand list of row keys; a setting could reach the window and not be
//! found by the search, and a reset could list a row it did not reset. Here a row is drawn by its kind, found by the
//! search through the one search rule of the words ([`Words::matches`]), and changed only by the change the window
//! answers ([`SettingsChange`]), which the caller hands to [`qymcad_settings::SettingsStore::apply`].

use crate::{NoticeSize, glyph_words};
use std::collections::BTreeSet;

use egui::{Id, RichText, ScrollArea, Ui};
use egui_phosphor::regular as ph;
use qymcad_math::tol;
use qymcad_notice::Notice;
use qymcad_phrase::{Arg, Key, LanguageChoice, LanguageCode, Phrase, Tone, key};
use qymcad_scheme::Palette;
use qymcad_settings::{
    Choice, ChoiceItem, Element, FieldId, HelpLanguageChoice, PageId, Projection, RowKind, RowRange, Samples,
    SettingRow, SettingValue, SettingsChange, SettingsStore, Shelf, StepWords, Switched, WorkbenchCode, pages,
};
use qymcad_value::{Formula, NumberKind};
use qymcad_words::{Query, Words};

use crate::choice::{ChoiceList, Labelled, choice};
use crate::found::{FieldWidth, SearchField};

mod row;

use row::draw_row;

/// The width of the list of sections, in points.
const SECTIONS_WIDTH: f32 = 168.0;

/// What only the caller knows about the window: the name and the warning of a workbench, the rows drawn by a panel
/// of their own (icon themes, keys, panel places, bar buttons, the adapter, the profile, a resource chosen among those
/// on the shelf), which are changed through the same answer as every row, and the folder of the settings file shown.
pub trait SettingsHost {
    /// The name of a workbench's section.
    fn section_name(&self, bench: &WorkbenchCode) -> Phrase;

    /// What the person is warned of before the workbench is trusted, said at the top of its page.
    fn caution(&self, bench: &WorkbenchCode) -> Option<Phrase>;

    /// Draws a row of kind [`RowKind::Panel`] or [`RowKind::Resource`] from its value; the new value when the person
    /// changed it.
    fn fill(&mut self, ui: &mut Ui, row: &SettingRow, value: &SettingValue) -> Option<SettingValue>;

    /// Shows the folder of the settings file in the system's file manager.
    fn show_folder(&mut self);
}

/// What the window is drawn from: read only.
pub struct SettingsView<'a> {
    /// The rows: the program's own, then the workbenches' in the order they registered ([`SettingsStore::rows`]).
    pub rows: &'a [SettingRow],
    /// The store, read for the value of each row.
    pub store: &'a SettingsStore,
    /// The words of the person's language.
    pub words: &'a Words,
    /// The colours of the scheme.
    pub palette: &'a Palette,
    /// The languages the help is written in: the help's row offers these and no other.
    pub help_languages: &'a [LanguageCode],
    /// Whether a graphics card was offered to draw the 3D view this run.
    pub card: Card,
    /// The antialiasing of the card planned this run; none when no card was planned.
    pub samples: Option<CardSamples>,
}

/// THE ANTIALIASING OF THE CARD PLANNED THIS RUN: the sample counts it takes, as probed on it, and the count it draws
/// with. The row of the antialiasing offers only the counts the card takes, and says so when the setting asks for one
/// the card does not. Reported behaviour: the row offered eight samples on a card that takes four, and nothing said the
/// picture was drawn with four.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardSamples {
    /// The counts the card takes.
    pub takes: BTreeSet<Samples>,
    /// The count it draws with this run.
    pub draws: Samples,
}

impl CardSamples {
    /// The variants of the row of the antialiasing among `items` that the card takes.
    #[must_use]
    pub fn offered(&self, items: &[ChoiceItem]) -> Vec<ChoiceItem> {
        items
            .iter()
            .filter(|item| Samples::from_code(item.code).is_some_and(|samples| self.takes.contains(&samples)))
            .copied()
            .collect()
    }

    /// What the row says when the setting `value` asks for a count other than the one drawn with: the count drawn and
    /// the count asked; nothing when they are one.
    #[must_use]
    pub fn differs(&self, value: &SettingValue) -> Option<Phrase> {
        let SettingValue::Choice(code) = value else { return None };
        let asked = Samples::from_code(code)?;
        (asked != self.draws).then(|| {
            Phrase::new(key!("settings-msaa-draws-with"))
                .with("drawn", Arg::Phrase(Box::new(Phrase::new(self.draws.label()))))
                .with("asked", Arg::Phrase(Box::new(Phrase::new(asked.label()))))
        })
    }
}

/// Whether a graphics card was offered to draw the 3D view this run. Without one the engine is not offered as a choice
/// (the card's engine is said to be unavailable) and the antialiasing, which only the card does, stands greyed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card {
    /// A card was offered.
    Offered,
    /// No card: the processor draws.
    Absent,
}

/// The window's own state between frames: the page shown, the group of it chosen in the list, the search typed.
/// Owned by the caller, like the state of every field.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsWindowState {
    id: Id,
    page: PageId,
    group: Option<Key>,
    search: String,
    spread: Spread,
}

/// Whether the page shown stands beside the list of the pages or has the whole window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Spread {
    /// The list of the pages on the left, the page beside it.
    #[default]
    BesideList,
    /// The page has the whole window; a strip on the left brings the list back, and so does Esc.
    Whole,
}

impl SettingsWindowState {
    /// The state of a window opened on its first page with nothing searched. `id` names the window; the fields inside
    /// are told apart under it.
    #[must_use]
    pub fn new(id: Id) -> SettingsWindowState {
        SettingsWindowState {
            id,
            page: PageId::General,
            group: None,
            search: String::new(),
            spread: Spread::BesideList,
        }
    }

    /// The page shown.
    #[must_use]
    pub fn page(&self) -> &PageId {
        &self.page
    }

    /// Shows `page`, the whole of it: the menu's "Keyboard shortcuts" opens the window on the keys.
    pub fn show_page(&mut self, page: PageId, group: Option<Key>) {
        self.page = page;
        self.group = group;
        self.search.clear();
        self.spread = Spread::BesideList;
    }

    /// Whether the page shown has the whole window.
    #[must_use]
    pub fn spread(&self) -> Spread {
        self.spread
    }
}

/// What the person asked of the settings window: one change of a row, or the reset of a whole section to its factory
/// values. The caller hands a change to [`SettingsStore::apply`] and a reset to [`SettingsStore::reset_page`]; both
/// answer the effects the program performs, so a reset of the appearance re-applies the scheme as a change of it does.
#[derive(Clone, Debug, PartialEq)]
pub enum SettingsAsk {
    /// One row changed.
    Change(SettingsChange),
    /// The rows of a page back to their factory values.
    Reset(PageId),
}

/// Draws the settings window's content: the search on top; the pages on the left with the settings file under them,
/// and the rows of the chosen page with the reset of that page under them, or, while something is searched, every row
/// that matches across the pages - a person searches for a setting, not for a section. Answers what the person
/// asked, in the order asked.
pub fn settings_window(
    ui: &mut Ui,
    view: &SettingsView<'_>,
    state: &mut SettingsWindowState,
    host: &mut dyn SettingsHost,
) -> Vec<SettingsAsk> {
    let mut changes = Vec::new();
    let settled = settled_page(&state.page, view.rows);
    if settled != state.page {
        state.page = settled;
        state.group = None;
    }
    search_box(ui, view, state);
    ui.separator();
    if let Some(query) = Query::new(&state.search) {
        let found: Vec<&SettingRow> = view.rows.iter().filter(|row| matches(view.words, &query, row)).collect();
        if found.is_empty() {
            ui.label(RichText::new(view.words.say_key(key!("settings-search-empty"))).weak());
        }
        let _found = ScrollArea::vertical().id_salt(state.id.with(ROWS_SALT)).show(ui, |ui| {
            for page in pages(view.rows) {
                let on_page: Vec<&&SettingRow> = found.iter().filter(|row| row.place.page == page).collect();
                if on_page.is_empty() {
                    continue;
                }
                ui.label(RichText::new(section_words(&page, view, host)).strong());
                for row in on_page {
                    changes.extend(
                        draw_row(ui, row, &mut Drawn { view, state: &mut *state, host: &mut *host })
                            .map(SettingsAsk::Change),
                    );
                }
                ui.separator();
            }
        });
    } else {
        if state.spread == Spread::Whole && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            state.spread = Spread::BesideList;
        }
        let _columns = ui.horizontal_top(|ui| {
            match state.spread {
                Spread::BesideList => {
                    let _list = ui.vertical(|ui| {
                        ui.set_width(SECTIONS_WIDTH);
                        sections(ui, view, state, &*host);
                    });
                }
                Spread::Whole => strip(ui, view, state, &*host),
            }
            ui.separator();
            // The rows of a page scroll under its title: a page can hold more rows than a window does. The rows
            // stand one under another: a scrolled area inside the row of the two columns lays its content as
            // that row does, left to right, unless it is told to lay it top to bottom. Reported behaviour: every
            // row of a section stood on one line, the window some 6000 points wide.
            let _rows = ScrollArea::vertical().id_salt(state.id.with(ROWS_SALT)).show(ui, |ui| {
                ui.vertical(|ui| {
                    let page = state.page.clone();
                    let shown_group = state.group;
                    let on_page: Vec<&SettingRow> = view
                        .rows
                        .iter()
                        .filter(|row| row.place.page == page)
                        .filter(|row| shown_group.is_none() || row.place.group == shown_group)
                        .collect();
                    let spreads = on_page.iter().any(|row| row.element == Element::Page);
                    let _title = ui.horizontal(|ui| {
                        ui.heading(section_words(&page, view, &*host));
                        if spreads {
                            spread_button(ui, view.words, &mut state.spread);
                        }
                    });
                    ui.separator();
                    page_caution(ui, &page, view, &*host);
                    let mut heading = None;
                    for row in on_page {
                        if row.place.group != heading {
                            heading = row.place.group;
                            if let Some(group) =
                                heading.filter(|group| qymcad_settings::named_apart(view.rows, &page, *group))
                            {
                                // a group under a heading of its own and a line, as the groups of a pro CAD's settings
                                ui.add_space(GROUP_GAP);
                                ui.label(RichText::new(view.words.say_key(group)).strong().size(GROUP_SIZE));
                                ui.separator();
                            }
                        }
                        changes.extend(
                            draw_row(ui, row, &mut Drawn { view, state: &mut *state, host: &mut *host })
                                .map(SettingsAsk::Change),
                        );
                    }
                    if page == PageId::System {
                        settings_file(ui, view, &mut *host);
                    }
                    ui.separator();
                    let reset = format!(
                        "{}  {}",
                        ph::ARROW_COUNTER_CLOCKWISE,
                        view.words.say_key(key!("settings-reset-section"))
                    );
                    if ui.button(reset).clicked() {
                        changes.push(SettingsAsk::Reset(page));
                    }
                })
            });
        });
    }
    changes
}

/// The warning of the workbench that owns `page`, under its title; nothing for a page of the program's own.
fn page_caution(ui: &mut Ui, page: &PageId, view: &SettingsView<'_>, host: &dyn SettingsHost) {
    let Some(phrase) = page.owner().and_then(|bench| host.caution(bench)) else { return };
    let warned = Notice { tone: Tone::Warning, phrase };
    let _caution = crate::say(ui, &warned, NoticeSize::Line, view.palette, view.words);
    ui.separator();
}

/// The search box over the window.
fn search_box(ui: &mut Ui, view: &SettingsView<'_>, state: &mut SettingsWindowState) {
    let id = state.id.with(SEARCH_SALT);
    SearchField { id, hint: key!("settings-search"), words: view.words, width: FieldWidth::Row }
        .draw(ui, &mut state.search);
}

/// What the search box is told apart by under the window's id.
const SEARCH_SALT: &str = "search";
/// What the scrolled rows of a section are told apart by under the window's id.
const ROWS_SALT: &str = "rows";

/// Whether a row matches the search, by its name or by the line that says what it does.
fn matches(words: &Words, query: &Query, row: &SettingRow) -> bool {
    words.matches(query, &Phrase::new(row.label)).is_some()
        || row.hint.is_some_and(|hint| words.matches(query, &Phrase::new(hint)).is_some())
}

/// The space above the heading of a group, in points.
const GROUP_GAP: f32 = 10.0;

/// The size of the words of the heading of a group of rows, points: above the rows' own.
const GROUP_SIZE: f32 = 15.0;
/// How far a group stands in from its page in the list, in points.
const GROUP_INDENT: f32 = 12.0;

/// The folder of the settings file, small, and the button that shows it in the system's file manager.
fn settings_file(ui: &mut Ui, view: &SettingsView<'_>, host: &mut dyn SettingsHost) {
    ui.add_space(GROUP_GAP);
    let file = view.store.file();
    let path = file.parent().unwrap_or(&file).display().to_string();
    let said = Phrase::new(key!("settings-config-path")).with("path", Arg::Text(path));
    ui.add(egui::Label::new(RichText::new(view.words.say(&said)).small().weak()).wrap());
    let open = glyph_words(ph::FOLDER_OPEN, &view.words.say_key(key!("settings-open-folder")));
    if ui.small_button(open).clicked() {
        host.show_folder();
    }
}

/// The list of pages: each page with its mark, and the pages of the add-ons and of the plugins under a node of their
/// own; the groups of a page stand as headings on it, not in the list. A click on a page shows the whole page.
fn sections(ui: &mut Ui, view: &SettingsView<'_>, state: &mut SettingsWindowState, host: &dyn SettingsHost) {
    let mut shelf = Shelf::Top;
    for page in pages(view.rows) {
        if page.shelf() != shelf {
            shelf = page.shelf();
            if let Some(node) = shelf.label() {
                ui.label(RichText::new(view.words.say_key(node)).weak());
            }
        }
        let indent = if shelf == Shelf::Top { 0.0 } else { GROUP_INDENT };
        let _row = ui.horizontal(|ui| {
            ui.add_space(indent);
            // the list holds pages alone: a group shown (the keys the menu opens on) lights its page, and a click on
            // the page shows the whole of it
            let here = page == state.page;
            let words = glyph_words(page_mark(&page), &section_words(&page, view, host));
            if ui.selectable_label(here, words).clicked() && (!here || state.group.is_some()) {
                state.page = page.clone();
                state.group = None;
            }
        });
    }
}

/// THE LIST FOLDED INTO A STRIP: one button brings it back, and the mark of every page under it goes to that page, its
/// name under the pointer, as the folded lists of settings of other programs keep their pages at hand.
fn strip(ui: &mut Ui, view: &SettingsView<'_>, state: &mut SettingsWindowState, host: &dyn SettingsHost) {
    let _strip = ui.vertical(|ui| {
        let back = ui.button(ph::SIDEBAR_SIMPLE);
        if back.on_hover_text(view.words.say_key(key!("settings-collapse"))).clicked() {
            state.spread = Spread::BesideList;
        }
        for page in pages(view.rows) {
            let here = page == state.page && state.group.is_none();
            let mark = ui.selectable_label(here, page_mark(&page));
            if mark.on_hover_text(section_words(&page, view, host)).clicked() && !here {
                state.page = page;
                state.group = None;
            }
        }
    });
}

/// THE PAGE THE WINDOW SHOWS: `page` while the list holds it; a page whose rows left (an add-on switched off while its
/// page was shown, a plugin taken away) gives way to the page it hung under - the add-ons' for an add-on's, the
/// general page for any other.
#[must_use]
pub fn settled_page(page: &PageId, rows: &[SettingRow]) -> PageId {
    if pages(rows).contains(page) {
        return page.clone();
    }
    match page.shelf() {
        Shelf::AddOns => PageId::AddOns,
        Shelf::Top | Shelf::Plugins => PageId::General,
    }
}

/// The mark of a page in the list and in the folded strip.
fn page_mark(page: &PageId) -> &'static str {
    match page {
        PageId::General => ph::GEAR,
        PageId::Appearance => ph::PALETTE,
        PageId::View => ph::CUBE,
        PageId::MouseAndPick => ph::MOUSE,
        PageId::Workbench(_) => ph::WRENCH,
        PageId::Panels => ph::SIDEBAR,
        PageId::FilesAndWork => ph::FOLDER,
        PageId::System => ph::CPU,
        PageId::AddOns | PageId::AddOn(_) => ph::PUZZLE_PIECE,
        PageId::Plugin(_) => ph::PLUG,
    }
}

/// The name of a page in words: the program's own by its key, a workbench's, an add-on's or a plugin's as its owner
/// names it.
fn section_words(page: &PageId, view: &SettingsView<'_>, host: &dyn SettingsHost) -> String {
    match (page.label(), page.owner()) {
        (Some(label), _) => view.words.say_key(label),
        (None, Some(owner)) => view.words.say(&host.section_name(owner)),
        (None, None) => String::new(),
    }
}

/// Everything a row is drawn with.
struct Drawn<'a, 'v> {
    view: &'a SettingsView<'v>,
    state: &'a mut SettingsWindowState,
    host: &'a mut dyn SettingsHost,
}

/// "Expand" on the line of the title of a page that is a page of its own: it gives the page the whole window, and
/// "Collapse" gives the list of the pages back.
fn spread_button(ui: &mut Ui, words: &Words, spread: &mut Spread) {
    let button = match spread {
        Spread::BesideList => SpreadButton { mark: ph::ARROWS_OUT, said: key!("settings-expand"), next: Spread::Whole },
        Spread::Whole => {
            SpreadButton { mark: ph::ARROWS_IN, said: key!("settings-collapse"), next: Spread::BesideList }
        }
    };
    let _right = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if ui.button(format!("{}  {}", button.mark, words.say_key(button.said))).clicked() {
            *spread = button.next;
        }
    });
}

/// The button that spreads a page or gives the list back: its mark, its words, what it turns the page to.
struct SpreadButton {
    mark: &'static str,
    said: Key,
    next: Spread,
}
