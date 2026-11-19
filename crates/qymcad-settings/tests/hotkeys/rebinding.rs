//! REBINDING IS A TABLE OF ACTIONS, KEYS AND THE COMBINATIONS EACH SYSTEM KEEPS. The factory keys are in force until a
//! person touches them; a key moved to another action works and the old one stops; a taken key is a question and each
//! answer leaves the record clean; a system's combination is refused with its reason; the factory keys of the general
//! area are unique and pressable.
//!
//! The rows of the workbenches are `tests/hotkeys.rs::rows`: E extrude, Q cut, F fillet, I measure in the part, E line
//! in the sketch. The general Ctrl letters of this program are rows of the general area, so a tool asking for Ctrl+S or
//! Ctrl+K meets a clash with them (a question), where the released program refused it outright.

use qymcad_home::{Home, Platform};
use qymcad_settings::hotkeys::{
    AreaId, BindOutcome, BindRequest, Bindable, Binding, Chord, ClashChoice, HotkeySettings, KeyName, Modifier,
    PlatformKeys, Rebind, ResetOutcome, general_rows,
};
use qymcad_settings::{FieldId, SettingValue, SettingsChange, SettingsStore};

use crate::{action, binding, key_of, on_linux, rows};

/// What a request to bind is answered with.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Answer {
    /// Taken.
    Bound,
    /// A question: the action named holds a colliding binding.
    Clash(&'static str),
    /// Refused, with the catalogue key of the reason.
    Refused(&'static str),
}

/// One request on one system and its answer, asked of a record with nothing changed.
struct Ask {
    action: &'static str,
    platform: Platform,
    binding: &'static str,
    answer: Answer,
}

const fn ask(platform: Platform, binding: &'static str, answer: Answer) -> Ask {
    Ask { platform, action: "part.extrude", binding, answer }
}

const LINUX: Platform = Platform::Linux;
const WINDOWS: Platform = Platform::Windows;
const MAC: Platform = Platform::Mac;

/// Every case of the released checks of the window's capture and of the systems' tables, with this program's answer.
const ASKS: &[Ask] = &[
    // a free key is free; one letter in another workbench is no clash
    ask(LINUX, "Z", Answer::Bound),
    Ask { platform: LINUX, action: "sketch.line", binding: "F", answer: Answer::Bound },
    Ask { platform: LINUX, action: "sketch.line", binding: "Q", answer: Answer::Bound },
    // a key another tool of the same workbench holds is a question
    ask(LINUX, "F", Answer::Clash("part.fillet")),
    ask(LINUX, "Q", Answer::Clash("part.cut")),
    // what the program and the system keep
    ask(LINUX, "Ctrl+Z", Answer::Refused("hotkeys-reserved")),
    ask(LINUX, "Ctrl+S", Answer::Clash("general.save")),
    ask(LINUX, "Ctrl+K", Answer::Clash("general.search")),
    ask(LINUX, "Space", Answer::Refused("hotkeys-reserved")),
    ask(LINUX, "F1", Answer::Refused("hotkeys-reserved")),
    ask(LINUX, "Enter", Answer::Refused("hotkeys-reserved")),
    ask(LINUX, "Up", Answer::Refused("hotkeys-reserved")),
    // the field's Ctrl letters with Shift as well: its handlers do not look at Shift
    ask(LINUX, "Ctrl+Shift+A", Answer::Refused("hotkeys-reserved")),
    ask(LINUX, "Ctrl+Shift+C", Answer::Refused("hotkeys-reserved")),
    ask(LINUX, "Ctrl+Shift+V", Answer::Refused("hotkeys-reserved")),
    ask(LINUX, "Ctrl+Shift+X", Answer::Refused("hotkeys-reserved")),
    ask(LINUX, "Ctrl+Shift+Y", Answer::Refused("hotkeys-reserved")),
    ask(LINUX, "Ctrl+Shift+Z", Answer::Refused("hotkeys-reserved")),
    ask(LINUX, "Ctrl+Shift+S", Answer::Clash("general.save-as")),
    ask(LINUX, "Shift+X", Answer::Bound),
    // Linux and Windows: the field erases under Ctrl with H, U, W, Shift or not; the bare letters stay free
    ask(LINUX, "Ctrl+H", Answer::Refused("hotkeys-field-edits")),
    ask(LINUX, "Ctrl+Shift+H", Answer::Refused("hotkeys-field-edits")),
    ask(LINUX, "Ctrl+U", Answer::Refused("hotkeys-field-edits")),
    ask(LINUX, "Ctrl+Shift+U", Answer::Refused("hotkeys-field-edits")),
    ask(LINUX, "Ctrl+Shift+W", Answer::Refused("hotkeys-field-edits")),
    ask(WINDOWS, "Ctrl+H", Answer::Refused("hotkeys-field-edits")),
    ask(WINDOWS, "Ctrl+Shift+H", Answer::Refused("hotkeys-field-edits")),
    ask(WINDOWS, "Ctrl+U", Answer::Refused("hotkeys-field-edits")),
    ask(WINDOWS, "Ctrl+W", Answer::Refused("hotkeys-field-edits")),
    ask(WINDOWS, "Ctrl+Shift+W", Answer::Refused("hotkeys-field-edits")),
    ask(LINUX, "U", Answer::Bound),
    ask(WINDOWS, "U", Answer::Bound),
    // a Mac: Cmd+H and Cmd+Q exactly, Cmd+U and Cmd+W free, the program's own letters as everywhere
    ask(MAC, "Ctrl+H", Answer::Refused("hotkeys-os-hide")),
    ask(MAC, "Ctrl+Q", Answer::Refused("hotkeys-os-quit")),
    ask(MAC, "Ctrl+Shift+H", Answer::Bound),
    ask(MAC, "Ctrl+U", Answer::Bound),
    ask(MAC, "Ctrl+W", Answer::Bound),
    ask(MAC, "Ctrl+S", Answer::Clash("general.save")),
    // a Mac's field under Control: the erasers with Shift too, the caret keys without it
    ask(MAC, "Control+H", Answer::Refused("hotkeys-mac-field-edits")),
    ask(MAC, "Control+Shift+W", Answer::Refused("hotkeys-mac-field-edits")),
    ask(MAC, "Control+Ctrl+U", Answer::Refused("hotkeys-mac-field-edits")),
    ask(MAC, "Control+A", Answer::Refused("hotkeys-mac-field-edits")),
    ask(MAC, "Control+N", Answer::Refused("hotkeys-mac-field-edits")),
    ask(MAC, "Control+Shift+A", Answer::Bound),
    // what macOS keeps for itself, each exactly
    ask(MAC, "Ctrl+Shift+3", Answer::Refused("hotkeys-os-system")),
    ask(MAC, "Ctrl+Shift+4", Answer::Refused("hotkeys-os-system")),
    ask(MAC, "Ctrl+Shift+5", Answer::Refused("hotkeys-os-system")),
    ask(MAC, "Ctrl+Shift+Q", Answer::Refused("hotkeys-os-system")),
    ask(MAC, "Control+Ctrl+Q", Answer::Refused("hotkeys-os-system")),
    ask(MAC, "Control+F3", Answer::Refused("hotkeys-os-system")),
    ask(MAC, "Control+F8", Answer::Refused("hotkeys-os-system")),
    ask(MAC, "Ctrl+3", Answer::Bound),
    ask(MAC, "Ctrl+Shift+6", Answer::Bound),
    ask(MAC, "Control+F9", Answer::Bound),
    ask(MAC, "Control+J", Answer::Bound),
    ask(MAC, "Control+Ctrl+J", Answer::Bound),
    ask(MAC, "Control+Shift+F3", Answer::Bound),
    // the Mac's Control key exists nowhere else
    ask(LINUX, "Control+J", Answer::Refused("hotkeys-mac-only")),
    ask(WINDOWS, "Control+J", Answer::Refused("hotkeys-mac-only")),
    ask(LINUX, "Control+Ctrl+J", Answer::Refused("hotkeys-mac-only")),
    ask(WINDOWS, "Control+Ctrl+J", Answer::Refused("hotkeys-mac-only")),
];

impl Answer {
    /// The answer as the failures name it.
    fn spelled(self) -> String {
        match self {
            Answer::Bound => "bound".to_owned(),
            Answer::Clash(holder) => format!("a clash with {holder}"),
            Answer::Refused(why) => format!("refused: {why}"),
        }
    }
}

/// An outcome as the failures name it, spelled as [`Answer::spelled`] spells the expected one.
fn answered(outcome: BindOutcome) -> String {
    match outcome {
        BindOutcome::Bound => "bound".to_owned(),
        BindOutcome::Clash(clash) => format!("a clash with {}", clash.holder),
        BindOutcome::Refused(phrase) => format!("refused: {}", key_of(&phrase).as_str()),
    }
}

#[test]
fn every_request_to_bind_is_answered_as_the_table_of_its_system_says() {
    let rows = rows();
    let mut wrong = Vec::new();
    for asked in ASKS {
        let mut hotkeys = HotkeySettings::default();
        let request = BindRequest { action: action(asked.action), binding: binding(asked.binding) };
        let got = answered(hotkeys.bind(&rows, asked.platform, request));
        let want = asked.answer.spelled();
        if got != want {
            let on = asked.platform;
            wrong.push(format!("{} for {} on {on:?}: {got}, expected {want}", asked.binding, asked.action));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// THE FACTORY LAYOUT IS IN FORCE until a person touches it; a key moved works and the old one stops; the move lives
/// in the settings and survives a restart; the factory keys of the area come back at once.
#[test]
fn a_key_moved_takes_over_survives_a_restart_and_the_factory_keys_come_back() {
    let rows = rows();
    let part = AreaId::new("part").unwrap();
    let sketch = AreaId::new("sketch").unwrap();
    let chord = |text: &str| Chord::parse(text).unwrap();
    let factory = HotkeySettings::default();
    assert_eq!(
        factory.action_for(&rows, on_linux(&part, &chord("E"))),
        Some(action("part.extrude")),
        "E in a part extrudes"
    );
    assert_eq!(
        factory.action_for(&rows, on_linux(&sketch, &chord("E"))),
        Some(action("sketch.line")),
        "E in a sketch draws"
    );
    assert_eq!(factory.action_for(&rows, on_linux(&part, &chord("Z"))), None, "a free key means nothing");
    assert!(factory.changed().is_empty(), "the factory layout is stored");

    let mut moved = HotkeySettings::default();
    let request = BindRequest { action: action("part.extrude"), binding: binding("J") };
    assert_eq!(moved.bind(&rows, Platform::Linux, request), BindOutcome::Bound);
    assert_eq!(
        moved.action_for(&rows, on_linux(&part, &chord("J"))),
        Some(action("part.extrude")),
        "the new key does nothing"
    );
    assert_eq!(moved.action_for(&rows, on_linux(&part, &chord("E"))), None, "the old key still extrudes");
    assert_eq!(moved.changed(), vec![action("part.extrude")], "only the difference is stored");

    let root = crate::scratch("ported-rebind-restart");
    let mut store = SettingsStore::open(Home::under(root.clone())).store;
    store.apply(SettingsChange { field: FieldId::Hotkeys, value: SettingValue::Hotkeys(moved.clone()) }).unwrap();
    let again = SettingsStore::open(Home::under(root)).store;
    assert_eq!(again.settings().hotkeys.binding(&rows, &action("part.extrude")), binding("J"), "the move was lost");

    moved.reset_area(&rows, &part);
    assert_eq!(
        moved.action_for(&rows, on_linux(&part, &chord("E"))),
        Some(action("part.extrude")),
        "the factory E is not back"
    );
    assert!(moved.changed().is_empty(), "the reset left {:?}", moved.changed());
}

/// A CHORD OF A TOOL BESIDE A GENERAL ONE RUNS ONLY THE TOOL: the released program refused Ctrl+Shift+K to a tool
/// because its search did not look at Shift and both would have run. Here a chord runs the action bound to exactly it.
#[test]
fn a_tool_on_ctrl_shift_k_runs_alone_and_ctrl_k_still_searches() {
    let rows = rows();
    let part = AreaId::new("part").unwrap();
    let mut hotkeys = HotkeySettings::default();
    let request = BindRequest { action: action("part.extrude"), binding: binding("Ctrl+Shift+K") };
    assert_eq!(hotkeys.bind(&rows, Platform::Linux, request), BindOutcome::Bound);
    let chord = |text: &str| Chord::parse(text).unwrap();
    assert_eq!(hotkeys.action_for(&rows, on_linux(&part, &chord("Ctrl+Shift+K"))), Some(action("part.extrude")));
    assert_eq!(hotkeys.action_for(&rows, on_linux(&part, &chord("Ctrl+K"))), Some(action("general.search")));
}

/// EACH ANSWER TO A CLASH LEAVES THE RECORD CLEAN. Swap gives each the other's key, and swapping back stores nothing;
/// Take leaves the holder with no key and the old key of the asking action runs nothing; a reset onto a key another
/// action holds is a question and changes nothing until answered; a reset onto a free key is applied at once.
#[test]
fn every_answer_to_a_clash_leaves_the_record_clean() {
    let rows = rows();
    let part = AreaId::new("part").unwrap();
    let chord = |text: &str| Chord::parse(text).unwrap();
    let extrude = action("part.extrude");
    let fillet = action("part.fillet");
    let ask_f = |hotkeys: &mut HotkeySettings| {
        let request = BindRequest { action: extrude.clone(), binding: binding("F") };
        match hotkeys.bind(&rows, Platform::Linux, request) {
            BindOutcome::Clash(clash) => clash,
            other @ (BindOutcome::Bound | BindOutcome::Refused(_)) => panic!("F asked for the extrusion: {other:?}"),
        }
    };

    let mut swapped = HotkeySettings::default();
    let clash = ask_f(&mut swapped);
    swapped.settle(&rows, clash, ClashChoice::Swap);
    assert_eq!(swapped.action_for(&rows, on_linux(&part, &chord("F"))), Some(extrude.clone()));
    assert_eq!(swapped.action_for(&rows, on_linux(&part, &chord("E"))), Some(fillet.clone()));
    let ResetOutcome::Clash(back) = swapped.reset(&rows, &extrude) else { panic!("E held, the reset asked nothing") };
    assert_eq!(back.holder, fillet);
    assert_eq!(swapped.binding(&rows, &extrude), binding("F"), "the reset changed the key before the answer");
    swapped.settle(&rows, back, ClashChoice::Swap);
    assert!(swapped.changed().is_empty(), "swapped back and the record holds {:?}", swapped.changed());

    let mut taken = HotkeySettings::default();
    let clash = ask_f(&mut taken);
    taken.settle(&rows, clash, ClashChoice::Unbind);
    assert_eq!(taken.action_for(&rows, on_linux(&part, &chord("F"))), Some(extrude.clone()));
    assert_eq!(taken.binding(&rows, &fillet), Binding::Unbound, "the fillet kept a key");
    assert_eq!(
        taken.action_for(&rows, on_linux(&part, &chord("E"))),
        None,
        "the old key of the extrusion runs something"
    );
    let ResetOutcome::Clash(held) = taken.reset(&rows, &fillet) else { panic!("F is held by the extrusion") };
    assert_eq!(held.holder, extrude);
    assert_eq!(taken.reset(&rows, &extrude), ResetOutcome::Reset, "E is free and the reset asked");
    assert_eq!(taken.reset(&rows, &fillet), ResetOutcome::Reset, "F is free once the extrusion is back on E");
    assert!(taken.changed().is_empty(), "both reset and the record holds {:?}", taken.changed());
}

/// THE GENERAL ROWS: every action has a name of its own, never its key's letter (after a move `general.e = W` would
/// lie about itself); no two factory keys of the area collide; every rebindable one is a key a binding can carry.
#[test]
fn the_general_rows_are_named_apart_and_their_factory_keys_never_collide() {
    let general = general_rows();
    let mut wrong = Vec::new();
    for (at, row) in general.iter().enumerate() {
        let code = row.action.action.as_str();
        if code.len() < 2 {
            wrong.push(format!("{} is named by a letter", row.action));
        }
        for other in &general[..at] {
            if other.action == row.action {
                wrong.push(format!("{} is declared twice", row.action));
            }
            if other.factory.overlaps(&row.factory) {
                wrong.push(format!("{} and {} both stand on {}", other.action, row.action, row.factory));
            }
        }
        let pressable = row.factory.chords().iter().all(|chord| chord.key.bindable() == Bindable::Free);
        if row.rebind == Rebind::Free && !pressable {
            wrong.push(format!("{} is rebindable and its factory key {} carries no binding", row.action, row.factory));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// EVERY SYSTEM READS ITS OWN TABLE: a Windows rule never has to be a Linux one too.
#[test]
fn every_system_reads_its_own_table() {
    for platform in Platform::ALL {
        assert_eq!(PlatformKeys::of(platform).platform, platform, "{platform:?} reads another system's table");
    }
}

/// THE SPELLINGS: a chord reads back as written whatever the order of its modifiers; the Mac's Control key is recorded
/// as itself, apart from the command key; what spells no chord - a modifier alone among them, which a keyboard reports
/// as a key going down - is refused.
#[test]
fn a_chord_reads_back_as_written_and_a_modifier_alone_is_no_key() {
    let mut wrong = Vec::new();
    for spelled in ["W", "Shift+W", "Ctrl+W", "Ctrl+Shift+F5", "7", "Control+J", "Control+Ctrl+J"] {
        let back = Chord::parse(spelled).map(|chord| chord.portable());
        if back.as_deref() != Some(spelled) {
            wrong.push(format!("{spelled} reads back as {back:?}"));
        }
    }
    let control = Chord::bare(KeyName::J).and(Modifier::Control);
    if Chord::parse("Control+J") != Some(control.clone()) {
        wrong.push("Control+J is not the Mac's Control with J".to_owned());
    }
    let both = control.clone().and(Modifier::Command);
    if Chord::parse("Ctrl+J") == Some(control) || Chord::parse("Control+Ctrl+J") != Some(both) {
        wrong.push("the Mac's Control key is taken for the command key".to_owned());
    }
    if Chord::parse("Shift+Ctrl+W") != Chord::parse("Ctrl+Shift+W") {
        wrong.push("the order of the modifiers changed the chord".to_owned());
    }
    for refused in ["", "Ctrl+", "Ctrl+Z / Ctrl+Y", "Hyper+W", "NoSuchKey", "Alt+W"] {
        if Chord::parse(refused).is_some() {
            wrong.push(format!("{refused:?} was read as a chord"));
        }
    }
    for modifier in ["Shift", "Ctrl", "Control", "Alt", "Cmd", "Super"] {
        if KeyName::parse(modifier).is_some() {
            wrong.push(format!("the modifier {modifier} is a key of its own"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
