//! The keys contract: every spelling reads back as itself, every system refuses what it keeps, a clash is asked and
//! settled, a factory binding is never stored, and key sequences are followed chord by chord.

use qymcad_home::Platform;
use qymcad_phrase::{MessageKey, key};
use qymcad_settings::hotkeys::{
    ActionId, AltKey, AreaId, BindOutcome, BindRequest, Binding, Chord, ClashChoice, Focus, Followed, HotkeyRow,
    HotkeySettings, KeyName, KeyPress, KeyTrail, Modifier, PlatformKeys, Press, Rebind, ResetOutcome, chord_of,
    general_rows,
};

#[path = "hotkeys/hotkey_reference.rs"]
mod hotkey_reference;
#[path = "hotkeys/key_dispatch.rs"]
mod key_dispatch;
#[path = "common/key_of.rs"]
mod key_of;
#[path = "hotkeys/profiles.rs"]
mod profiles;
#[path = "hotkeys/rebinding.rs"]
mod rebinding;
#[path = "common/scratch.rs"]
mod scratch;

use key_of::key_of;
use scratch::scratch;

/// A press of `chord` in `area` on Linux.
fn on_linux<'a>(area: &'a AreaId, chord: &'a Chord) -> KeyPress<'a> {
    KeyPress { area, chord, keys: PlatformKeys::of(Platform::Linux) }
}

fn action(text: &str) -> ActionId {
    ActionId::parse(text).unwrap()
}

fn binding(text: &str) -> Binding {
    Binding::parse(text).unwrap()
}

/// A row of a workbench as a check declares it.
struct Declared {
    action: &'static str,
    factory: &'static str,
}

const WORKBENCH_ROWS: &[Declared] = &[
    Declared { action: "part.extrude", factory: "E" },
    Declared { action: "part.cut", factory: "Q" },
    Declared { action: "part.fillet", factory: "F" },
    Declared { action: "part.measure", factory: "I" },
    Declared { action: "sketch.line", factory: "E" },
];

/// The general rows and a few rows of two workbenches, as the registry would pass them.
fn rows() -> Vec<HotkeyRow> {
    let mut rows = general_rows();
    for row in WORKBENCH_ROWS {
        rows.push(HotkeyRow {
            action: action(row.action),
            factory: binding(row.factory),
            what: MessageKey::Builtin(key!("hotkey-part-e")),
            rebind: Rebind::Free,
        });
    }
    rows
}

#[test]
fn every_spelling_reads_back_as_itself_and_every_key_parses() {
    for spelled in
        ["W", "Shift+W", "Ctrl+J", "Ctrl+Shift+F5", "Control+J", "Control+Ctrl+Shift+K", "Ctrl+K, Ctrl+S", ""]
    {
        assert_eq!(binding(spelled).to_string(), spelled, "{spelled:?}");
    }
    assert_eq!(binding("Shift+Ctrl+W"), binding("Ctrl+Shift+W"), "the order of the modifiers is not the chord");
    assert_eq!(binding("Esc"), binding("Escape"));
    for refused in ["Alt+W", "Ctrl+Ctrl+W", "Ctrl+", "Hyper+W", "Ctrl+K,", "W+Ctrl"] {
        assert!(Binding::parse(refused).is_none(), "{refused:?} parsed");
    }
    for key in KeyName::all() {
        assert_eq!(KeyName::parse(key.name()), Some(key));
    }
    let ron = ron::to_string(&binding("Ctrl+K, Ctrl+S")).unwrap();
    assert_eq!(ron::from_str::<Binding>(&ron).unwrap(), binding("Ctrl+K, Ctrl+S"));
}

#[test]
fn every_general_row_is_declared_and_its_factory_binding_parses() {
    let general = general_rows();
    assert_eq!(general.len(), 21, "a general row whose spelling does not parse was dropped");
    for row in &general {
        assert_eq!(row.action.area, AreaId::general());
        assert_ne!(row.factory, Binding::Unbound, "{}", row.action);
    }
    for code in ["undo", "redo", "save", "copy"] {
        let row = general.iter().find(|row| row.action.action.as_str() == code).unwrap();
        assert_eq!(row.rebind, Rebind::Free, "{code} must be a row like any other");
    }
}

