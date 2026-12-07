//! The help written from the program's own tables, checked in every language of the catalogue: the reference of the
//! keys lists every action the program answers and nothing else; the general articles name every section of the
//! settings, every area of the keys and the rule of Alt; the article of the view names every gesture of the mouse
//! layout chosen, for the 3D view and for the sheet, and says the layout is a setting - for every layout. A key changed
//! in the reference is the key the program answers, and its reset brings the old one back.

use std::collections::BTreeMap;

use qymcad::harness::{CommandSeen, Harness, KeyRowSeen};
use qymcad_help::{ArticleId, Block, Cell, TableRow};
use qymcad_home::Home;
use qymcad_phrase::{Key, Phrase, key};
use qymcad_settings::hotkeys::general_rows;
use qymcad_settings::{Choice, FieldId, MouseNav, SettingValue, SettingsChange, SettingsStore, pages};
use qymcad_tool::Runs;
use qymcad_view::{Button, Modifier, NavAction, NavRow, Press, nav_table, sheet_rows};
use std::sync::Arc;

use qymcad_phrase::LanguageChoice;
use qymcad_words::{Catalogue, KeyStyle, SystemLocale, Words};

use crate::hand::{CheckHome, click_at, empty_home, frame, frames, middle, start_on, type_text};

/// Every language the catalogue speaks.
fn languages() -> Vec<String> {
    Catalogue::embedded().languages().into_iter().map(|entry| entry.code.as_str().to_owned()).collect()
}

/// The program started on `home` taken to speak `language`, settled.
fn started(home: &CheckHome, language: &str) -> Harness {
    let mut start = start_on(home);
    language.clone_into(&mut start.locale);
    let mut harness = Harness::start(start).expect("the program starts");
    let _settled = harness.settle(120);
    harness
}

/// The text of a cell.
fn text_of(cell: &Cell) -> String {
    cell.spans.iter().map(|span| span.text.as_str()).collect()
}

/// The texts of the cells of a row.
fn cells(row: &TableRow) -> Vec<String> {
    row.cells.iter().map(text_of).collect()
}

/// Every text an article shows: its headings, paragraphs, items and cells.
fn texts(blocks: &[Block]) -> Vec<String> {
    let mut out = Vec::new();
    for block in blocks {
        match block {
            Block::Heading { spans, .. }
            | Block::Paragraph { spans }
            | Block::Bullet { spans }
            | Block::Numbered { spans, .. }
            | Block::Quote { spans } => out.push(spans.iter().map(|span| span.text.as_str()).collect()),
            Block::Table { head, rows } => {
                out.extend(head.iter().chain(rows).flat_map(cells));
            }
            Block::Code { text } => out.push(text.clone()),
            Block::Rule | Block::Image { .. } => {}
        }
    }
    out
}

/// The tables of an article, in order.
fn tables(blocks: &[Block]) -> Vec<Vec<TableRow>> {
    blocks
        .iter()
        .filter_map(|block| if let Block::Table { rows, .. } = block { Some(rows.clone()) } else { None })
        .collect()
}

/// The blocks of an article of the help as the program shows it.
fn article(harness: &Harness, id: &str) -> Vec<Block> {
    harness.help_article(&ArticleId::new(id).expect("an article id")).expect("the help holds the article")
}

/// A widget whose words end with `words`: a menu item carries its icon before them.
fn ending_with(harness: &Harness, words: &str) -> Option<qymcad::harness::SeenNode> {
    harness.seen().nodes.iter().find(|node| node.label.as_deref().is_some_and(|label| label.ends_with(words))).cloned()
}

/// Whether a widget shows `words`: a button or an item names them, a text holds them as its value.
fn on_screen(harness: &Harness, words: &str) -> bool {
    harness.seen().nodes.iter().any(|node| node.label.as_deref() == Some(words) || node.value.as_deref() == Some(words))
}

