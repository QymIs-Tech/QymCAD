//! THE WORKBENCHES BUILT AGAIN while the program runs, after an add-on was switched on the page of the add-ons: the
//! registry from the switches the settings hold, the tools, the settings rows and the values the tools read with it,
//! and the panels of the workbenches registered again by the window on its next frame. No restart.

use qymcad_notice::{Notice, Source};
use qymcad_settings::{Effect, FieldId, SettingValue, Settings, SettingsChange};
use qymcad_shell::SavedLayout;
use qymcad_ui::SettingsAsk;

use crate::program::Program;

/// THE LAYOUT THE PERSON KEPT: the places of the program's and the CAD's panels with those of every add-on, as one
/// saved layout for the shell. One door for the start, a change of the panels' settings and the add-ons built again.
pub(crate) fn saved_layout(settings: &Settings) -> SavedLayout {
    let mut all = settings.layout.places.clone();
    for places in settings.layout.add_on_places.values() {
        all.extend(places.iter().map(|(key, place)| (key.clone(), place.clone())));
    }
    SavedLayout::from_settings(&all)
}

/// Whether the workbenches were built again since the window last registered their panels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BenchesNews {
    /// As registered.
    Kept,
    /// Built again: the window registers their panels anew.
    Changed,
}

impl Program {
    /// KEEP THE LAYOUT the person changed, in the settings: the places of each add-on whose panels stand apart under its
    /// own field ([`crate::registry::with_own_places`]), the rest under the places of the program's panels. An add-on that is off has no panel in the layout, and its
    /// places stay as they were kept.
    pub(crate) fn keep_layout(&mut self, saved: &SavedLayout) {
        let mut rest = saved.to_settings();
        let mut changes = Vec::new();
        for add_on in crate::registry::with_own_places(&self.world.registry) {
            let (own, others) = rest.into_iter().partition(|(key, _)| crate::panels::bench::declared_by(key, &add_on));
            rest = others;
            let field = FieldId::AddOnPlaces(add_on.settings_code().clone());
            changes.push(SettingsChange { field, value: SettingValue::Places(own) });
        }
        changes.push(SettingsChange { field: FieldId::Places, value: SettingValue::Places(rest) });
        for change in changes {
            self.settings(SettingsAsk::Change(change));
        }
    }

    /// THE WORKBENCHES BUILT AGAIN from the switches the settings hold: the tool in hand put down when the new registry
    /// has no such tool, the settings rows of the workbenches now on, the values the tools read, the words of the
    /// plugins when the plugins on changed. A registry the new switches cannot build is said, and the old one stays.
    pub(crate) fn rebuild_benches(&mut self) {
        let mut said = Vec::new();
        let switches = self.world.store.settings().add_ons.clone();
        let built = crate::registry::build(
            crate::registry::Benches { own: &self.world.built_in, plugins: self.world.plugins.as_ref() },
            &switches,
            &self.world.words,
            &self.world.help,
            &mut said,
        );
        match built {
            Ok(registry) => {
                let effects = self.hand.tools.replace_tools(registry.tools());
                self.carry_out(effects);
                said.extend(crate::registry::settings_rows(&mut self.world.store, &registry));
                // what the tools remember is kept: only the values of the settings rows are read again
                self.world.tool_settings.values = crate::registry::tool_defaults(&self.world.store, &registry).values;
                let words_changed = registry.words() != self.world.registry.words();
                self.world.registry = registry;
                // the workbenches now on are asked again what stands, the ones off leaving theirs
                self.world.watched.at = None;
                // an add-on switched off is worked in no more
                if !self.world.add_on.as_ref().is_some_and(|id| self.world.add_on_lit(id)) {
                    crate::laid::set_add_on(&mut self.world, None);
                }
                if words_changed {
                    self.world.catalogue =
                        std::sync::Arc::new(crate::registry::catalogue_with_plugins(&self.world.registry));
                    self.effect_of_setting(&Effect::Language);
                }
                self.hand.benches = BenchesNews::Changed;
            }
            Err(failure) => said.push(Notice::of(&failure)),
        }
        for notice in said {
            self.say(notice, Source::Program);
        }
    }
}
