//! THE MENU: the program's own menus - the document's files, the history and the clipboard, the view, the help - and
//! every command of the workbench worked in that the registry places in a menu, under the menu its path names. Each
//! item answers the request of its door; the commands run through the registry like every other door of a command.

use egui_phosphor::regular as ph;
use qymcad_ops::ClipHow;
use qymcad_phrase::{Arg, Key, MessageKey, Phrase, key};
use qymcad_shell::{Panel, PanelView};
use qymcad_tool::{CommandId, CommandPlace, Live, MenuDoes, MenuItem, Origin};
use qymcad_ui::glyph_words;
use qymcad_view::{CameraChange, StandardView, TURN_TIME};
use qymcad_words::Words;

use super::file_menu::{file_menu, panels_menu, windows_menu};
use crate::ask::{Ask, CommandAsk, HistoryMove, Opening};
use crate::program::Program;
use crate::program::keys::{GeneralAction, general_key};
use qymcad_home::ResourceId;
use qymcad_scheme::Brightness;
use qymcad_settings::{FieldId, SettingValue, SettingsChange};
use qymcad_tool::Lit;
use qymcad_ui::SettingsAsk;

/// THE MENU BAR.
#[derive(Default)]
pub(crate) struct MenuBar;

impl Panel<Ask> for MenuBar {
    fn fill(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> Vec<Ask> {
        let Some(program) = Program::of(view) else { return Vec::new() };
        let words = &program.world.words;
        let mut asks = Vec::new();
        let mut placed = placed_commands(program);
        // a workbench's commands placed under a menu of the program's own stand in it, never in a second menu of the
        // same name
        let file = take_placed(&mut placed, key!("menu-file"));
        let edit = take_placed(&mut placed, key!("menu-edit"));
        let view = take_placed(&mut placed, key!("menu-view"));
        super::menu_walk::hand_over(ui.ctx());
        let mut titles = Vec::new();
        let _bar = egui::MenuBar::new().ui(ui, |ui| {
            let file_title = ui.menu_button(words.say_key(key!("menu-file")), |ui| {
                file_menu(ui, program, &mut asks);
                placed_items(ui, program, &file, &mut asks);
            });
            titles.push(file_title.response);
            let edit_title = ui.menu_button(words.say_key(key!("menu-edit")), |ui| {
                edit_menu(ui, program, &mut asks);
                placed_items(ui, program, &edit, &mut asks);
            });
            titles.push(edit_title.response);
            let view_title = ui.menu_button(words.say_key(key!("menu-view")), |ui| {
                view_menu(ui, program, &mut asks);
                panels_menu(ui, program, &mut asks);
                scheme_items(ui, program, &mut asks);
                placed_items(ui, program, &view, &mut asks);
            });
            titles.push(view_title.response);
            for menu in placed {
                let caption = words.say(&Phrase::of_key(menu.title));
                let bench = ui.menu_button(caption, |ui| {
                    for command in &menu.commands {
                        command_item(ui, program, command, &mut asks);
                    }
                });
                titles.push(bench.response);
            }
            let windows =
                ui.menu_button(words.say_key(key!("menu-windows")), |ui| windows_menu(ui, program, &mut asks));
            titles.push(windows.response);
            let help = ui.menu_button(words.say_key(key!("menu-help")), |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                item(
                    ui,
                    glyph_words(ph::BOOK_OPEN, &words.say_key(key!("help-title"))),
                    Ask::Open(Opening::Help),
                    &mut asks,
                );
                ui.separator();
                item(
                    ui,
                    glyph_words(ph::KEYBOARD, &words.say_key(key!("help-hotkeys"))),
                    Ask::Open(Opening::Hotkeys),
                    &mut asks,
                );
                // CHECK FOR UPDATES: by hand it asks always, even with the check at start switched off - pressing it
                // is the asking. Absent where it cannot work: inside a Flatpak, and in a build with no release tag.
                if program.world.updates.offered() {
                    item(
                        ui,
                        glyph_words(ph::ARROW_CLOCKWISE, &words.say_key(key!("help-check-updates"))),
                        Ask::Open(Opening::Updates),
                        &mut asks,
                    );
                }
                item(
                    ui,
                    glyph_words(ph::BUG, &words.say_key(key!("help-report"))),
                    Ask::Open(Opening::Report),
                    &mut asks,
                );
                item(
                    ui,
                    glyph_words(ph::INFO, &words.say_key(key!("help-about"))),
                    Ask::Open(Opening::About),
                    &mut asks,
                );
                item(
                    ui,
                    glyph_words(ph::HEART, &words.say_key(key!("help-support"))),
                    Ask::Open(Opening::Support),
                    &mut asks,
                );
            });
            titles.push(help.response);
            // the file of the document at the right end of the bar, as the released bar named it
            let file = program
                .world
                .session
                .read()
                .file()
                .path
                .as_ref()
                .and_then(|path| path.file_name())
                .map(|name| name.to_string_lossy().into_owned());
            if let Some(name) = file {
                let _file = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                    ui.label(egui::RichText::new(format!("{} {name}", ph::FILE)).weak());
                });
            }
        });
        super::menu_walk::keep_titles(ui.ctx(), &titles);
        asks
    }
}