/// A binding asked for on a system, and the key of the refusal, or none when it is taken.
struct Refusal {
    platform: Platform,
    action: &'static str,
    binding: &'static str,
    why: Option<&'static str>,
}

const REFUSALS: &[Refusal] = &[
    Refusal { platform: Platform::Linux, action: "part.extrude", binding: "Space", why: Some("hotkeys-reserved") },
    Refusal { platform: Platform::Linux, action: "part.extrude", binding: "F1", why: Some("hotkeys-reserved") },
    Refusal { platform: Platform::Linux, action: "part.extrude", binding: "Ctrl+W", why: Some("hotkeys-field-edits") },
    Refusal {
        platform: Platform::Windows,
        action: "part.extrude",
        binding: "Ctrl+Shift+U",
        why: Some("hotkeys-field-edits"),
    },
    Refusal {
        platform: Platform::Linux,
        action: "part.extrude",
        binding: "Ctrl+Shift+Z",
        why: Some("hotkeys-reserved"),
    },
    Refusal { platform: Platform::Linux, action: "part.extrude", binding: "Control+J", why: Some("hotkeys-mac-only") },
    Refusal { platform: Platform::Mac, action: "part.extrude", binding: "Control+J", why: None },
    Refusal { platform: Platform::Mac, action: "part.extrude", binding: "Ctrl+H", why: Some("hotkeys-os-hide") },
    Refusal { platform: Platform::Mac, action: "part.extrude", binding: "Ctrl+Shift+H", why: None },
    Refusal { platform: Platform::Mac, action: "part.extrude", binding: "Ctrl+Q", why: Some("hotkeys-os-quit") },
    Refusal { platform: Platform::Mac, action: "part.extrude", binding: "Control+F5", why: Some("hotkeys-os-system") },
    Refusal {
        platform: Platform::Mac,
        action: "part.extrude",
        binding: "Control+A",
        why: Some("hotkeys-mac-field-edits"),
    },
    Refusal { platform: Platform::Mac, action: "part.extrude", binding: "Control+Shift+A", why: None },
    Refusal { platform: Platform::Linux, action: "part.extrude", binding: "Ctrl+H", why: Some("hotkeys-field-edits") },
    Refusal {
        platform: Platform::Linux,
        action: "part.extrude",
        binding: "Ctrl+J, Space",
        why: Some("hotkeys-reserved"),
    },
    Refusal { platform: Platform::Linux, action: "general.undo", binding: "Ctrl+Z", why: None },
    Refusal { platform: Platform::Linux, action: "general.cancel", binding: "Ctrl+J", why: Some("hotkeys-fixed") },
    Refusal { platform: Platform::Linux, action: "part.nothing", binding: "J", why: Some("hotkeys-no-such-action") },
    Refusal { platform: Platform::Linux, action: "part.extrude", binding: "Ctrl+J, Ctrl+L", why: None },
];

#[test]
fn every_system_refuses_exactly_what_its_table_keeps() {
    let rows = rows();
    for row in REFUSALS {
        let mut hotkeys = HotkeySettings::default();
        let request = BindRequest { action: action(row.action), binding: binding(row.binding) };
        let outcome = hotkeys.bind(&rows, row.platform, request);
        match (outcome, row.why) {
            (BindOutcome::Bound, None) => {}
            (BindOutcome::Refused(phrase), Some(why)) => {
                assert_eq!(key_of(&phrase).as_str(), why, "{} on {:?}", row.binding, row.platform);
            }
            (other, want) => panic!("{} on {:?}: {other:?}, wanted {want:?}", row.binding, row.platform),
        }
    }
    for platform in Platform::ALL {
        for kept in PlatformKeys::of(platform).rows() {
            assert!(Chord::parse(kept.chord).is_some(), "{} does not parse", kept.chord);
        }
    }
}

