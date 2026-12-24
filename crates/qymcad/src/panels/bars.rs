//! THE BARS OF THE WINDOW: the bar of the path (where the person stands, the way out, the switches of the workbench,
//! the search of the commands), the bar of the command in hand (the frame of the tool drawn by the interface crate),
//! and the bar of the tools of the workbench worked in (the registry's catalogue arranged as the settings order it).

use crate::program::keys::{PressKeys, focus_now};
use egui_phosphor::regular as ph;
use qymcad_doc::AnyId;
use qymcad_ops::ContextPath;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_scheme::Role;
use qymcad_session::{ContextChange, SketchScopeChange};
use qymcad_settings::{FieldId, SettingValue, SettingsChange};
use qymcad_shell::{
    BarItem as PlanItem, Crumb, Edge, Leave, Live, MoreSlot, Panel, PanelView, PathAsk, PathBar, Step, edge_of,
    path_bar, plan_bar,
};
use qymcad_tool::{
    BarItem, BarTells, CommandHit, CommandId, CommandMatch, CommandRow, IN_CONTEXT_SWITCH, Lit, MatchRank, Origin,
    PathSwitchRef, SNAP_SWITCH,
};
use qymcad_ui::{
    BarLook, ButtonIcon, ButtonState, ButtonTip, CommandTip, IconButton, SettingsAsk, Tally, ToolIcons, colour,
    draw_bar, draw_rest_bar, glyph_words, icon_button,
};
use qymcad_value::Quantity;
use qymcad_words::{Query, Words};

use crate::ask::{Ask, CommandAsk, Opening, SwitchAsk, ToolAsk};
use crate::program::{Program, World, keys};

/// THE BAR OF THE PATH.
#[derive(Default)]
pub(crate) struct PathPanel {
    /// What is typed in the search of the commands.
    search: String,
    /// Whether the search of the commands stands open over the view.
    searching: Searching,
    /// The row of the search lit: the one Enter takes, moved by the arrows.
    lit: usize,
}

/// Whether the search of the commands stands open: it is opened by its key and stands over the top of the view, not
/// in the bar, so the bar holds only where the person stands and its switches.
#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Searching {
    /// Not shown.
    #[default]
    Closed,
    /// Shown, its field not yet holding the keyboard: the focus is asked for again every frame until the field has
    /// it. The first time the search is shown its field cannot take the keyboard: a window shown for the first time
    /// is laid out once unseen, and a field laid out so lets the focus asked for it go at the end of that frame.
    /// Reported behaviour: the first Ctrl+K of a run opened the search, and what was typed then went nowhere.
    Opening,
    /// Shown, its field holding the keyboard (or the person having moved it elsewhere).
    Open,
}

