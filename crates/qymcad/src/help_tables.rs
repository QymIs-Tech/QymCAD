//! THE TABLES THE HELP IS WRITTEN FROM: the keys the program answers, area by area, and what the help writes into its
//! general articles from the program's own tables - the sections of the settings, every key with the rule of Alt, the
//! gestures of the mouse layout chosen for the 3D view and for the sheet of a sketch.
//!
//! The one job owned here is making these tables out of the owners' rows: the general keys are the settings' rows the
//! program answers ([`GeneralAction`]), the keys of a workbench its commands' rows, the sections the settings' own and
//! the workbenches' registered ones, the gestures the view's table of the layout. A list typed into an article would go
//! stale with the first setting or key added; these cannot.

use std::sync::Arc;

use qymcad_help::{
    Article, ArticleId, Block, Cell, Generated, HeadingLevel, HelpLanguage, SectionId as HelpSection, Span, TableRow,
    WorkbenchHelp,
};
use qymcad_phrase::{Arg, Key, LanguageChoice, MessageKey, Phrase, key};
use qymcad_settings::Choice;
use qymcad_settings::hotkeys::{AreaId, HotkeyRow, general_rows};
use qymcad_view::{
    Button, Latch, MiddleClick, Modifier, NavAction, NavRow, NavTable, Press, Sideways, Start, Wheel, nav_table,
    sheet_rows,
};
use qymcad_words::{SystemLocale, Words};

use crate::program::World;
use crate::program::keys::GeneralAction;

/// The article of the settings, which names every section.
const SETTINGS_ARTICLE: &str = "general/07-settings";
/// The article of the keys, which names every key and the rule of Alt.
const HOTKEYS_ARTICLE: &str = "general/10-hotkeys";
/// The article of the view, which names the gestures of the mouse.
const VIEWPORT_ARTICLE: &str = "general/09-viewport";

/// ONE AREA OF THE KEYS: the general one or a workbench's, its caption and its rows in the order declared.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct KeyArea {
    /// The area.
    pub(crate) area: AreaId,
    /// Its caption.
    pub(crate) caption: Phrase,
    /// Its rows.
    pub(crate) rows: Vec<HotkeyRow>,
}

/// THE KEYS THE PROGRAM ANSWERS, area by area: the general rows of the settings the program answers, then every
/// workbench's commands in the order the workbenches registered.
pub(crate) fn key_areas(world: &World) -> Vec<KeyArea> {
    let general: Vec<HotkeyRow> =
        general_rows().into_iter().filter(|row| GeneralAction::of(row.action.action.as_str()).is_some()).collect();
    let mut areas =
        vec![KeyArea { area: AreaId::general(), caption: Phrase::new(key!("hotkeys-area-general")), rows: general }];
    let commands = world.registry.commands().hotkey_rows();
    for bench in world.registry.benches() {
        let id = bench.id();
        let rows: Vec<HotkeyRow> = commands.iter().filter(|row| row.action.area == *id.area()).cloned().collect();
        if rows.is_empty() {
            continue;
        }
        areas.push(KeyArea { area: id.area().clone(), caption: Phrase::of_key(bench.head().name.clone()), rows });
    }
    areas
}

/// Every row of the keys, in one list: what a binding is judged against, so a key of one area is never given to two
/// actions that act together.
pub(crate) fn every_key_row(world: &World) -> Vec<HotkeyRow> {
    key_areas(world).into_iter().flat_map(|area| area.rows).collect()
}

/// The program's own sections of the help, before the workbenches' (Sketch 2, Part 3, Assembly 4): the lessons and
/// the general articles - the window, the tree, the settings, the keys, the view - which belong to no workbench.
const OWN_SECTIONS: [OwnSection; 2] = [
    OwnSection { code: "start", title: key!("help-section-start"), order: 0 },
    OwnSection { code: "general", title: key!("help-section-general"), order: 1 },
];

/// A section of the help the program registers itself.
struct OwnSection {
    code: &'static str,
    title: Key,
    order: u16,
}

/// EVERY SECTION OF THE HELP the window shows: the program's own, then what the workbenches registered.
pub(crate) fn help_sections(world: &World) -> Vec<WorkbenchHelp> {
    let own = OWN_SECTIONS.iter().filter_map(|own| {
        Some(WorkbenchHelp {
            section: HelpSection::new(own.code)?,
            title: MessageKey::Builtin(own.title),
            order: own.order,
        })
    });
    own.chain(world.registry.help().iter().cloned()).collect()
}

/// THE BLOCKS OF AN ARTICLE AS THE HELP SHOWS IT: its text, then what the program writes into it, in the language
/// the help is read in.
pub(crate) fn article_blocks(world: &World, article: &Article<'_>, language: &HelpLanguage) -> Vec<Block> {
    let words = Words::new(
        Arc::clone(&world.catalogue),
        &LanguageChoice::Chosen(language.code().clone()),
        &SystemLocale::of_this_machine(),
        world.words.style(),
    )
    .with_numbers(*world.words.numbers());
    article.blocks_with(&generated(world, &words))
}