#[test]
fn a_clash_is_asked_and_each_choice_settles_it_and_factory_bindings_are_never_stored() {
    let rows = rows();
    let mut hotkeys = HotkeySettings::default();
    // F is the fillet's: asked for the extrude, it is a clash, and nothing changes until it is settled.
    let BindOutcome::Clash(clash) =
        hotkeys.bind(&rows, Platform::Linux, BindRequest { action: action("part.extrude"), binding: binding("F") })
    else {
        panic!("no clash")
    };
    assert_eq!(clash.holder, action("part.fillet"));
    assert_eq!(hotkeys, HotkeySettings::default());

    let mut swapped = hotkeys.clone();
    swapped.settle(&rows, clash.clone(), ClashChoice::Swap);
    assert_eq!(swapped.binding(&rows, &action("part.extrude")), binding("F"));
    assert_eq!(swapped.binding(&rows, &action("part.fillet")), binding("E"));

    let mut unbound = hotkeys.clone();
    unbound.settle(&rows, clash, ClashChoice::Unbind);
    assert_eq!(unbound.binding(&rows, &action("part.fillet")), Binding::Unbound);

    // A general key clashes in every area; the same letter in another workbench does not.
    let general = hotkeys.bind(
        &rows,
        Platform::Linux,
        BindRequest { action: action("part.extrude"), binding: binding("Ctrl+S") },
    );
    assert!(matches!(general, BindOutcome::Clash(ref c) if c.holder == action("general.save")), "{general:?}");
    let other_area =
        hotkeys.bind(&rows, Platform::Linux, BindRequest { action: action("part.cut"), binding: binding("E") });
    assert!(matches!(other_area, BindOutcome::Clash(ref c) if c.holder == action("part.extrude")), "{other_area:?}");
    let free =
        hotkeys.bind(&rows, Platform::Linux, BindRequest { action: action("sketch.line"), binding: binding("L") });
    assert_eq!(free, BindOutcome::Bound);

    // Bound back to its factory key, the action leaves the record.
    let back =
        hotkeys.bind(&rows, Platform::Linux, BindRequest { action: action("sketch.line"), binding: binding("E") });
    assert_eq!(back, BindOutcome::Bound);
    assert!(hotkeys.changed().is_empty(), "a factory binding is stored: {:?}", hotkeys.changed());

    // A reset to a factory key another action holds now is handed back as a clash.
    swapped.reset_area(&rows, &AreaId::new("sketch").unwrap());
    let reset = swapped.reset(&rows, &action("part.extrude"));
    assert!(matches!(reset, ResetOutcome::Clash(ref c) if c.holder == action("part.fillet")), "{reset:?}");
}

#[test]
fn key_sequences_are_followed_chord_by_chord_and_a_stray_chord_starts_afresh() {
    let rows = rows();
    let mut hotkeys = HotkeySettings::default();
    let request = BindRequest { action: action("part.measure"), binding: binding("Ctrl+J, Ctrl+L") };
    assert_eq!(hotkeys.bind(&rows, Platform::Linux, request), BindOutcome::Bound);
    let part = AreaId::new("part").unwrap();
    let mut trail = KeyTrail::new();
    let chord = |text: &str| Chord::parse(text).unwrap();

    assert_eq!(hotkeys.follow(&rows, on_linux(&part, &chord("Ctrl+J")), &mut trail), Followed::Waiting);
    assert_eq!(
        hotkeys.follow(&rows, on_linux(&part, &chord("Ctrl+L")), &mut trail),
        Followed::Action(action("part.measure"))
    );
    assert!(trail.chords().is_empty(), "the trail is left empty: {:?}", trail.chords());

    assert_eq!(hotkeys.follow(&rows, on_linux(&part, &chord("Ctrl+J")), &mut trail), Followed::Waiting);
    assert_eq!(
        hotkeys.follow(&rows, on_linux(&part, &chord("E")), &mut trail),
        Followed::Action(action("part.extrude"))
    );
    assert_eq!(
        hotkeys.follow(&rows, on_linux(&part, &chord("Ctrl+S")), &mut trail),
        Followed::Action(action("general.save"))
    );
    assert_eq!(hotkeys.follow(&rows, on_linux(&part, &chord("J")), &mut trail), Followed::Nothing);
    assert_eq!(hotkeys.action_for(&rows, on_linux(&part, &chord("Q"))), Some(action("part.cut")));

    // A chord that begins a sequence cannot also be a binding of its own where the sequence acts.
    let clash =
        hotkeys.bind(&rows, Platform::Linux, BindRequest { action: action("part.cut"), binding: binding("Ctrl+J") });
    assert!(matches!(clash, BindOutcome::Clash(ref c) if c.holder == action("part.measure")), "{clash:?}");
}