impl Panel<Ask> for PathPanel {
    fn fill(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> Vec<Ask> {
        let Some(program) = Program::of(view) else { return Vec::new() };
        let world = &program.world;
        let words = &world.words;
        let read = world.session.read();
        let doc = read.doc();
        let context = read.context();
        let sketch = world.sketch();
        let mut steps = vec![doc.root()];
        steps.extend(context.components().iter().copied());
        let last = steps.len().saturating_sub(1);
        let mut crumbs: Vec<Crumb> = steps
            .iter()
            .enumerate()
            .map(|(at, component)| Crumb {
                // the root holds other things rather than being a shape: it wears the icon of an assembly
                icon: if at == 0 { ph::STACK } else { ph::CUBE },
                name: crate::panels::said_name(words, doc, AnyId::Component(*component)),
                step: if at == last && sketch.is_none() { Step::Here } else { Step::Above },
            })
            .collect();
        if let Some(sketch) = sketch {
            crumbs.push(Crumb {
                icon: ph::PENCIL_SIMPLE,
                name: crate::panels::said_name(words, doc, AnyId::Sketch(sketch)),
                step: Step::Open,
            });
        }
        let leave = (sketch.is_some() || !context.components().is_empty())
            .then(|| Leave { word: words.say_key(key!("wb-finish")), hint: words.say_key(key!("wb-finish-hint")) });
        let bar = PathBar { crumbs: &crumbs, leave, open_colour: colour(world.looks.palette.colour(Role::Active)) };
        let mut asks = Vec::new();
        let asked = path_bar(ui, &bar, |ui| {
            let params = ui
                .selectable_label(false, words.say_key(key!("wb-params")))
                .on_hover_text(words.say_key(key!("wb-params-hint")));
            if params.clicked() {
                asks.push(Ask::Open(Opening::Params));
            }
            turn_button(ui, program, &mut asks);
            add_on_buttons(ui, program, &mut asks);
            ui.separator();
            switches(ui, program, &mut asks);
        });
        asks.extend(self.search_popup(ui, program));
        match asked {
            Some(PathAsk::GoTo { step }) => {
                if sketch.is_some() {
                    asks.push(Ask::Sketch(SketchScopeChange::Leave));
                }
                let through = steps.get(1..=step).map(<[_]>::to_vec).unwrap_or_default();
                asks.push(Ask::Navigate(ContextChange::To(ContextPath::through(through))));
            }
            Some(PathAsk::Leave) => asks.push(keys::leave(world)),
            None => {}
        }
        asks
    }
}

/// The button that turns the view of the sheet of the sketch open, while one is shown ([`sheet_turned`]).
fn turn_button(ui: &mut egui::Ui, program: &Program, asks: &mut Vec<Ask>) {
    let Some(turn) = sheet_turned(program) else { return };
    let words = &program.world.words;
    let button = ui.selectable_label(false, turn_words(words)).on_hover_text(words.say_key(key!("wb-turn-sheet-hint")));
    if button.clicked() {
        asks.push(turn);
    }
}

/// The words of "Turn view", its icon before them: the path bar and the menu of the view say it alike.
pub(crate) fn turn_words(words: &Words) -> String {
    glyph_words(ph::ARROW_COUNTER_CLOCKWISE, &words.say_key(key!("wb-turn-sheet")))
}

/// THE VIEW OF THE SHEET SHOWN TURNED A QUARTER FURTHER counter-clockwise about the sketch's zero: only the view, the
/// sketch's coordinates stand. `None` with no sketch's sheet shown. The one ask the path bar and the menu of the view
/// both give.
pub(crate) fn sheet_turned(program: &Program) -> Option<Ask> {
    let qymcad_view::View::Flat(sheet) = program.world.session.read().view().view else { return None };
    program.world.sketch()?;
    Some(Ask::View(qymcad_view::CameraChange::TurnSheet { turn: sheet.turn.next() }))
}

/// The icon a switch of the path bar wears on its chip, by its key.
fn switch_icon(key: &str) -> &'static str {
    match key {
        SNAP_SWITCH => ph::MAGNET,
        IN_CONTEXT_SWITCH => ph::STACK,
        "auto-constraints" => ph::MAGIC_WAND,
        "show-constraints" => ph::EYE,
        qymcad_tool::SKETCH_BODIES_SWITCH => ph::CUBE_TRANSPARENT,
        "show-sketches" => ph::PENCIL_SIMPLE_LINE,
        _ => ph::TOGGLE_LEFT,
    }
}

/// THE ADD-ONS THAT ARE ON, each a button of its icon and name: pressed, the window is given to it (its panels, its
/// commands, its view); pressed again, to the CAD. Lit while it is worked in.
fn add_on_buttons(ui: &mut egui::Ui, program: &Program, asks: &mut Vec<Ask>) {
    let world = &program.world;
    for row in world.registry.add_ons().iter().filter(|row| world.add_on_lit(&row.id)) {
        let chosen = world.add_on.as_ref() == Some(&row.id);
        let name = world.words.say(&Phrase::of_key(row.head.name.clone()));
        let hint = world.words.say(&Phrase::new(key!("wb-add-on-hint")).with("bench", Arg::Text(name.clone())));
        let icon = world.looks.icon(&row.head.icon).unwrap_or(ButtonIcon::Glyph(ph::SQUARE));
        let pressed = ui
            .horizontal(|ui| {
                let _shown = qymcad_ui::icon_widget(ui, icon, ADD_ON_ICON);
                ui.selectable_label(chosen, &name)
            })
            .inner
            .on_hover_text(hint);
        if pressed.clicked() {
            asks.push(Ask::AddOn(if chosen { None } else { Some(row.id.clone()) }));
        }
    }
}

