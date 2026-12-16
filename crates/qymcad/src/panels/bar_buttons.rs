//! THE BUTTONS OF THE BAR OF EACH WORKBENCH on the page of the panels: under a fold of its own per workbench, every
//! command of its bar in the order the bar shows it, each on the bar or in "More". A row carried onto another by its
//! grip changes the order (before it or after it by the half the pointer is in), on the one carry of a row
//! ([`qymcad_ui::RowCarry`]); the workbench's standard set comes back with one button.
//!
//! The order is the bar's own ([`qymcad_tool::Commands::bar`]) read with nothing put into "More", so the list and the
//! bar never disagree about where a command stands, and a command a workbench adds later is on the list by itself.

use qymcad_ui::glyph_words;
use std::collections::BTreeMap;

use egui_phosphor::regular as ph;
use qymcad_ops::DropZone;
use qymcad_phrase::{Phrase, key};
use qymcad_settings::{BarSet, SettingValue, WorkbenchCode};
use qymcad_tool::{BarItem, CommandId, WorkbenchId};
use qymcad_ui::{ButtonIcon, CarryNews, Drops, LaidRow, RowCarry, ToolIcons, icon_widget};

use crate::program::Program;

/// The side of the icon of a row, points: the released list's.
pub(super) const ROW_ICON: f32 = 18.0;

/// What the person did to one workbench's list.
enum ListChange {
    /// Moved a row, or put one into "More" or back on the bar: the set as it is now.
    Set(BarSet),
    /// Put the standard set back.
    Standard,
}

/// A row dropped: from its place to the place before which it lands.
struct Dropped {
    from: usize,
    to: usize,
}

/// THE FOLDS OF EVERY WORKBENCH'S BAR: the changed record of the buttons of the bars when a row was moved, put into
/// "More" or back on the bar, or a workbench's set was put back.
pub(crate) fn bar_buttons(
    ui: &mut egui::Ui,
    program: &Program,
    sets: &BTreeMap<WorkbenchCode, BarSet>,
) -> Option<SettingValue> {
    let world = &program.world;
    let words = &world.words;
    let mut changed = None;
    for bench in world.registry.benches() {
        let id = bench.id();
        let code = id.settings_code().clone();
        let name = words.say(&Phrase::of_key(bench.head().name));
        let set = sets.get(&code).cloned().unwrap_or_default();
        let fold = egui::CollapsingHeader::new(name).id_salt(("buttons of the bar", code.as_str())).default_open(false);
        let _fold = fold.show(ui, |ui| {
            if let Some(change) = bench_list(ui, program, &id, &set) {
                let mut all = sets.clone();
                let _was = match change {
                    ListChange::Set(set) => all.insert(code.clone(), set),
                    ListChange::Standard => all.remove(&code),
                };
                changed = Some(SettingValue::BarSets(all));
            }
        });
    }
    changed
}

/// The list of one workbench's bar, and what the person did to it; `None` when nothing.
fn bench_list(ui: &mut egui::Ui, program: &Program, bench: &WorkbenchId, set: &BarSet) -> Option<ListChange> {
    let words = &program.world.words;
    let order = bar_order(program, bench, set);
    let mut in_more = set.in_more.clone();
    let _hint = ui.label(egui::RichText::new(words.say_key(key!("settings-bar-drag-hint"))).weak().small());
    let carry_id = egui::Id::new(("bar buttons carried", bench));
    let mut carry: RowCarry<usize> = ui.data_mut(|data| data.get_temp(carry_id)).unwrap_or_default();
    let mut laid: Vec<LaidRow<usize>> = Vec::new();
    let mut changed = false;
    for (at, command) in order.iter().enumerate() {
        let mut drawn = DrawnRow { program, command, at, in_more: &mut in_more, carry: &mut carry };
        if let Some(row) = button_row(ui, &mut drawn) {
            changed |= row.changed == Changed::Yes;
            laid.push(LaidRow { key: at, rect: row.rect });
        }
    }
    let dropped = dropped_of(carry.follow(ui, &laid, Drops::Between));
    ui.data_mut(|data| data.insert_temp(carry_id, carry));
    let mut codes: Vec<String> = order.iter().map(|command| command.command.as_str().to_owned()).collect();
    if let Some(Dropped { from, to }) = dropped
        && from < codes.len()
    {
        let code = codes.remove(from);
        codes.insert(if to > from { to - 1 } else { to }.min(codes.len()), code);
        changed = true;
    }
    let reset = glyph_words(ph::ARROW_COUNTER_CLOCKWISE, &words.say_key(key!("settings-bar-reset")));
    if ui.button(reset).clicked() {
        return Some(ListChange::Standard);
    }
    changed.then_some(ListChange::Set(BarSet { order: codes, in_more }))
}