#[test]
fn a_press_in_a_field_reaches_a_binding_with_alt_or_with_a_ctrl_the_field_does_not_keep() {
    let w = Chord::bare(KeyName::W).and(Modifier::Shift);
    let press = |alt, focus| Press { chord: w.clone(), alt, focus };
    assert_eq!(chord_of(&press(AltKey::Free, Focus::Free), PlatformKeys::of(Platform::Linux)), Some(&w));
    assert_eq!(chord_of(&press(AltKey::Held, Focus::Free), PlatformKeys::of(Platform::Linux)), Some(&w));
    assert_eq!(chord_of(&press(AltKey::Held, Focus::Field), PlatformKeys::of(Platform::Linux)), Some(&w));
    assert_eq!(chord_of(&press(AltKey::Free, Focus::Field), PlatformKeys::of(Platform::Linux)), None);
    // Ctrl types nothing: Ctrl+J reaches its binding from a field, Ctrl+W erases a word there on Linux and Windows
    let ctrl = |key| Press { chord: Chord::bare(key).and(Modifier::Command), alt: AltKey::Free, focus: Focus::Field };
    let linux = PlatformKeys::of(Platform::Linux);
    assert!(chord_of(&ctrl(KeyName::J), linux).is_some(), "Ctrl+J from a field did not reach its binding");
    assert_eq!(chord_of(&ctrl(KeyName::W), linux), None, "Ctrl+W left a field of Linux for a binding");
    assert_eq!(chord_of(&ctrl(KeyName::Z), linux), None, "Ctrl+Z left the field it undoes the typing of");
}

/// A BINDING MADE ON ANOTHER SYSTEM ONTO A CHORD THIS ONE KEEPS RUNS NOTHING HERE: Ctrl+W bound on a Mac (Cmd+W there)
/// and carried to Linux, where Ctrl+W erases a word in a field, does not run the tool, as the released program; on the
/// Mac it still runs, the binding kept as the person made it.
#[test]
fn a_binding_of_another_system_on_a_chord_this_one_keeps_runs_nothing_here() {
    let rows = rows();
    let part = AreaId::new("part").unwrap();
    let mut hotkeys = HotkeySettings::default();
    let request = BindRequest { action: action("part.cut"), binding: binding("Ctrl+W") };
    assert_eq!(hotkeys.bind(&rows, Platform::Mac, request), BindOutcome::Bound);
    let ctrl_w = Chord::parse("Ctrl+W").unwrap();
    let mac = KeyPress { area: &part, chord: &ctrl_w, keys: PlatformKeys::of(Platform::Mac) };
    assert_eq!(
        hotkeys.action_for(&rows, mac),
        Some(action("part.cut")),
        "the binding made on a Mac runs nothing there"
    );
    assert_eq!(hotkeys.action_for(&rows, on_linux(&part, &ctrl_w)), None, "Ctrl+W ran a tool on Linux");
    assert_eq!(hotkeys.binding(&rows, &action("part.cut")), binding("Ctrl+W"), "the binding was not kept as made");
}