/// The side of the icon of an add-on on the path bar, points: the height of a line of its words.
const ADD_ON_ICON: f32 = 16.0;

/// The switches of the path bar the workbench worked in declared, each a chip lit while it is on; "in context" last,
/// and after the snap, while it is on, the step of the grid and, in 3D, the step of a turn.
fn switches(ui: &mut egui::Ui, program: &Program, asks: &mut Vec<Ask>) {
    let world = &program.world;
    let Some(bench) = world.active_bench() else { return };
    let set = world.path_switches();
    // a switch set in a panel of its workbench stands there only, as the released "show constraints" stood in the
    // panel of a sketch
    let mut owned: Vec<_> = world
        .registry
        .path_switches()
        .iter()
        .filter(|owned| owned.bench == bench && owned.item.shown == qymcad_tool::SwitchShown::PathBar)
        .collect();
    owned.sort_by_key(|owned| owned.item.key.as_str() == IN_CONTEXT_SWITCH);
    for owned in owned {
        let switch = PathSwitchRef { bench: bench.clone(), key: owned.item.key.clone() };
        let on = set.lit(&switch) == Some(Lit::On);
        let caption = world.words.say(&Phrase::of_key(owned.item.word.clone()));
        let key = owned.item.key.as_str();
        // "In context" stands inside a component only: the root has nothing above it, as the released bar did not
        // offer it there (`in_context_switch`)
        let at_root = world.session.read().context().active().is_none();
        if key == IN_CONTEXT_SWITCH && at_root {
            continue;
        }
        if key == IN_CONTEXT_SWITCH {
            ui.separator();
        }
        let chip = ui.selectable_label(on, format!("{} {caption}", switch_icon(key)));
        if key == SNAP_SWITCH {
            let _hint = chip.clone().on_hover_text(world.words.say_key(key!("wb-snap-hint")));
        }
        // what "In context" shows, under the pointer, as the released chip said it (`wb-in-context-hint`)
        if key == IN_CONTEXT_SWITCH {
            let _hint = chip.clone().on_hover_text(world.words.say_key(key!("wb-in-context-hint")));
        }
        if chip.clicked() {
            asks.push(Ask::Switch(SwitchAsk { switch, lit: if on { Lit::Off } else { Lit::On } }));
        }
        if key == SNAP_SWITCH && on {
            snap_steps(ui, program, asks);
        }
    }
    ui.separator();
}

/// THE STEPS OF THE SNAP: the grid, and in 3D the turn of a gizmo, which a sketch has no use for; each a number dragged
/// or typed, written into the settings. The grid is written by the one display of a length, no trailing zeros ("grid 1
/// mm", "grid 0.25 mm"), as the released program wrote it: the toolkit's own count of decimals follows the pointer's
/// reach and wrote "grid 1.0 mm"; a number typed without a unit is in millimetres.
fn snap_steps(ui: &mut egui::Ui, program: &Program, asks: &mut Vec<Ask>) {
    let world = &program.world;
    let words = &world.words;
    let snap = world.store.settings().snap;
    let mut grid = snap.grid.0;
    let dragged = egui::DragValue::new(&mut grid)
        .speed(0.5)
        .range(0.1..=100.0)
        .custom_formatter(|step, _| words.digits(Quantity::Length, step))
        .custom_parser(|typed| qymcad_value::Formula::parse(typed).ok().and_then(|formula| formula.as_literal()))
        .prefix(words.say_key(key!("wb-grid")))
        .suffix(words.unit(Quantity::Length));
    if ui.add(dragged).changed() {
        let change = SettingsChange { field: FieldId::GridStep, value: SettingValue::Number(grid) };
        asks.push(Ask::Settings(SettingsAsk::Change(change)));
    }
    if world.sketch().is_none() {
        let mut turn = snap.turn.0;
        let dragged = egui::DragValue::new(&mut turn)
            .speed(1.0)
            .range(0.5..=90.0)
            .max_decimals(1)
            .prefix(words.say_key(key!("wb-rotation")))
            .suffix(words.say_key(key!("unit-deg-suffix")));
        if ui.add(dragged).changed() {
            let change = SettingsChange { field: FieldId::TurnStep, value: SettingValue::Number(turn) };
            asks.push(Ask::Settings(SettingsAsk::Change(change)));
        }
    }
}

