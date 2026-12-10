//! THE BUTTONS OF THE BAR OF EACH WORKBENCH on the page of the panels: under a fold of its own per workbench, every
//! command of its bar in the order the bar shows it, each on the bar or in "More". A row dragged onto another changes
//! the order (before it or after it by the half the pointer is in); the workbench's standard set comes back with one
//! button.
//!
//! The order is the bar's own ([`qymcad_tool::Commands::bar`]) read with nothing put into "More", so the list and the
//! bar never disagree about where a command stands, and a command a workbench adds later is on the list by itself.

use qymcad_ui::glyph_words;
use std::collections::BTreeMap;

use egui_phosphor::regular as ph;
use qymcad_phrase::{Phrase, key};
use qymcad_settings::{BarSet, SettingValue, WorkbenchCode};
use qymcad_tool::{BarItem, CommandId, WorkbenchId};
use qymcad_ui::{ButtonIcon, ToolIcons, icon_widget};

use crate::program::Program;

/// The side of the icon of a row, points: the released list's.
const ROW_ICON: f32 = 18.0;

/// A row carried from one place of a workbench's list to another, by its place in the list.
#[derive(Clone, Copy, Debug)]
struct CarriedButton {
    from: usize,
}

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
    let world = &program.world;
    let words = &world.words;
    let commands = world.registry.commands();
    let whole = BarSet { order: set.order.clone(), in_more: Vec::new() };
    let order: Vec<CommandId> = commands
        .bar(bench, &whole)
        .bar
        .into_iter()
        .filter_map(|item| match item {
            BarItem::Command(command) => Some(command),
            BarItem::Caption(_) => None,
        })
        .collect();
    let mut in_more = set.in_more.clone();
    let _hint = ui.label(egui::RichText::new(words.say_key(key!("settings-bar-drag-hint"))).weak().small());
    let mut dropped = None;
    let mut changed = false;
    for (at, command) in order.iter().enumerate() {
        let Some(row) = commands.row(command) else { continue };
        let code = command.command.as_str();
        let line = ui.horizontal(|ui| {
            let _source =
                ui.dnd_drag_source(egui::Id::new(("bar button", command)), CarriedButton { from: at }, |ui| {
                    let _grip = ui.label(ph::DOTS_SIX_VERTICAL);
                    let _shown =
                        icon_widget(ui, world.looks.icon(&row.icon).unwrap_or(ButtonIcon::Glyph(ph::SQUARE)), ROW_ICON);
                    let _name = ui.label(words.say(&Phrase::of_key(row.name.clone())));
                });
            let _side = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let more = in_more.iter().any(|kept| kept == code);
                if ui.selectable_label(more, words.say_key(key!("settings-bar-in-more"))).clicked() && !more {
                    in_more.push(code.to_owned());
                    changed = true;
                }
                if ui.selectable_label(!more, words.say_key(key!("settings-bar-on-bar"))).clicked() && more {
                    in_more.retain(|kept| kept != code);
                    changed = true;
                }
            });
        });
        let rect = line.response.rect;
        let below = ui.ctx().pointer_interact_pos().is_some_and(|pointer| pointer.y > rect.center().y);
        if line.response.dnd_hover_payload::<CarriedButton>().is_some() {
            let y = if below { rect.max.y } else { rect.min.y };
            let _mark = ui.painter().hline(rect.x_range(), y, ui.visuals().selection.stroke);
        }
        if let Some(carried) = line.response.dnd_release_payload::<CarriedButton>() {
            dropped = Some(Dropped { from: carried.from, to: at + usize::from(below) });
        }
    }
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