/// The menu of the history and the clipboard: undo and redo name the step they take.
fn edit_menu(ui: &mut egui::Ui, program: &Program, asks: &mut Vec<Ask>) {
    let words = &program.world.words;
    let names = program.world.session.read().names();
    // the names stand the next first: the item names the step it takes
    let step = |names: &[qymcad_doc::OpName], plain: Key, named: Key| match names.first() {
        Some(next) => words.say(&Phrase::new(named).with("what", Arg::Phrase(Box::new(next.phrase.clone())))),
        None => words.say_key(plain),
    };
    let undo = step(&names.undo, key!("menu-undo"), key!("menu-undo-named"));
    let redo = step(&names.redo, key!("menu-redo"), key!("menu-redo-named"));
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
    let enabled = Enabled::from;
    let undo = KeyedItem {
        label: format!("{}  {undo}", ph::ARROW_COUNTER_CLOCKWISE),
        key: general_key(program, GeneralAction::Undo),
    };
    keyed_item_when(ui, enabled(!names.undo.is_empty()), undo, Some(Ask::History(HistoryMove::Undo)), asks);
    let redo =
        KeyedItem { label: format!("{}  {redo}", ph::ARROW_CLOCKWISE), key: general_key(program, GeneralAction::Redo) };
    keyed_item_when(ui, enabled(!names.redo.is_empty()), redo, Some(Ask::History(HistoryMove::Redo)), asks);
    ui.separator();
    let copy = Program::clip_ask(&program.world, ClipHow::Copy, Origin::Button);
    let cut = Program::clip_ask(&program.world, ClipHow::Move, Origin::Button);
    let copy_item = KeyedItem {
        label: glyph_words(ph::COPY, &words.say_key(key!("menu-copy"))),
        key: general_key(program, GeneralAction::Copy),
    };
    let before = asks.len();
    keyed_item_when(ui, enabled(copy.is_some()), copy_item, copy, asks);
    let cut_item = KeyedItem {
        label: glyph_words(ph::SCISSORS, &words.say_key(key!("menu-cut"))),
        key: general_key(program, GeneralAction::Cut),
    };
    keyed_item_when(ui, enabled(cut.is_some()), cut_item, cut, asks);
    if asks.len() > before {
        crate::program::keys::mark_clipboard(ui.ctx());
    }
    let paste = KeyedItem {
        label: glyph_words(ph::CLIPBOARD, &words.say_key(key!("win-insert"))),
        key: general_key(program, GeneralAction::Paste),
    };
    let clip = program.world.session.read().clipboard().is_some();
    keyed_item_when(ui, enabled(clip), paste, Some(Ask::Paste), asks);
    ui.separator();
    // REBUILD EVERYTHING. The file stores finished geometry and opening it computes nothing anew: a part built by an
    // older kernel stays as it was until every node is built again. Reported behaviour: a thread profile was fixed,
    // the program restarted, and the same ragged part appeared - nobody had recomputed it.
    let nodes = program.world.session.read().doc().timeline().in_order().next().is_some();
    let rebuild = ui
        .add_enabled(nodes, egui::Button::new(glyph_words(ph::ARROWS_CLOCKWISE, &words.say_key(key!("menu-rebuild")))))
        .on_hover_text(words.say_key(key!("menu-rebuild-hint")));
    if rebuild.clicked() {
        asks.push(Ask::RebuildEverything);
        ui.close();
    }
}