impl PathPanel {
    /// THE SEARCH OF THE COMMANDS: opened by its key, a field over the top of the view, and under it the commands
    /// whose name holds what is typed; Esc, a click elsewhere or its key pressed again closes it, as the released key
    /// toggled the window of the search.
    fn search_popup(&mut self, ui: &egui::Ui, program: &Program) -> Vec<Ask> {
        let ctx = ui.ctx().clone();
        if ctx.data_mut(|data| data.remove_temp::<bool>(search_id())).is_some() {
            if self.searching == Searching::Closed {
                self.searching = Searching::Opening;
                self.lit = 0;
                ctx.memory_mut(|memory| memory.request_focus(search_id()));
            } else {
                self.searching = Searching::Closed;
                ctx.memory_mut(|memory| memory.surrender_focus(search_id()));
                return Vec::new();
            }
        }
        if self.searching == Searching::Closed {
            return Vec::new();
        }
        let words = &program.world.words;
        // The arrows and Enter are read before the field: Enter is taken, so the field does not let the keyboard go on
        // it and a tool taken by it does not see it as its own Enter.
        let keys = ctx.input_mut(|input| SearchKeys {
            arrow: match (input.key_pressed(egui::Key::ArrowUp), input.key_pressed(egui::Key::ArrowDown)) {
                (true, false) => Arrow::Up,
                (false, true) => Arrow::Down,
                (true, true) | (false, false) => Arrow::Neither,
            },
            enter: if input.consume_key(egui::Modifiers::NONE, egui::Key::Enter) {
                EnterKey::Pressed
            } else {
                EnterKey::NotPressed
            },
        });
        let mut asks = Vec::new();
        let mut close = false;
        let area = egui::Area::new(egui::Id::new("command-search-area"))
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, SEARCH_DROP))
            .order(egui::Order::Foreground)
            .show(&ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(SEARCH_WIDTH);
                    let hint = words.say_key(key!("commands-search"));
                    let field = ui
                        .horizontal(|ui| {
                            ui.label(ph::MAGNIFYING_GLASS);
                            ui.add(
                                egui::TextEdit::singleline(&mut self.search)
                                    .id(search_id())
                                    .hint_text(hint.clone())
                                    .desired_width(f32::INFINITY),
                            )
                        })
                        .inner;
                    field.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, &hint));
                    if self.searching == Searching::Opening {
                        if field.has_focus() {
                            self.searching = Searching::Open;
                        } else {
                            field.request_focus();
                        }
                    }
                    if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                        close = true;
                    }
                    asks.extend(self.rows(ui, program, keys));
                });
            });
        let elsewhere = ctx.input(|input| {
            input.pointer.any_pressed()
                && input.pointer.interact_pos().is_some_and(|at| !area.response.rect.contains(at))
        });
        if !asks.is_empty() || close || elsewhere {
            self.search.clear();
            self.searching = Searching::Closed;
        }
        asks
    }

    /// THE ROWS THE SEARCH FINDS for what is typed: the commands of the workbench worked in first, the row lit taken by
    /// Enter and moved by the arrows, each row naming its key and, for a command of another workbench, whose it is.
    fn rows(&mut self, ui: &mut egui::Ui, program: &Program, keys: SearchKeys) -> Vec<Ask> {
        let Some(query) = Query::new(&self.search) else { return Vec::new() };
        let words = &program.world.words;
        let mut asks = Vec::new();
        let active = program.world.active_bench();
        let hits = program.world.registry.commands().search(&NameMatch { words, query: &query }, active.as_ref());
        if hits.is_empty() {
            let nothing = Phrase::new(key!("cs-nothing")).with("q", Arg::Text(self.search.clone()));
            ui.label(egui::RichText::new(words.say(&nothing)).weak().small());
        }
        self.lit = lit_after(Lighting { lit: self.lit, rows: hits.len(), keys });
        let all_keys = crate::help_tables::every_key_row(&program.world);
        for (place, CommandHit { command, .. }) in hits.iter().enumerate() {
            let Some(row) = program.world.registry.commands().row(command) else { continue };
            let name = words.say(&Phrase::of_key(row.name.clone()));
            let bound = program.world.store.settings().hotkeys.binding(&all_keys, &row.action).portable();
            let key_words = words.key_label(&bound);
            // a command of another workbench says whose it is: taking it switches the workbench
            let bench = program
                .world
                .registry
                .benches()
                .find(|owned| owned.id() == command.bench)
                .filter(|_| active.as_ref() != Some(&command.bench))
                .map(|owned| words.say(&Phrase::of_key(owned.head().name)));
            let taken = ui
                .horizontal(|ui| {
                    let taken = ui.selectable_label(place == self.lit, name).clicked();
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !key_words.is_empty() {
                            ui.label(egui::RichText::new(&key_words).weak().small());
                        }
                        if let Some(bench) = &bench {
                            ui.label(egui::RichText::new(bench).weak().small());
                        }
                    });
                    taken
                })
                .inner;
            if taken || (keys.enter == EnterKey::Pressed && place == self.lit) {
                asks.push(Ask::Command(CommandAsk { command: command.clone(), origin: Origin::Search }));
            }
        }
        asks
    }
}