/// The commands of a workbench's bar in the order the bar shows them, with nothing put into "More".
fn bar_order(program: &Program, bench: &WorkbenchId, set: &BarSet) -> Vec<CommandId> {
    let whole = BarSet { order: set.order.clone(), in_more: Vec::new() };
    program
        .world
        .registry
        .commands()
        .bar(bench, &whole)
        .bar
        .into_iter()
        .filter_map(|item| match item {
            BarItem::Command(command) => Some(command),
            BarItem::Caption(_) => None,
        })
        .collect()
}

/// What one row of the list is drawn with.
struct DrawnRow<'a> {
    program: &'a Program,
    command: &'a CommandId,
    /// Its place in the list.
    at: usize,
    /// The commands put into "More", changed by the row's buttons.
    in_more: &'a mut Vec<String>,
    /// The carry of the list.
    carry: &'a mut RowCarry<usize>,
}

/// Whether a row's buttons changed what is in "More".
#[derive(Clone, Copy, PartialEq, Eq)]
enum Changed {
    No,
    Yes,
}

/// A row drawn: where it stands and whether its buttons changed "More".
struct Row {
    rect: egui::Rect,
    changed: Changed,
}

/// ONE ROW: its grip, icon and name carried by the list's carry, its buttons "On the bar" and "In More"; `None` for
/// a command the registry does not know.
fn button_row(ui: &mut egui::Ui, drawn: &mut DrawnRow<'_>) -> Option<Row> {
    let world = &drawn.program.world;
    let words = &world.words;
    let row = world.registry.commands().row(drawn.command)?;
    let code = drawn.command.command.as_str();
    let name = words.say(&Phrase::of_key(row.name.clone()));
    let mut changed = Changed::No;
    let line = ui.horizontal(|ui| {
        let held = ui.horizontal(|ui| {
            let _grip = ui.label(ph::DOTS_SIX_VERTICAL);
            let _shown =
                icon_widget(ui, world.looks.icon(&row.icon).unwrap_or(ButtonIcon::Glyph(ph::SQUARE)), ROW_ICON);
            let _name = ui.label(&name);
        });
        let grip = ui.interact(
            held.response.rect,
            egui::Id::new(("bar button", drawn.command)),
            egui::Sense::click_and_drag(),
        );
        drawn.carry.take(&grip, drawn.at, &name);
        let _side = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let more = drawn.in_more.iter().any(|kept| kept == code);
            if ui.selectable_label(more, words.say_key(key!("settings-bar-in-more"))).clicked() && !more {
                drawn.in_more.push(code.to_owned());
                changed = Changed::Yes;
            }
            if ui.selectable_label(!more, words.say_key(key!("settings-bar-on-bar"))).clicked() && more {
                drawn.in_more.retain(|kept| kept != code);
                changed = Changed::Yes;
            }
        });
    });
    Some(Row { rect: line.response.rect, changed })
}

/// The row moved by what the carry answered: from its place to the place before which it lands.
fn dropped_of(news: CarryNews<usize>) -> Option<Dropped> {
    match news {
        CarryNews::Landed(landed) => {
            let after = usize::from(landed.aim.zone == DropZone::After);
            Some(Dropped { from: landed.taken, to: landed.aim.target + after })
        }
        CarryNews::Nothing | CarryNews::LetGoOutside(_) | CarryNews::GivenUp => None,
    }
}
