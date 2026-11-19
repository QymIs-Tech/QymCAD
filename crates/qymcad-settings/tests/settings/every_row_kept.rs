//! EVERY SETTING SURVIVES A RESTART, read off the table of rows rather than a hand list: every switch turned the other
//! way and every variant of every choice set, the program started again on the same folder, and each reads as it was
//! left. A record of an older or a newer version keeps what it holds; the released record with the layout of an old
//! shape costs only the layout; what is derived every frame is no setting.

use std::fs;
use std::path::Path;

use qymcad_home::Home;
use qymcad_phrase::key;
use qymcad_settings::{
    Choice, Effect, FieldId, KernelThreads, MachineState, RowKind, SettingValue, Settings, SettingsChange,
    SettingsStore, SnapInference, Switched, TurnStep, ViewcubeSize, carried_from_released, effects_of, items_of,
    own_row, own_rows,
};

/// The other state of a tick box.
fn flipped(value: &SettingValue) -> Option<SettingValue> {
    let SettingValue::Switch(switched) = value else { return None };
    Some(SettingValue::Switch(match switched {
        Switched::On => Switched::Off,
        Switched::Off => Switched::On,
    }))
}

#[test]
fn every_switch_turned_the_other_way_stands_where_it_was_left_after_a_restart() {
    let root = crate::scratch("ported-every-switch");
    let mut store = SettingsStore::open(Home::under(root.clone())).store;
    let mut left = Vec::new();
    let mut wrong = Vec::new();
    for row in own_rows().into_iter().filter(|row| row.kind == RowKind::Switch) {
        let Some(other) = flipped(&store.value(&row.field)) else {
            wrong.push(format!("{:?} is a switch row and reads {:?}", row.field, store.value(&row.field)));
            continue;
        };
        if let Err(refused) = store.apply(SettingsChange { field: row.field.clone(), value: other.clone() }) {
            wrong.push(format!("{:?} turned to {other:?} is refused: {refused:?}", row.field));
        }
        left.push(SettingsChange { field: row.field, value: other });
    }
    assert!(!left.is_empty(), "the settings hold no switch at all to try");
    let again = SettingsStore::open(Home::under(root)).store;
    for change in &left {
        if again.value(&change.field) != change.value {
            let back = again.value(&change.field);
            wrong.push(format!("{:?} was left {:?} and came back {back:?}", change.field, change.value));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn every_variant_of_every_choice_is_kept_across_a_restart() {
    let root = crate::scratch("ported-every-choice");
    let mut wrong = Vec::new();
    for row in own_rows() {
        let RowKind::Choice(items) = &row.kind else { continue };
        for item in items {
            let value = SettingValue::Choice(item.code.to_owned());
            let mut store = SettingsStore::open(Home::under(root.clone())).store;
            if let Err(refused) = store.apply(SettingsChange { field: row.field.clone(), value: value.clone() }) {
                wrong.push(format!("{:?} = {}: refused {refused:?}", row.field, item.code));
                continue;
            }
            let again = SettingsStore::open(Home::under(root.clone())).store;
            if again.value(&row.field) != value {
                wrong.push(format!("{:?} = {}: came back {:?}", row.field, item.code, again.value(&row.field)));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A RECORD OF ANOTHER VERSION: a field it lacks takes its factory value, a field this version does not know is passed
/// over, and nothing is said. Without that, an update of the program would lose every setting at once.
#[test]
fn a_record_of_an_older_or_a_newer_version_keeps_what_it_holds() {
    let home = Home::under(crate::scratch("ported-other-version"));
    let text = "(snap: (inference: off, grid: 3.0), general: (undo_cap: 77, asked_later: true), future_section: 7)";
    fs::write(home.settings_file(), text).unwrap();
    let opened = SettingsStore::open(home);
    let settings = opened.store.settings();
    assert!(opened.notes.is_empty(), "a record of another version is told about: {:?}", opened.notes);
    assert_eq!(settings.snap.inference, SnapInference::Off, "what was read is kept");
    assert!((settings.snap.grid.0 - 3.0).abs() < 1e-12, "a nested record as well: {:?}", settings.snap.grid);
    assert_eq!(settings.snap.turn, TurnStep::default(), "a missing field takes its factory value, not zero");
    assert_eq!(settings.general.undo_cap.0, 77);
    assert_eq!(settings.appearance, Settings::default().appearance, "and whole missing sections too");
}

/// THE RELEASED RECORD WITH THE PANELS KEPT AS A LIST OF PAIRS (`layout:[("tree",Right)]`), a shape the released
/// program wrote before its map of places: read as a whole record, the old shape would refuse the file and the start
/// would take the person for a newcomer. The layout is the standard one; the rest is carried.
#[test]
fn the_released_layout_of_an_old_shape_costs_only_the_layout() {
    let text = r#"{"settings": "(layout:[(\"tree\",Right),(\"props\",Left)],undo_cap:77,scheme:\"light\")"}"#;
    let carried = carried_from_released(text).expect("a released record with the old layout is refused whole");
    let places = &carried.settings.layout.places;
    assert!(places.is_empty(), "the old layout is not the standard one: {places:?}");
    assert_eq!(carried.settings.general.undo_cap.0, 77, "the depth of undo was lost with the layout");
    assert_eq!(carried.settings.appearance.scheme.as_str(), "light", "the scheme was lost with the layout");
}

/// WHAT IS DERIVED EVERY FRAME IS NO SETTING: the snapping hint (where the cursor snapped just now) inside the snap
/// record kept it from being saved whole.
#[test]
fn derived_state_is_not_a_setting() {
    let settings = ron::to_string(&Settings::default()).unwrap();
    let machine = ron::to_string(&MachineState::default()).unwrap();
    assert!(!settings.contains("hint"), "a derived hint is stored with the settings: {settings}");
    assert!(!machine.contains("hint"), "a derived hint is stored with the machine state: {machine}");
}

/// THE FACTORY REBUILD TAKES MORE THAN ONE CORE: one core is the position a person turns to for a suspected parallel
/// pass, and a person who never opens the settings must get the fast path.
#[test]
fn the_factory_rebuild_takes_every_core_but_one() {
    let threads = Settings::default().general.kernel_threads;
    assert_eq!(threads, KernelThreads::AllButOne);
    assert_ne!(threads, KernelThreads::Exactly(1), "the factory setting hands a rebuild a single core");
}

/// THE CUBE HAS THREE SIZES, the middle one by default: its pixels are the drawing's, the steps are the setting's.
#[test]
fn the_cube_size_is_a_setting_of_three_steps() {
    let codes: Vec<&str> = items_of::<ViewcubeSize>().iter().map(|item| item.code).collect();
    assert_eq!(codes, ["small", "medium", "large"]);
    assert_eq!(ViewcubeSize::default().code(), "medium");
}

/// A BLANK PATH IS NO FILE: a row about nothing would stand in the menu of recent files.
#[test]
fn a_blank_path_is_not_remembered() {
    let mut store = SettingsStore::open(Home::under(crate::scratch("ported-blank-recent"))).store;
    for blank in ["", "   ", "\t"] {
        let _saved = store.remember_opened(Path::new(blank));
    }
    assert!(store.machine().recent.files().is_empty(), "a blank path is remembered: {:?}", store.machine().recent);
}

/// A SETTING THAT TAKES EFFECT AT THE NEXT START SAYS SO: the samples of the antialiasing are baked into the pipelines
/// when the renderer is made, and so are the engine and the adapter.
#[test]
fn the_settings_taken_at_start_say_they_wait_for_the_next_start() {
    let mut wrong = Vec::new();
    for field in [FieldId::Antialiasing, FieldId::Engine, FieldId::Adapter] {
        if !effects_of(&field).contains(&Effect::Restart) {
            wrong.push(format!("{field:?} does not ask for a restart: {:?}", effects_of(&field)));
        }
        let hint = own_row(&field).and_then(|row| row.hint);
        let said = [key!("settings-msaa-restart"), key!("settings-graphics-next-start")];
        if !hint.is_some_and(|hint| said.contains(&hint)) {
            wrong.push(format!("{field:?} does not say it waits for the next start: {hint:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