/// The keys the search of the commands answers besides typing.
#[derive(Clone, Copy)]
struct SearchKeys {
    arrow: Arrow,
    enter: EnterKey,
}

/// The arrow pressed this frame; both at once move nothing.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Arrow {
    Up,
    Down,
    Neither,
}

/// Whether Enter was pressed this frame.
#[derive(Clone, Copy, PartialEq, Eq)]
enum EnterKey {
    Pressed,
    NotPressed,
}

/// The row lit, the rows listed and the keys pressed this frame.
#[derive(Clone, Copy)]
struct Lighting {
    lit: usize,
    rows: usize,
    keys: SearchKeys,
}

/// THE ROW LIT after the arrows: down to the next row, up to the one before, each going round past the end; kept within
/// the rows listed as the list narrows.
fn lit_after(lighting: Lighting) -> usize {
    let Lighting { lit, rows, keys } = lighting;
    if rows == 0 {
        return 0;
    }
    let lit = lit.min(rows - 1);
    match keys.arrow {
        Arrow::Down => (lit + 1) % rows,
        Arrow::Up => (lit + rows - 1) % rows,
        Arrow::Neither => lit,
    }
}

/// How far below the top of the window the search of the commands stands, points: over the top of the view.
const SEARCH_DROP: f32 = 90.0;
/// The width of the search of the commands, points.
const SEARCH_WIDTH: f32 = 440.0;

/// A command whose name, in the shown language or in English, holds what is typed.
struct NameMatch<'a> {
    words: &'a Words,
    query: &'a Query,
}

impl CommandMatch for NameMatch<'_> {
    fn rank(&self, row: &CommandRow) -> Option<MatchRank> {
        let name = Phrase::of_key(row.name.clone());
        let hint = Phrase::of_key(row.hint.clone());
        if self.words.matches(self.query, &name).is_some() {
            Some(MatchRank::Name)
        } else {
            self.words.matches(self.query, &hint).map(|_| MatchRank::Article)
        }
    }
}