/// The menu of the view: "3D orbit", the whole model framed, "Turn view" while a sketch's sheet is shown, the view
/// from the corner. The six square views are the
/// cube's in the corner of the 3D view: their words are the cube's face labels, in capitals, which a menu does not
/// shout. "3D orbit" ticks the 3D view in front of the flat sheet of a sketch open, the sketch staying open, as the
/// released item turned the sketch's view into 3D and back; with no sketch open the view is 3D and the tick stands
/// on, greyed: there is no flat view outside a sketch.
fn view_menu(ui: &mut egui::Ui, program: &Program, asks: &mut Vec<Ask>) {
    let words = &program.world.words;
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
    let in_space = matches!(program.world.session.read().view().view, qymcad_view::View::Space(_));
    let sketch_open = program.world.sketch().is_some();
    let mut ticked = in_space || !sketch_open;
    let words_3d = glyph_words(ph::CUBE, &words.say_key(key!("menu-orbit3d")));
    let tick = ui.add_enabled(sketch_open, egui::Checkbox::new(&mut ticked, words_3d));
    if tick.clicked() {
        asks.push(Ask::Orbit3d(if ticked { Lit::On } else { Lit::Off }));
    }
    item(ui, glyph_words(ph::CORNERS_OUT, &words.say_key(key!("menu-fit-view"))), Ask::Fit, asks);
    if let Some(turn) = crate::panels::bars::sheet_turned(program) {
        item(ui, crate::panels::bars::turn_words(words), turn, asks);
    }
    item(
        ui,
        glyph_words(ph::CUBE, &words.say_key(key!("view-home-done"))),
        Ask::View(CameraChange::TurnTo { view: StandardView::Home, over: TURN_TIME }),
        asks,
    );
}

/// A menu of commands the registry places under one title.
struct PlacedMenu {
    title: MessageKey,
    commands: Vec<CommandId>,
}

/// The commands of the workbench worked in that the registry places in a menu, by the first word of their path, in
/// the order the registry lists them.
fn placed_commands(program: &Program) -> Vec<PlacedMenu> {
    let mut menus: Vec<PlacedMenu> = Vec::new();
    let Some(bench) = program.world.active_bench() else { return menus };
    for row in program.world.registry.commands().rows().filter(|row| row.id.bench == bench) {
        for place in &row.places {
            if let CommandPlace::Menu(path) = place
                && let Some(first) = path.path.first()
            {
                match menus.iter_mut().find(|menu| menu.title == *first) {
                    Some(menu) => menu.commands.push(row.id.clone()),
                    None => menus.push(PlacedMenu { title: first.clone(), commands: vec![row.id.clone()] }),
                }
            }
        }
    }
    menus
}

/// The commands placed under the program's own menu `title`, taken out of `placed`.
fn take_placed(placed: &mut Vec<PlacedMenu>, title: Key) -> Vec<CommandId> {
    let own = MessageKey::Builtin(title);
    let mut taken = Vec::new();
    placed.retain_mut(|menu| {
        if menu.title == own {
            taken.append(&mut menu.commands);
            false
        } else {
            true
        }
    });
    taken
}

/// The commands a workbench placed under a menu of the program's own, after a line.
fn placed_items(ui: &mut egui::Ui, program: &Program, commands: &[CommandId], asks: &mut Vec<Ask>) {
    if commands.is_empty() {
        return;
    }
    ui.separator();
    for command in commands {
        command_item(ui, program, command, asks);
    }
}