/// The widget showing `words`, as its name or as its text.
fn shown_node(harness: &Harness, words: &str) -> Option<qymcad::harness::SeenNode> {
    harness
        .seen()
        .nodes
        .iter()
        .find(|node| {
            node.bounds.is_some() && (node.label.as_deref() == Some(words) || node.value.as_deref() == Some(words))
        })
        .cloned()
}

/// Open the reference of the keys as a person does: Windows -> Settings, then the page of the keyboard.
fn open_reference(harness: &mut Harness) {
    let windows = harness.say(&Phrase::new(key!("menu-windows")));
    let menu = harness.seen().labelled(&windows).cloned().expect("the menu of the windows is on screen");
    click_at(harness, middle(&menu));
    let item_words = harness.say(&Phrase::new(key!("win-settings")));
    let item = ending_with(harness, &item_words).expect("the menu of the windows has the settings");
    click_at(harness, middle(&item));
    frames(harness, 4);
    assert!(harness.dialog_open("settings"), "the item opened the settings");
    let page_words = harness.say(&Phrase::new(key!("settings-sec-keyboard")));
    let page = ending_with(harness, &page_words).expect("the settings list the page of the keyboard");
    click_at(harness, middle(&page));
    frames(harness, 4);
    let hint = harness.say(&Phrase::new(key!("hotkeys-filter-hint")));
    assert!(harness.seen().labelled(&hint).is_some(), "the settings opened on the page of the keys");
}

/// The words of the catalogue in the language the help is read in, which the help writes its tables in.
fn help_words(harness: &Harness) -> Words {
    let code = harness.help_language().expect("a running program reads its help in a language");
    Words::new(
        Arc::new(Catalogue::embedded()),
        &LanguageChoice::Chosen(code),
        &SystemLocale::stand_in("en"),
        KeyStyle::native(),
    )
}

/// The blocks of an article that the program wrote after the heading `title`.
fn after(blocks: &[Block], title: &str) -> Vec<Block> {
    let at = blocks
        .iter()
        .position(|block| matches!(block, Block::Heading { spans, .. } if spans.iter().map(|span| span.text.as_str()).collect::<String>() == title));
    at.map_or_else(Vec::new, |at| blocks[at..].to_vec())
}

/// How many times each text stands in `texts`.
fn counted(texts: impl IntoIterator<Item = String>) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    for text in texts {
        *out.entry(text).or_insert(0) += 1;
    }
    out
}