/// The id of the search of the commands, which the key of the general action `search` gives the keyboard to.
pub(crate) fn search_id() -> egui::Id {
    egui::Id::new("command-search")
}

/// THE BAR OF THE COMMAND IN HAND: the frame of the tool in hand.
#[derive(Default)]
pub(crate) struct CommandBar;

impl Panel<Ask> for CommandBar {
    /// Absent where the settings put the options of the tool in hand into its popup: the bar is hidden and the view
    /// takes its place.
    fn live(&self, view: &dyn PanelView) -> Live {
        if Program::of(view).is_some_and(|program| bar_in_box(&program.world)) { Live::Absent } else { Live::Wanted }
    }

    fn fill(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> Vec<Ask> {
        let Some(program) = Program::of(view) else { return Vec::new() };
        let world = &program.world;
        // One height whether a tool is in hand or not, so the view under it never moves when a tool is taken or put
        // down: a row of buttons of words, two points over for the outlined Apply and Cancel, whose strokes stand
        // outside them - the released program's bar, 25 points with its margins. Reported behaviour: the view stood one
        // point lower with a tool in hand.
        let spacing = ui.spacing();
        let words = ui.text_style_height(&egui::TextStyle::Button) + 2.0 * spacing.button_padding.y;
        ui.set_min_height(spacing.interact_size.y.max(words) + OUTLINE);
        let bench = world.active_bench();
        let tally = bar_tally(world);
        let tips = PressKeys { world, focus: focus_now(ui.ctx()) };
        let look =
            BarLook { words: &world.words, palette: &world.looks.palette, icons: &world.looks, tally, tips: &tips };
        // the tool in hand, else the view Enter left on (a section) with its Flip and its Close
        if let Some(held) = program.hand.tools.held().or_else(|| program.hand.tools.standing()) {
            return draw_bar(ui, &held, &look).into_iter().map(|event| Ask::Tool(ToolAsk::Event(event))).collect();
        }
        // with nothing in hand the bar says what the workbench worked in rests on, or stands empty
        let Some(bench) = bench else { return Vec::new() };
        if let Some(rest) = world.registry.rest_bar(&bench) {
            // the switches the workbench holds on this bar, at their states
            let set = world.path_switches();
            let chips: Vec<qymcad_ui::RestChip> = world
                .registry
                .rest_switches(&bench)
                .map(|spec| {
                    let switch = PathSwitchRef { bench: bench.clone(), key: spec.key.clone() };
                    qymcad_ui::RestChip {
                        key: spec.key.clone(),
                        word: spec.word.clone(),
                        lit: set.lit(&switch).unwrap_or(Lit::Off),
                    }
                })
                .collect();
            return draw_rest_bar(ui, &rest, &chips, &look)
                .into_iter()
                .map(|is| {
                    Ask::Switch(SwitchAsk { switch: PathSwitchRef { bench: bench.clone(), key: is.key }, lit: is.is })
                })
                .collect();
        }
        Vec::new()
    }
}

/// What the outlined Apply and Cancel of the bar of a command stand past a plain button, points: their strokes are laid
/// outside them.
const OUTLINE: f32 = 2.0;

/// THE BAR OF THE TOOLS of the workbench worked in.
pub(crate) struct BenchBar;

impl Panel<Ask> for BenchBar {
    fn fill(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> Vec<Ask> {
        let Some(program) = Program::of(view) else { return Vec::new() };
        let world = &program.world;
        let Some(bench) = world.active_bench() else { return Vec::new() };
        let settings = world.store.settings();
        let set = settings.layout.bar_sets.get(bench.settings_code()).cloned().unwrap_or_default();
        let arranged = world.registry.commands().bar(&bench, &set);
        let geometry = super::bar_geometry(&settings.layout);
        let edge = edge_of(ui).unwrap_or(Edge::Left);
        // the buttons in order, each with the group it stands in: a caption starts the next group
        let mut group = 0;
        let mut commands = Vec::new();
        let mut items = Vec::new();
        // the caption of each group by its number; the buttons before the first caption stand in a group without one
        let mut captions = vec![None];
        for item in &arranged.bar {
            match item {
                BarItem::Caption(caption) => {
                    group += 1;
                    captions.push(Some(&caption.caption));
                }
                BarItem::Command(command) => {
                    commands.push(command);
                    items.push(PlanItem { group });
                }
            }
        }
        let more = if arranged.more.is_empty() { MoreSlot::WhenFull } else { MoreSlot::Always };
        // THE BUTTONS IN THE MIDDLE OF THE STRIP ACROSS IT: a strip shared with a wider panel leaves room on one side
        // only, as the released bar was laid
        let mut room = ui.available_rect_before_wrap();
        let spare = if edge.upright() { room.width() } else { room.height() } - geometry.across(edge);
        if spare > 0.0 {
            let half = spare / 2.0;
            room =
                if edge.upright() { room.shrink2(egui::vec2(half, 0.0)) } else { room.shrink2(egui::vec2(0.0, half)) };
        }
        let plan = plan_bar(edge, &geometry, room, &items, more);
        for caption in &plan.captions {
            let group = items.get(caption.item).and_then(|item| usize::try_from(item.group).ok());
            let words = group.and_then(|group| captions.get(group)).copied().flatten();
            if let Some(words) = words {
                group_caption(ui, caption.rect, &world.words.say(&Phrase::of_key(words.clone())));
            }
        }
        let mut asks = Vec::new();
        let held = crate::program::tool::held_records(&program.hand.tools);
        let switches = world.path_switches();
        let buttons = ButtonsOf { size: geometry.button, held: &held, switches: &switches };
        for place in &plan.on_bar {
            if let Some(command) = commands.get(place.item)
                && let Some(ask) = placed_button(ui, place.rect, |ui| command_button(ui, program, command, &buttons))
            {
                asks.push(ask);
            }
        }
        let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
        for line in &plan.lines {
            let _line = ui.painter().line_segment([line.min, line.max], stroke);
        }
        if let Some(rect) = plan.more {
            // "More" is lit while a command standing in it is in hand, and says what it holds under the pointer
            let rest: Vec<&CommandId> =
                plan.in_more.iter().filter_map(|at| commands.get(*at).copied()).chain(arranged.more.iter()).collect();
            let lit = rest.iter().any(|command| program.lit(command, &switches) == Lit::On);
            let hint = world.words.say_key(key!("bar-more-hint"));
            let _more = ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                ui.spacing_mut().button_padding = egui::vec2(0.0, 0.0);
                let button = egui::Button::new(egui::RichText::new(ph::DOTS_THREE).size(geometry.button * ICON_SHARE))
                    .min_size(egui::vec2(geometry.button, geometry.button))
                    .selected(lit);
                let (response, _menu) = egui::containers::menu::MenuButton::from_button(button).ui(ui, |ui| {
                    qymcad_ui::menu_rows(ui);
                    for at in &plan.in_more {
                        if let Some(command) = commands.get(*at) {
                            super::menu::command_item(ui, program, command, &mut asks);
                        }
                    }
                    for command in &arranged.more {
                        super::menu::command_item(ui, program, command, &mut asks);
                    }
                });
                // named, and said pressed while lit, as a button of a command is, for a reader of the screen
                response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, lit, &hint));
                let _hint = response.on_hover_text(hint);
            });
        }
        let _used = ui.allocate_rect(plan.used, egui::Sense::hover());
        asks
    }

    fn live(&self, view: &dyn PanelView) -> Live {
        match Program::of(view).and_then(|program| program.world.active_bench()) {
            Some(_) => Live::Wanted,
            None => Live::Absent,
        }
    }
}