/// A command as an item of a menu: its name, lit while its tool is in hand; faded while it has nothing to work on, why
/// under the pointer, its press saying the same.
pub(crate) fn command_item(ui: &mut egui::Ui, program: &Program, command: &CommandId, asks: &mut Vec<Ask>) {
    let Some(row) = program.world.registry.commands().row(command) else { return };
    let words = &program.world.words;
    let name = words.say(&Phrase::of_key(row.name.clone()));
    let switches = program.world.path_switches();
    let holding = crate::program::tool::held_records(&program.hand.tools);
    let lit = program.lit(command, &switches);
    let lacks = program.lacks(command, &crate::program::tool::ViewsOf { holding: &holding, switches: &switches }, lit);
    let item = egui::Button::selectable(lit == Lit::On, name);
    let response = match &lacks {
        Some(why) => qymcad_ui::faded(ui, |ui| ui.add(item)).on_hover_text(words.say(&why.phrase)),
        None => ui.add(item),
    };
    if response.clicked() {
        asks.push(Ask::Command(CommandAsk { command: command.clone(), origin: Origin::Menu }));
        ui.close();
    }
}

/// An item of a menu: clicked, it answers `ask` and the menu closes.
pub(crate) fn item(ui: &mut egui::Ui, label: String, ask: Ask, asks: &mut Vec<Ask>) {
    if ui.button(label).clicked() {
        asks.push(ask);
        ui.close();
    }
}

/// Whether a menu over the window stays open after a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MenuStays {
    /// It stays.
    Open,
    /// An item was chosen or the person clicked elsewhere.
    Closes,
}

/// Whether a menu over the window opened in this frame: the click that opened it is no click elsewhere. Reported
/// behaviour: the menu closed in the very frame its right click opened it, taken for a click beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MenuAge {
    /// It opened in this frame.
    OpenedNow,
    /// It stood before.
    Standing,
}

/// What a frame of a menu over the window answered.
pub(crate) struct MenuAnswer {
    pub(crate) menu: MenuStays,
    pub(crate) asks: Vec<Ask>,
}

/// Where and how a menu over the window is shown.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MenuShown {
    /// What tells it from the other menus of the window.
    pub(crate) id: &'static str,
    /// Its corner: where the pointer was.
    pub(crate) at: egui::Pos2,
    /// Whether it opened in this frame.
    pub(crate) age: MenuAge,
}

/// A MENU OVER THE WINDOW, at the pointer whose right button asked it - over the view, on an item of a list: the items
/// `fill` lays, until one is chosen or the person clicks elsewhere.
pub(crate) fn menu_at(ui: &egui::Ui, shown: MenuShown, fill: impl FnOnce(&mut egui::Ui, &mut Vec<Ask>)) -> MenuAnswer {
    let mut asks = Vec::new();
    let frame = ui.ctx().cumulative_frame_nr();
    ui.ctx().data_mut(|data| data.insert_temp(menu_slot(), frame));
    let area = egui::Area::new(egui::Id::new(shown.id)).order(egui::Order::Foreground).fixed_pos(shown.at).show(
        ui.ctx(),
        |ui| {
            // the style and the layout egui's own context menu gives its rows - buttons without a frame, each as wide
            // as the widest - as the released menu over the view was drawn
            egui::containers::menu::menu_style(ui.style_mut());
            egui::Frame::menu(ui.style()).show(ui, |ui| {
                ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| fill(ui, &mut asks))
            })
        },
    );
    let elsewhere = shown.age == MenuAge::Standing && area.response.clicked_elsewhere();
    let menu = if !asks.is_empty() || elsewhere { MenuStays::Closes } else { MenuStays::Open };
    MenuAnswer { menu, asks }
}

/// Where the frame a menu of [`menu_at`] was drawn in last is kept.
fn menu_slot() -> egui::Id {
    egui::Id::new("menu-drawn")
}

/// WHETHER A MENU STANDS OPEN over the window, read before a frame is drawn: one of the toolkit's - a menu of the bar,
/// the list of a choice - or one of [`menu_at`] drawn in the frame before. The Esc of that frame is the menu's.
pub(crate) fn menu_stands(ctx: &egui::Context) -> bool {
    let now = ctx.cumulative_frame_nr();
    let drawn = ctx.data(|data| data.get_temp::<u64>(menu_slot()));
    egui::Popup::is_any_open(ctx) || drawn.is_some_and(|frame| frame.saturating_add(1) >= now)
}