#[test]
fn every_handled_action_is_a_row_of_the_reference_and_every_row_is_handled_in_every_language() {
    let mut problems: Vec<String> = Vec::new();
    for language in languages() {
        let home = empty_home();
        let mut harness = started(&home, &language);
        let reference: Vec<KeyRowSeen> = harness.key_reference();
        let handled = harness.general_actions();
        let general: Vec<String> = general_rows().iter().map(|row| row.action.action.as_str().to_owned()).collect();
        for code in &general {
            if !handled.contains(code) {
                problems
                    .push(format!("{language}: the general key `{code}` is in the settings and nothing answers it"));
            }
        }
        for code in &handled {
            if !general.contains(code) {
                problems.push(format!("{language}: the program answers `{code}` and no row of the keys names it"));
            }
        }
        let general_shown: Vec<String> = reference
            .iter()
            .filter(|row| row.action.area.as_str() == "general")
            .map(|row| row.action.action.as_str().to_owned())
            .collect();
        if general_shown != general {
            problems.push(format!("{language}: the general rows shown {general_shown:?}, answered {general:?}"));
        }
        let commands: Vec<CommandSeen> = harness.commands();
        let shown =
            counted(reference.iter().filter(|row| row.action.area.as_str() != "general").map(|row| row.what.clone()));
        let registered = counted(commands.iter().map(|command| command.name.clone()));
        if shown != registered {
            problems.push(format!("{language}: the rows of the workbenches differ from their commands"));
        }
        open_reference(&mut harness);
        for row in &reference {
            if !on_screen(&harness, &row.what) {
                problems.push(format!("{language}: the reference does not show \"{}\"", row.what));
            }
            if !row.key.is_empty() && !on_screen(&harness, &row.key) {
                problems.push(format!("{language}: the key {} of \"{}\" is not shown", row.key, row.what));
            }
        }
        let alt = harness.say(&Phrase::new(key!("hotkeys-alt-note")));
        if !on_screen(&harness, &alt) {
            problems.push(format!("{language}: the reference does not state the rule of Alt"));
        }
        harness.quit();
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn the_general_help_names_every_settings_section_every_key_area_and_the_alt_rule_in_every_language() {
    let mut problems: Vec<String> = Vec::new();
    for language in languages() {
        let home = empty_home();
        let harness = started(&home, &language);
        let words = help_words(&harness);
        let say = |key: Key| words.say(&Phrase::new(key));
        let settings = texts(&after(&article(&harness, "general/07-settings"), &say(key!("help-gen-settings-title"))));
        let own = pages(&[]);
        for page in &own {
            let label = say(page.label().expect("an own page has a label"));
            if !settings.contains(&label) {
                problems.push(format!("{language}: the settings article does not name the page \"{label}\""));
            }
        }
        if settings.len() <= own.len() + 1 {
            problems.push(format!("{language}: the settings article names no section of a workbench"));
        }
        let keys = after(&article(&harness, "general/10-hotkeys"), &say(key!("help-gen-hotkeys-title")));
        let written = texts(&keys);
        let reference = harness.key_reference();
        let areas: Vec<String> = counted(reference.iter().map(|row| row.area.clone())).keys().cloned().collect();
        let rows: usize = tables(&keys).iter().map(Vec::len).sum();
        if rows != reference.len() {
            problems.push(format!("{language}: the article lists {rows} keys, the reference {}", reference.len()));
        }
        if tables(&keys).len() != areas.len() {
            problems.push(format!(
                "{language}: the article has {} tables of keys for {} areas",
                tables(&keys).len(),
                areas.len()
            ));
        }
        let alt = say(key!("hotkeys-alt-note"));
        if !written.contains(&alt) {
            problems.push(format!("{language}: the article of the keys does not state the rule of Alt"));
        }
        for row in &reference {
            let key_cell = if row.key.is_empty() { say(key!("hotkeys-unbound")) } else { row.key.clone() };
            if !written.contains(&key_cell) {
                problems.push(format!("{language}: the article of the keys does not name the key {key_cell}"));
            }
        }
        harness.quit();
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// A modifier with the key of its words.
struct NamedModifier {
    modifier: Modifier,
    words: Key,
}

/// A button with the key of its words.
struct NamedButton {
    button: Button,
    words: Key,
}

/// The modifiers a gesture names.
const MODIFIERS: [NamedModifier; 3] = [
    NamedModifier { modifier: Modifier::Ctrl, words: key!("help-mouse-ctrl") },
    NamedModifier { modifier: Modifier::Shift, words: key!("help-mouse-shift") },
    NamedModifier { modifier: Modifier::Alt, words: key!("help-mouse-alt") },
];

/// The buttons a gesture names.
const BUTTONS: [NamedButton; 3] = [
    NamedButton { button: Button::Left, words: key!("help-mouse-left") },
    NamedButton { button: Button::Middle, words: key!("help-mouse-middle") },
    NamedButton { button: Button::Right, words: key!("help-mouse-right") },
];

/// The words of a button and of a modifier in a gesture, as the help names them.
fn gesture_words(harness: &Harness, row: NavRow) -> Vec<String> {
    let mut words = Vec::new();
    for named in MODIFIERS {
        if row.gesture.mods.has(named.modifier) {
            words.push(harness.say(&Phrase::new(named.words)));
        }
    }
    match row.gesture.press {
        Press::AnyButton => words.push(harness.say(&Phrase::new(key!("help-mouse-any")))),
        Press::NoButton => words.push(harness.say(&Phrase::new(key!("help-mouse-none")))),
        Press::Buttons(buttons) => {
            for named in BUTTONS {
                if buttons.has(named.button) {
                    words.push(harness.say(&Phrase::new(named.words)));
                }
            }
        }
    }
    words
}

/// The words of what a gesture does.
fn action_words(harness: &Harness, action: NavAction) -> String {
    let key = match action {
        NavAction::Orbit => key!("help-nav-orbit"),
        NavAction::Pan => key!("help-nav-pan"),
        NavAction::Zoom => key!("help-nav-zoom"),
        NavAction::Tilt => key!("help-nav-tilt"),
        NavAction::TakePart => key!("help-nav-take-part"),
        NavAction::Frame => key!("help-nav-frame"),
    };
    harness.say(&Phrase::new(key))
}

/// Whether every row of `wanted` stands in `table`, each by a row of its own naming its buttons and modifiers and
/// what it does; the problems found otherwise.
fn rows_named(harness: &Harness, wanted: &[NavRow], table: &[TableRow], place: &str) -> Vec<String> {
    let mut free: Vec<Vec<String>> = table.iter().map(cells).collect();
    let mut problems = Vec::new();
    for row in wanted {
        let words = gesture_words(harness, *row);
        let does = action_words(harness, row.action);
        let found = free.iter().position(|cells| {
            cells.len() == 2 && cells[1] == does && words.iter().all(|word| cells[0].contains(word.as_str()))
        });
        match found {
            Some(at) => {
                let _taken = free.remove(at);
            }
            None => problems.push(format!("{place}: {row:?} is not in the help")),
        }
    }
    problems
}

#[test]
fn the_mouse_help_names_every_gesture_of_every_layout_for_the_view_and_the_sheet_and_says_it_is_a_setting() {
    let mut problems: Vec<String> = Vec::new();
    for layout in MouseNav::ALL {
        let home = empty_home();
        let mut store = SettingsStore::open(Home::under(home.path())).store;
        let chosen = SettingsChange { field: FieldId::Mouse, value: SettingValue::Choice(layout.code().to_owned()) };
        let _applied = store.apply(chosen).expect("the layout is a setting");
        let harness = started(&home, "en");
        assert_eq!(harness.settings().map(|settings| settings.viewport.mouse), Some(*layout), "the layout was kept");
        let blocks = article(&harness, "general/09-viewport");
        let found = tables(&blocks);
        let [.., space, sheet] = found.as_slice() else {
            problems.push(format!("{layout:?}: the article of the view has no tables of the mouse"));
            continue;
        };
        let table = nav_table(*layout);
        problems.extend(rows_named(&harness, &table.rows, space, &format!("{layout:?} in the 3D view")));
        problems.extend(rows_named(&harness, &sheet_rows(&table), sheet, &format!("{layout:?} on the sheet")));
        if sheet.len() != sheet_rows(&table).len() {
            problems.push(format!(
                "{layout:?}: the sheet lists {} gestures, the layout {}",
                sheet.len(),
                sheet_rows(&table).len()
            ));
        }
        let written = texts(&blocks);
        let setting = [
            harness.say(&Phrase::new(layout.label())),
            harness.say(&Phrase::new(key!("settings-mouse-nav"))),
            harness.say(&Phrase::new(key!("settings-sec-mouse"))),
        ];
        if !written.iter().any(|text| setting.iter().all(|word| text.contains(word.as_str()))) {
            problems.push(format!("{layout:?}: the help does not say the layout is a setting"));
        }
        harness.quit();
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// A command that takes a tool, with its row of the reference.
struct ToolByKey {
    command: CommandSeen,
    row: KeyRowSeen,
}

/// The command a key of the workbench worked in takes a tool by, and its row of the reference.
fn a_tool_by_key(harness: &Harness) -> ToolByKey {
    let bench = harness.bench().expect("a workbench is worked in at start");
    let reference = harness.key_reference();
    let names = counted(reference.iter().map(|row| row.what.clone()));
    let commands = harness.commands();
    reference
        .iter()
        .filter(|row| !row.key.is_empty() && names.get(&row.what) == Some(&1))
        .find_map(|row| {
            let command = commands
                .iter()
                .find(|command| {
                    command.bench == bench && command.name == row.what && matches!(command.runs, Runs::Tool(_))
                })?
                .clone();
            Some(ToolByKey { command, row: row.clone() })
        })
        .expect("a tool of the workbench worked in has a key")
}

/// The tool in hand.
fn in_hand(harness: &Harness) -> Option<qymcad_tool::ToolId> {
    harness.held(|view| view.spec.id.clone())
}

/// A key pressed and let go in one frame.
fn press(harness: &mut Harness, key: egui::Key) {
    let event = |pressed| egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    frame(harness, vec![event(true), event(false)]);
    let _settled = harness.settle(10);
}

/// The widget nearest down the screen to `beside` among those named `label`.
fn nearest(harness: &Harness, label: &str, beside: &qymcad::harness::SeenNode) -> Option<qymcad::harness::SeenNode> {
    let y = middle(beside).y;
    harness
        .seen()
        .nodes
        .iter()
        .filter(|node| node.label.as_deref() == Some(label) && node.bounds.is_some())
        .min_by(|a, b| (middle(a).y - y).abs().total_cmp(&(middle(b).y - y).abs()))
        .cloned()
}

#[test]
fn a_key_changed_in_the_reference_is_the_key_the_program_answers_and_its_reset_brings_the_old_one_back() {
    let home = empty_home();
    let mut harness = started(&home, "en");
    let ToolByKey { command, row } = a_tool_by_key(&harness);
    let Runs::Tool(run) = &command.runs else { panic!("the command takes a tool") };
    let taken = |harness: &Harness| in_hand(harness).as_ref() == Some(&run.tool);
    let free_key = [egui::Key::F9, egui::Key::F8, egui::Key::F7, egui::Key::F6]
        .into_iter()
        .find(|candidate| {
            let label = format!("{candidate:?}");
            harness.key_reference().iter().all(|row| row.key != label)
        })
        .expect("a function key no action holds");
    open_reference(&mut harness);
    let hint = harness.say(&Phrase::new(key!("hotkeys-filter-hint")));
    let filter = harness.seen().labelled(&hint).cloned().expect("the filter of the reference is on screen");
    click_at(&mut harness, middle(&filter));
    type_text(&mut harness, &row.what);
    frames(&mut harness, 2);
    let what = shown_node(&harness, &row.what).expect("the row of the tool is shown");
    let button = nearest(&harness, &row.key, &what).expect("the key of the row is a button");
    click_at(&mut harness, middle(&button));
    frames(&mut harness, 2);
    assert!(on_screen(&harness, &harness.say(&Phrase::new(key!("hotkeys-press")))), "the reference waits for a key");
    press(&mut harness, free_key);
    frames(&mut harness, 2);
    let now = harness.key_reference().into_iter().find(|seen| seen.action == row.action).expect("the row stays");
    assert_eq!(now.key, format!("{free_key:?}"), "the key pressed in the reference is the row's key now");
    assert!(harness.settings().is_some_and(|settings| !settings.hotkeys.changed().is_empty()), "the settings keep it");
    let _closed = harness.frame(egui::RawInput::default());
    press(&mut harness, free_key);
    assert!(taken(&harness), "the new key takes {}", command.name);
    press(&mut harness, egui::Key::Escape);
    press(&mut harness, egui::Key::Escape);
    let what = shown_node(&harness, &row.what).expect("the row of the tool is shown");
    let reset =
        nearest(&harness, egui_phosphor::regular::ARROW_COUNTER_CLOCKWISE, &what).expect("a changed row can be reset");
    click_at(&mut harness, middle(&reset));
    frames(&mut harness, 2);
    let back = harness.key_reference().into_iter().find(|seen| seen.action == row.action).expect("the row stays");
    assert_eq!(back.key, row.key, "the reset brings the factory key back");
    assert!(harness.settings().is_some_and(|settings| settings.hotkeys.changed().is_empty()), "nothing is changed now");
    harness.quit();
}