/// The caption of a group of the bar, in its place of the plan: muted, from its start, cut at its end, as the released
/// bar wrote the names of its groups.
fn group_caption(ui: &egui::Ui, rect: egui::Rect, text: &str) {
    let colour = ui.visuals().weak_text_color();
    // the small font of the program, the released bar's
    let font = egui::TextStyle::Small.resolve(ui.style());
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, colour);
    let at = egui::pos2(rect.min.x + 1.0, rect.center().y - galley.size().y / 2.0);
    ui.painter().with_clip_rect(rect).galley(at, galley, colour);
    // painted, the caption would stand out of the tree of what the window shows: its place is named there by it
    let place = ui.interact(rect, ui.id().with(text), egui::Sense::hover());
    place.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, text));
}

/// The share of the side of a button of the bar of tools its icon takes; the rest is the button's frame.
const ICON_SHARE: f32 = 0.72;

/// Lays a button exactly into `rect` of the bar's plan: the frame of the button fills the rect, its icon the middle.
fn placed_button(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    button: impl FnOnce(&mut egui::Ui) -> Option<Ask>,
) -> Option<Ask> {
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        let pad = rect.width() * (1.0 - ICON_SHARE) / 2.0;
        ui.spacing_mut().button_padding = egui::vec2(pad, pad);
        button(ui)
    })
    .inner
}

