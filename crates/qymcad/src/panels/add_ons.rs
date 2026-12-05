//! THE SWITCHES OF THE ADD-ONS on their page of the settings: every add-on the registry knows, on or off, with its
//! icon, its name and its tick. A tick changed answers the whole record with it, through the one door of a setting;
//! the workbenches are built again at once, and the add-on's page appears under this one or leaves it.

use qymcad_phrase::Phrase;
use qymcad_settings::{AddOnStates, SettingValue, Switched};
use qymcad_tool::Lit;
use qymcad_ui::{ButtonIcon, ToolIcons, icon_widget};

use crate::program::Program;

/// THE TICKS OF THE ADD-ONS: the record with one add-on switched when the person ticked or unticked it, `None` else.
pub(crate) fn switches(ui: &mut egui::Ui, program: &Program, states: &AddOnStates) -> Option<SettingValue> {
    let world = &program.world;
    let mut changed = None;
    for row in world.registry.add_ons() {
        let _line = ui.horizontal(|ui| {
            let icon =
                world.looks.icon(&row.head.icon).unwrap_or(ButtonIcon::Glyph(egui_phosphor::regular::PUZZLE_PIECE));
            icon_widget(ui, icon, super::bar_buttons::ROW_ICON);
            // the switch as the person set it, the registry's state where it was never set: a rebuild refused leaves
            // the record and the registry apart, and the tick then shows the record, so the next tick tries again
            let set = states.of(row.id.settings_code()).map(Lit::from);
            let mut ticked = set.unwrap_or(row.lit) == Lit::On;
            let name = world.words.say(&Phrase::of_key(row.head.name.clone()));
            if ui.checkbox(&mut ticked, name).changed() {
                let state = if ticked { Switched::On } else { Switched::Off };
                changed = Some(SettingValue::AddOns(states.clone().with(row.id.settings_code().clone(), state)));
            }
        });
    }
    changed
}