/// THE BLOCKS THE HELP WRITES INTO ITS GENERAL ARTICLES, in `words` (the language the help is read in).
pub(crate) fn generated(world: &World, words: &Words) -> Vec<Generated> {
    let mut out = Vec::new();
    if let Some(article) = ArticleId::new(SETTINGS_ARTICLE) {
        out.push(Generated { article, blocks: settings_blocks(world, words) });
    }
    if let Some(article) = ArticleId::new(HOTKEYS_ARTICLE) {
        out.push(Generated { article, blocks: hotkeys_blocks(world, words) });
    }
    if let Some(article) = ArticleId::new(VIEWPORT_ARTICLE) {
        out.push(Generated { article, blocks: mouse_blocks(world, words) });
    }
    out
}

/// A heading of the second or third level.
fn heading(level: HeadingLevel, text: &str) -> Block {
    Block::Heading { level, spans: vec![Span::plain(text)] }
}

/// A paragraph of one run of text.
fn paragraph(text: &str) -> Block {
    Block::Paragraph { spans: vec![Span::plain(text)] }
}

/// A row of a table of the help: what is pressed or done, and what it does.
struct KeyedRow {
    /// The key or the gesture.
    by: Span,
    /// What it does.
    does: Span,
}

impl KeyedRow {
    /// The row of the table.
    fn row(self) -> TableRow {
        TableRow { cells: vec![Cell { spans: vec![self.by] }, Cell { spans: vec![self.does] }] }
    }
}

/// Every page of the settings window, in the order and by the name the window lists it.
fn settings_blocks(world: &World, words: &Words) -> Vec<Block> {
    let mut blocks = vec![heading(HeadingLevel::Two, &words.say_key(key!("help-gen-settings-title")))];
    for page in qymcad_settings::pages(world.store.rows()) {
        let name = match (page.label(), page.owner()) {
            (Some(label), _) => words.say_key(label),
            (None, owner) => world
                .registry
                .settings()
                .iter()
                .find(|owned| Some(owned.bench.settings_code()) == owner)
                .map(|owned| words.say(&Phrase::of_key(owned.item.title.clone())))
                .unwrap_or_default(),
        };
        blocks.push(Block::Bullet { spans: vec![Span::plain(&name)] });
    }
    blocks
}

/// Every key the program answers, area by area, as the person's settings bind it, then the rule of Alt.
fn hotkeys_blocks(world: &World, words: &Words) -> Vec<Block> {
    let keys = &world.store.settings().hotkeys;
    let all = every_key_row(world);
    let mut blocks = vec![heading(HeadingLevel::Two, &words.say_key(key!("help-gen-hotkeys-title")))];
    let head = KeyedRow {
        by: Span::plain(&words.say_key(key!("help-gen-key"))),
        does: Span::plain(&words.say_key(key!("help-gen-does"))),
    }
    .row();
    for area in key_areas(world) {
        blocks.push(heading(HeadingLevel::Three, &words.say(&area.caption)));
        let rows = area
            .rows
            .iter()
            .map(|row| {
                let binding = keys.binding(&all, &row.action);
                let key = if binding.chords().is_empty() {
                    Span::plain(&words.say_key(key!("hotkeys-unbound")))
                } else {
                    Span::code(&words.key_label(&binding.portable()))
                };
                KeyedRow { by: key, does: Span::plain(&words.say(&Phrase::of_key(row.what.clone()))) }.row()
            })
            .collect();
        blocks.push(Block::Table { head: Some(head.clone()), rows });
    }
    for note in [key!("hotkeys-alt-note"), key!("hotkeys-note"), key!("hotkeys-rebind-note")] {
        blocks.push(paragraph(&words.say_key(note)));
    }
    blocks
}

/// The gestures of the layout chosen, in the 3D view and on the sheet of a sketch, and where the layout is chosen.
fn mouse_blocks(world: &World, words: &Words) -> Vec<Block> {
    let layout = world.store.settings().viewport.mouse;
    let table = nav_table(layout);
    let setting = Phrase::new(key!("help-gen-mouse-setting"))
        .with("layout", Arg::Text(words.say_key(layout.label())))
        .with("section", Arg::Text(words.say_key(key!("settings-sec-mouse"))))
        .with("row", Arg::Text(words.say_key(key!("settings-mouse-nav"))));
    let head = KeyedRow {
        by: Span::plain(&words.say_key(key!("help-gen-gesture"))),
        does: Span::plain(&words.say_key(key!("help-gen-does"))),
    }
    .row();
    let mut space: Vec<TableRow> = table.rows.iter().map(|row| nav_row(words, *row)).collect();
    space.extend(extras(&table).into_iter().map(|extra| {
        KeyedRow { by: Span::plain(&words.say_key(extra.gesture)), does: Span::plain(&words.say_key(extra.does)) }.row()
    }));
    let sheet: Vec<TableRow> = sheet_rows(&table).into_iter().map(|row| nav_row(words, row)).collect();
    vec![
        heading(HeadingLevel::Two, &words.say_key(key!("help-gen-mouse-title"))),
        paragraph(&words.say(&setting)),
        Block::Table { head: Some(head.clone()), rows: space },
        heading(HeadingLevel::Two, &words.say_key(key!("help-gen-mouse-sheet-title"))),
        Block::Table { head: Some(head), rows: sheet },
    ]
}