/// What the buttons of one row share: their size and what the tool in hand holds, read once for them all.
pub(crate) struct ButtonsOf<'a> {
    /// The side of a button, points.
    pub(crate) size: f32,
    /// What the tool in hand holds.
    pub(crate) held: &'a crate::program::tool::Holding,
    /// The switches of the path bar, gathered once for the buttons of a panel.
    pub(crate) switches: &'a qymcad_tool::PathSwitches,
}

/// A BUTTON OF A COMMAND: its icon, its name as the name the accessibility tree reads; under the pointer its name, what
/// it does and, while it has nothing to work on, why - faded then, its press saying the same; lit while its tool is in
/// hand.
pub(crate) fn command_button(
    ui: &mut egui::Ui,
    program: &Program,
    command: &CommandId,
    bar: &ButtonsOf<'_>,
) -> Option<Ask> {
    let world = &program.world;
    let row = world.registry.commands().row(command)?;
    let named = Phrase::of_key(row.name.clone());
    let name = world.words.say(&named);
    let hint = Phrase::of_key(row.hint.clone());
    let lit = program.lit(command, bar.switches);
    let lacks =
        program.lacks(command, &crate::program::tool::ViewsOf { holding: bar.held, switches: bar.switches }, lit);
    let palette = &world.looks.palette;
    let tip = ButtonTip::Command(CommandTip { name: &named, hint: &hint, lacks: lacks.as_ref(), palette });
    let icon = world.looks.icon(&row.icon).unwrap_or(ButtonIcon::Glyph(ph::SQUARE));
    let state = if lit == Lit::On {
        ButtonState::Selected
    } else if lacks.is_some() {
        ButtonState::Lacking
    } else {
        ButtonState::Idle
    };
    let button = IconButton { icon, tip, state, size: bar.size * ICON_SHARE, words: &world.words };
    let response = icon_button(ui, &button);
    // named, and said pressed while lit, for a reader of the screen
    let pressed = state == ButtonState::Selected;
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, pressed, &name));
    response.clicked().then(|| Ask::Command(CommandAsk { command: command.clone(), origin: Origin::Button }))
}

/// What the bar of the workbench worked in tells beside the tool: the count of the selection, or nothing.
pub(crate) fn bar_tally(world: &World) -> Tally {
    match world.active_bench().map(|bench| world.registry.bar_tells(&bench)) {
        Some(BarTells::Selection) => {
            Tally::Selected(qymcad_value::count32(world.session.read().selection().items().len()))
        }
        Some(BarTells::Nothing) | None => Tally::Nothing,
    }
}

/// Whether the settings lay the options of the tool in hand inside its popup, the command bar hidden, rather than on
/// the command bar over the view.
pub(crate) fn bar_in_box(world: &World) -> bool {
    world.store.settings().layout.bar.tool_bar == qymcad_settings::ToolBarPlace::InBox
}