/// The menu the workbench worked in lays out over what is selected ([`qymcad_tool::Workbench::view_menu`]).
pub(crate) fn bench_menu(program: &Program) -> Option<qymcad_tool::ViewMenu> {
    let world = &program.world;
    let bench = world.active_bench()?;
    let held = crate::program::tool::held_records(&program.hand.tools);
    world.with_bench(&held, |view| world.registry.view_menu(&bench, view))
}

/// THE ITEMS A WORKBENCH LAID IN THE MENU OF THE VIEW ([`qymcad_tool::Workbench::view_menu`]), in its order: an item
/// greyed while it has nothing to work on, its tip under the pointer; a submenu opening its list; a line across. The
/// item of the general delete carries the mark of a delete, as every delete of the window does. Chosen, an item runs
/// its command as the button does, its general action as the key does, or hands the workbench's asks over; the menu
/// closes.
pub(crate) fn bench_items(ui: &mut egui::Ui, program: &Program, items: &[MenuItem], asks: &mut Vec<Ask>) {
    let words = &program.world.words;
    for item in items {
        match item {
            MenuItem::Entry(entry) => {
                let general = match &entry.does {
                    MenuDoes::General(action) => GeneralAction::of(action.action.as_str()),
                    MenuDoes::Command(_) | MenuDoes::Asks(_) => None,
                };
                let said = words.say(&entry.words);
                let label = if general == Some(GeneralAction::Delete) { format!("{} {said}", ph::TRASH) } else { said };
                let mut response = ui.add_enabled(entry.live == Live::Yes, egui::Button::new(label));
                if let Some(tip) = &entry.tip {
                    let tip = words.say(tip);
                    response = response.on_hover_text(&tip).on_disabled_hover_text(&tip);
                }
                if !response.clicked() {
                    continue;
                }
                let ask = match &entry.does {
                    MenuDoes::Command(command) => {
                        Some(Ask::Command(CommandAsk { command: command.clone(), origin: Origin::CanvasMenu }))
                    }
                    MenuDoes::General(_) => general.and_then(|action| action.ask(program)),
                    MenuDoes::Asks(each) => Some(Ask::BenchAsks(each.clone())),
                };
                asks.extend(ask);
                ui.close();
            }
            MenuItem::Sub(sub) => {
                let _shown = ui.menu_button(words.say(&sub.words), |ui| bench_items(ui, program, &sub.items, asks));
            }
            MenuItem::Line => {
                ui.separator();
            }
        }
    }
}

/// THE ICON AND WORDS OF A COPY OR A CUT in a menu: of `several` things counted in the words when there are several,
/// with its key when it takes one thing, as the released menus of the tree and of the view said them.
pub(crate) fn clip_label(words: &Words, how: ClipHow, several: Option<usize>) -> String {
    let icon = match how {
        ClipHow::Copy => ph::COPY,
        ClipHow::Move => ph::SCISSORS,
    };
    let said = match (several, how) {
        (Some(n), ClipHow::Copy) => words.say(&Phrase::new(key!("act-copy-selected")).with("n", Arg::count(n))),
        (Some(n), ClipHow::Move) => words.say(&Phrase::new(key!("act-cut-selected")).with("n", Arg::count(n))),
        (None, ClipHow::Copy) => words.say_key(key!("act-copy-ctrl-c")),
        (None, ClipHow::Move) => words.say_key(key!("act-cut-ctrl-x")),
    };
    glyph_words(icon, &said)
}

