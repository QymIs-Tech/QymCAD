//! A SETTINGS PROFILE IS TAKEN WHOLE OR NOT AT ALL. It carries every setting the person set, keys among them, and the
//! answer of the import names every effect the program must perform, so what lives outside the record (the scale of
//! the interface, the words of the language) is applied by the same door as at the start; a profile of another
//! version still reads, its missing fields at their factory values; a value out of its range takes its factory value
//! and is said.

use std::fs;

use qymcad_home::{Home, Platform};
use qymcad_phrase::{LanguageChoice, LanguageCode};
use qymcad_settings::hotkeys::{BindOutcome, BindRequest, HotkeySettings};
use qymcad_settings::{Effect, FieldId, GeneralSettings, SettingValue, SettingsChange, SettingsStore};

use crate::{action, binding, rows};

#[test]
fn a_profile_carries_every_setting_and_names_every_effect_of_it() {
    let root = crate::scratch("ported-profile-carries");
    let mut author = SettingsStore::open(Home::under(root.join("author"))).store;
    let mut keys = HotkeySettings::default();
    let request = BindRequest { action: action("part.extrude"), binding: binding("J") };
    assert_eq!(keys.bind(&rows(), Platform::Linux, request), BindOutcome::Bound);
    let en = LanguageChoice::Chosen(LanguageCode::parse("en").unwrap());
    let changes = [
        SettingsChange { field: FieldId::Language, value: SettingValue::Language(en) },
        SettingsChange { field: FieldId::UiScale, value: SettingValue::Number(1.5) },
        SettingsChange { field: FieldId::UndoCap, value: SettingValue::Number(7.0) },
        SettingsChange { field: FieldId::FieldOfView, value: SettingValue::Number(55.0) },
        SettingsChange { field: FieldId::Hotkeys, value: SettingValue::Hotkeys(keys) },
    ];
    for change in changes {
        author.apply(change).unwrap();
    }
    let profile = root.join("profile.ron");
    author.export_profile(&profile).unwrap();

    let mut other = SettingsStore::open(Home::under(root.join("other"))).store;
    let applied = other.import_profile(&profile).unwrap();
    assert_eq!(other.settings(), author.settings(), "the profile did not carry the settings whole");
    assert_eq!(other.settings().hotkeys.binding(&rows(), &action("part.extrude")), binding("J"), "the key was lost");
    for effect in [Effect::Language, Effect::UiScale, Effect::UndoCap, Effect::RenderCache, Effect::Hotkeys] {
        assert!(applied.effects.contains(&effect), "the import does not ask for {effect:?}: {:?}", applied.effects);
    }
}

/// A PROFILE OF AN OLDER VERSION, one setting short, reads: the missing field takes its factory value, not the value
/// the importing store held. A colleague one version behind could not share a profile otherwise.
#[test]
fn a_profile_of_another_version_still_reads_and_a_missing_field_is_factory() {
    let root = crate::scratch("ported-profile-older");
    let factory = SettingsStore::open(Home::under(root.join("factory"))).store;
    let full = root.join("full.ron");
    factory.export_profile(&full).unwrap();
    let text = fs::read_to_string(&full).unwrap();
    assert!(text.contains("undo_cap"), "the profile names no depth of undo: {text}");
    let older: Vec<&str> = text.lines().filter(|line| !line.contains("undo_cap")).collect();
    let newer = format!("{}\n", older.join("\n")).replacen('(', "(asked_in_a_later_version: 3, ", 1);
    let mut wrong = Vec::new();
    for (at, written) in [older.join("\n"), newer].into_iter().enumerate() {
        let profile = root.join(format!("profile-{at}.ron"));
        fs::write(&profile, &written).unwrap();
        let mut store = SettingsStore::open(Home::under(root.join(format!("store-{at}")))).store;
        store.apply(SettingsChange { field: FieldId::UndoCap, value: SettingValue::Number(99.0) }).unwrap();
        match store.import_profile(&profile) {
            Ok(_) if store.settings().general.undo_cap == GeneralSettings::default().undo_cap => {}
            Ok(_) => wrong.push(format!("profile {at}: the depth of undo is {:?}", store.settings().general.undo_cap)),
            Err(refusal) => wrong.push(format!("profile {at} is refused: {:?}", refusal.phrase)),
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_value_of_a_profile_out_of_its_range_takes_its_factory_value_and_is_said() {
    let root = crate::scratch("ported-profile-range");
    let profile = root.join("profile.ron");
    fs::write(&profile, "(general: (undo_cap: 9000, autosave: 60))").unwrap();
    let mut store = SettingsStore::open(Home::under(root.join("store"))).store;
    let applied = store.import_profile(&profile).unwrap();
    assert_eq!(store.settings().general.undo_cap, GeneralSettings::default().undo_cap);
    assert_eq!(u32::from(store.settings().general.autosave), 60, "a value in range is kept");
    let said: Vec<&str> = applied.notes.iter().map(|note| crate::key_of(note).as_str()).collect();
    assert_eq!(said, ["settings-value-reset"]);
}