/// A gesture of the layout that is no row of its table: the wheel, a sideways zoom, the middle click, a latch.
struct Extra {
    gesture: Key,
    does: Key,
}

/// What the layout does besides its rows, each as the gesture and what it does. A bare click that takes what is under
/// it is the ordinary way of every program and is not listed.
fn extras(table: &NavTable) -> Vec<Extra> {
    let zoom = action_key(NavAction::Zoom);
    let mut out = Vec::new();
    match table.wheel {
        Wheel::Zooms => out.push(Extra { gesture: key!("help-mouse-wheel"), does: zoom }),
        Wheel::Ignored => {}
    }
    match table.sideways {
        Sideways::Zooms => out.push(Extra { gesture: key!("help-mouse-sideways"), does: zoom }),
        Sideways::Ignored => {}
    }
    match table.middle_click {
        MiddleClick::LooksAtPoint => {
            out.push(Extra { gesture: key!("help-mouse-middle-click"), does: key!("help-nav-look-at") });
        }
        MiddleClick::Nothing => {}
    }
    match table.latch {
        Latch::HoldToPan => {
            out.push(Extra { gesture: key!("help-mouse-hold-left"), does: action_key(NavAction::Pan) });
        }
        Latch::MiddleClickZooms => out.push(Extra { gesture: key!("help-mouse-middle-latch"), does: zoom }),
        Latch::None => {}
    }
    out
}

/// The words of a row of a layout: its modifiers, its buttons and where it begins, then what it does.
fn nav_row(words: &Words, row: NavRow) -> TableRow {
    let mut parts: Vec<String> = Vec::new();
    for named in MODIFIERS {
        if row.gesture.mods.has(named.modifier) {
            parts.push(words.say_key(named.words));
        }
    }
    match row.gesture.press {
        Press::AnyButton => parts.push(words.say_key(key!("help-mouse-any"))),
        Press::NoButton => parts.push(words.say_key(key!("help-mouse-none"))),
        Press::Buttons(buttons) => {
            for named in BUTTONS {
                if buttons.has(named.button) {
                    parts.push(words.say_key(named.words));
                }
            }
        }
    }
    let mut gesture = parts.join(" + ");
    match row.start {
        Start::Anywhere => {}
        Start::OnModel => gesture = format!("{gesture}, {}", words.say_key(key!("help-mouse-from-model"))),
        Start::EmptySpace => gesture = format!("{gesture}, {}", words.say_key(key!("help-mouse-from-empty"))),
    }
    KeyedRow { by: Span::plain(&gesture), does: Span::plain(&words.say_key(action_key(row.action))) }.row()
}

/// A modifier with its words.
struct NamedModifier {
    modifier: Modifier,
    words: Key,
}

/// A button with its words.
struct NamedButton {
    button: Button,
    words: Key,
}

/// The modifiers in the order a gesture names them.
const MODIFIERS: [NamedModifier; 3] = [
    NamedModifier { modifier: Modifier::Ctrl, words: key!("help-mouse-ctrl") },
    NamedModifier { modifier: Modifier::Shift, words: key!("help-mouse-shift") },
    NamedModifier { modifier: Modifier::Alt, words: key!("help-mouse-alt") },
];

/// The buttons in the order a gesture names them.
const BUTTONS: [NamedButton; 3] = [
    NamedButton { button: Button::Left, words: key!("help-mouse-left") },
    NamedButton { button: Button::Middle, words: key!("help-mouse-middle") },
    NamedButton { button: Button::Right, words: key!("help-mouse-right") },
];

/// The words of what a gesture does.
pub(crate) fn action_key(action: NavAction) -> Key {
    match action {
        NavAction::Orbit => key!("help-nav-orbit"),
        NavAction::Pan => key!("help-nav-pan"),
        NavAction::Zoom => key!("help-nav-zoom"),
        NavAction::Tilt => key!("help-nav-tilt"),
        NavAction::TakePart => key!("help-nav-take-part"),
        NavAction::Frame => key!("help-nav-frame"),
    }
}