/// Whether a menu opened on `picked` is opened on a piece ([`qymcad_tree::Facts::is_piece`]).
pub(crate) fn piece_at(program: &Program, picked: Option<&qymcad_select::Picked>) -> qymcad_tool::OnPiece {
    let body = picked.and_then(|picked| match picked.item {
        qymcad_doc::ItemRef::Body(body) => Some(body),
        qymcad_doc::ItemRef::Record(_) | qymcad_doc::ItemRef::Laid(_) => None,
    });
    let read = program.world.session.read();
    if body.is_some_and(|body| qymcad_tree::Facts::of(read.derived()).is_piece(body)) {
        qymcad_tool::OnPiece::Yes
    } else {
        qymcad_tool::OnPiece::No
    }
}

/// THE COLOUR SCHEMES under a line of the View menu, each a click away, as the released menu listed them: the built-in
/// ones with a sun or a moon for their light or dark ground, then the person's own with a pencil, each by the name the
/// page of the schemes shows.
fn scheme_items(ui: &mut egui::Ui, program: &Program, asks: &mut Vec<Ask>) {
    let words = &program.world.words;
    ui.separator();
    ui.label(words.say_key(key!("settings-scheme")));
    for scheme in program.world.looks.schemes() {
        let mark = match scheme.brightness() {
            _ if !scheme.is_built_in() => ph::PENCIL_SIMPLE,
            Brightness::Dark => ph::MOON,
            Brightness::Light => ph::SUN,
        };
        if let Some(id) = ResourceId::new(scheme.id()) {
            let change = SettingsChange { field: FieldId::Scheme, value: SettingValue::Resource(id) };
            let name = words.name(&scheme.display_name());
            item(ui, glyph_words(mark, &name), Ask::Settings(SettingsAsk::Change(change)), asks);
        }
    }
}

/// Whether an item of a menu can be pressed now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Enabled {
    /// It can.
    Yes,
    /// It stands greyed: what it does has nothing to work on.
    No,
}

impl From<bool> for Enabled {
    fn from(can: bool) -> Enabled {
        if can { Enabled::Yes } else { Enabled::No }
    }
}

/// An item of a menu with the key that does the same beside its words.
pub(crate) struct KeyedItem {
    /// The icon and the words.
    pub(crate) label: String,
    /// The key as this system writes it; empty for none.
    pub(crate) key: String,
}

/// An item of a menu with its key beside it: clicked, it answers `ask` and the menu closes.
pub(crate) fn keyed_item(ui: &mut egui::Ui, shown: KeyedItem, ask: Ask, asks: &mut Vec<Ask>) {
    keyed_item_when(ui, Enabled::Yes, shown, Some(ask), asks);
}

/// An item of a menu with its key beside it, greyed unless `enabled`; clicked, it answers `ask` and the menu closes.
/// The key is painted weak at the right end of the item rather than given to the button as its own text: the words a
/// reader of the screen hears, and a check finds the item by, stay the item's words alone.
fn keyed_item_when(ui: &mut egui::Ui, enabled: Enabled, shown: KeyedItem, ask: Option<Ask>, asks: &mut Vec<Ask>) {
    let extend = Some(egui::TextWrapMode::Extend);
    let key = egui::WidgetText::from(shown.key).into_galley(ui, extend, f32::INFINITY, egui::TextStyle::Button);
    let words =
        egui::WidgetText::from(shown.label.as_str()).into_galley(ui, extend, f32::INFINITY, egui::TextStyle::Button);
    let padding = ui.spacing().button_padding.x;
    let gap = if key.size().x > 0.0 { ui.spacing().item_spacing.x * KEY_GAP_SPACINGS } else { 0.0 };
    let width = words.size().x + gap + key.size().x + 2.0 * padding;
    let button = egui::Button::new(shown.label).min_size(egui::vec2(width, 0.0));
    let response = ui.add_enabled(enabled == Enabled::Yes, button);
    let at = egui::pos2(response.rect.right() - padding - key.size().x, response.rect.center().y - key.size().y / 2.0);
    ui.painter().galley(at, key, ui.visuals().weak_text_color());
    if response.clicked()
        && let Some(ask) = ask
    {
        asks.push(ask);
        ui.close();
    }
}

/// The space between an item's words and its key, in the spacings of the toolkit's items: two, as wide as the gap the
/// toolkit leaves before the key of its own menu items at the least.
const KEY_GAP_SPACINGS: f32 = 2.0;
