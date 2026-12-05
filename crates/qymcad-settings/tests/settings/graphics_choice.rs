//! THE ADAPTER IS PICKED FOR THE NEXT START AND THE PROGRAM GOES BACK TO DRAWING AS USUAL. The adapter a person names
//! is what this machine remembers, kept across a start and never carried by a profile; a start that died drawing sends
//! the program one step down the safe-graphics ladder, each step said in words, the processor the floor; going back
//! to normal is remembered for the next start.

use std::collections::BTreeSet;

use qymcad_home::Home;
use qymcad_settings::{
    AdapterChoice, AdapterPick, Backend, Effect, FieldId, GraphicsStep, SettingValue, SettingsChange, SettingsStore,
};

/// The card of the released check, offered through Vulkan.
fn radeon() -> AdapterChoice {
    AdapterChoice::Named(AdapterPick {
        name: "Radeon (TM) RX 480 Graphics (driver AMD proprietary driver 25.8.1)".into(),
        backend: Backend::Vulkan,
    })
}

#[test]
fn the_adapter_picked_waits_for_the_next_start_and_stays_on_this_machine() {
    let root = crate::scratch("ported-graphics-adapter");
    let mut store = SettingsStore::open(Home::under(root.clone())).store;
    assert_eq!(store.machine().adapter, AdapterChoice::Automatic, "out of the box the program chooses");
    let change = SettingsChange { field: FieldId::Adapter, value: SettingValue::Adapter(radeon()) };
    let applied = store.apply(change).unwrap();
    assert_eq!(applied.effects, vec![Effect::Restart], "the adapter is taken at the next start");
    let again = SettingsStore::open(Home::under(root.clone())).store;
    assert_eq!(again.machine().adapter, radeon(), "the adapter picked is not kept for the next start");
    let profile = root.join("profile.ron");
    again.export_profile(&profile).unwrap();
    let mut other = SettingsStore::open(Home::under(root.join("other"))).store;
    let _applied = other.import_profile(&profile).unwrap();
    assert_eq!(other.machine().adapter, AdapterChoice::Automatic, "a profile brought this machine's card");
}

#[test]
fn the_ladder_goes_down_to_the_processor_and_back_to_normal_is_kept() {
    let ladder =
        [GraphicsStep::AsChosen, GraphicsStep::NoAntialiasing, GraphicsStep::OtherBackend, GraphicsStep::Processor];
    let mut wrong = Vec::new();
    for pair in ladder.windows(2) {
        if pair[0].down() != pair[1] {
            wrong.push(format!("{:?} steps down to {:?}, not {:?}", pair[0], pair[0].down(), pair[1]));
        }
    }
    if GraphicsStep::Processor.down() != GraphicsStep::Processor {
        wrong.push("there is a step below the processor".to_owned());
    }
    if GraphicsStep::AsChosen.key().is_some() {
        wrong.push("drawing as usual is said on the status line".to_owned());
    }
    let said: BTreeSet<&str> =
        ladder[1..].iter().filter_map(|step| step.key()).map(qymcad_phrase::Key::as_str).collect();
    if said.len() != 3 {
        wrong.push(format!("the steps down are not each said in words of their own: {said:?}"));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));

    let root = crate::scratch("ported-graphics-ladder");
    let mut store = SettingsStore::open(Home::under(root.clone())).store;
    let _saved = store.remember(|machine| machine.graphics_step = machine.graphics_step.down());
    let down = SettingsStore::open(Home::under(root.clone())).store;
    assert_eq!(down.machine().graphics_step, GraphicsStep::NoAntialiasing, "the step down is not kept");
    let mut down = down;
    let _saved = down.remember(|machine| machine.graphics_step = GraphicsStep::AsChosen);
    let back = SettingsStore::open(Home::under(root)).store;
    assert_eq!(back.machine().graphics_step, GraphicsStep::AsChosen, "the way back to normal is not kept");
}

/// THE ADAPTER THAT DREW IS KEPT FOR THE NEXT START, AND A MACHINE FILE WRITTEN BEFORE IT OPENS: a store whose machine
/// file holds no adapter that drew opens with none; the adapter remembered after a window opened is there at the next
/// start, beside the adapter picked, and a profile does not carry it.
#[test]
fn the_adapter_that_drew_is_kept_for_the_next_start_and_an_older_machine_file_opens() {
    let root = crate::scratch("graphics-drew");
    let mut store = SettingsStore::open(Home::under(root.clone())).store;
    assert_eq!(store.machine().drew, None, "out of the box nothing drew");
    let drew = AdapterPick { name: "Intel(R) Iris(R) Xe Graphics".into(), backend: Backend::Vulkan };
    let _kept = store.remember(|machine| machine.drew = Some(drew.clone()));
    let again = SettingsStore::open(Home::under(root.clone())).store;
    assert_eq!(again.machine().drew.as_ref(), Some(&drew), "the adapter that drew is not kept for the next start");
    assert_eq!(again.machine().adapter, AdapterChoice::Automatic, "the adapter that drew became the person's pick");
    let profile = root.join("profile.ron");
    again.export_profile(&profile).unwrap();
    let mut other = SettingsStore::open(Home::under(root.join("other"))).store;
    let _applied = other.import_profile(&profile).unwrap();
    assert_eq!(other.machine().drew, None, "a profile brought this machine's adapter that drew");
    // a machine file of the program before the adapter that drew was kept: the adapter picked, no adapter that drew
    let home = Home::under(root.join("older"));
    std::fs::create_dir_all(home.machine_file().parent().unwrap()).unwrap();
    std::fs::write(home.machine_file(), "(adapter: automatic, graphics_step: as-chosen)").unwrap();
    let reopened = SettingsStore::open(home).store;
    assert_eq!(reopened.machine().drew, None, "a machine file without the adapter that drew did not open as one");
}
