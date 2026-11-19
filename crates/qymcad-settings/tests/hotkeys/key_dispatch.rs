//! THE DISPATCHER HEARS BINDINGS, NOT RAW KEYS. A press becomes a chord by one rule ([`chord_of`]): a bare letter
//! with no field focused, Alt with a letter from a field (a field does not type it), a Ctrl chord from a field as it
//! is (Ctrl types nothing); then the chord runs the action bound to exactly it, so Shift is part of the key, a
//! modifier nobody asked for stops a bare key, a key moved away from its factory letter is heard there and nowhere
//! else, and an action left without a key is run by no key.
//!
//! The case "Ctrl+J from a field" is the released answer; `chord_of` of this crate hands a press without Alt in a
//! field to the field whatever its modifiers, so the case is red until the rule takes a Ctrl chord from a field.
//!
//! The rows are `tests/hotkeys.rs::rows`: the cut stands on Q in the part, as the re-pick of the contour stood on U in
//! the released check.

use qymcad_home::Platform;
use qymcad_settings::hotkeys::{
    AltKey, AreaId, BindOutcome, BindRequest, Chord, Focus, HotkeySettings, KeyPress, PlatformKeys, Press, chord_of,
};

use crate::{action, binding, rows};

/// Where the cut is bound before the press.
#[derive(Clone, Copy)]
enum Cut {
    /// On its factory Q.
    Factory,
    /// On a binding asked for on a system.
    On {
        /// The binding's spelling.
        binding: &'static str,
        /// The system it is asked on.
        platform: Platform,
    },
}

/// What a press runs in the part.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Runs {
    /// The cut.
    Cut,
    /// Nothing.
    Nothing,
}

/// One press and what it runs.
struct Case {
    what: &'static str,
    cut: Cut,
    chord: &'static str,
    alt: AltKey,
    focus: Focus,
    runs: Runs,
}

const LINUX: Platform = Platform::Linux;
const MAC: Platform = Platform::Mac;

const CASES: &[Case] = &[
    Case {
        what: "bare Q, no field",
        cut: Cut::Factory,
        chord: "Q",
        alt: AltKey::Free,
        focus: Focus::Free,
        runs: Runs::Cut,
    },
    Case {
        what: "Q typed in a field",
        cut: Cut::Factory,
        chord: "Q",
        alt: AltKey::Free,
        focus: Focus::Field,
        runs: Runs::Nothing,
    },
    Case {
        what: "Alt+Q from a field",
        cut: Cut::Factory,
        chord: "Q",
        alt: AltKey::Held,
        focus: Focus::Field,
        runs: Runs::Cut,
    },
    Case {
        what: "Alt+Q, no field",
        cut: Cut::Factory,
        chord: "Q",
        alt: AltKey::Held,
        focus: Focus::Free,
        runs: Runs::Cut,
    },
    Case {
        what: "moved to G, G",
        cut: Cut::On { binding: "G", platform: LINUX },
        chord: "G",
        alt: AltKey::Free,
        focus: Focus::Free,
        runs: Runs::Cut,
    },
    Case {
        what: "moved to G, Q",
        cut: Cut::On { binding: "G", platform: LINUX },
        chord: "Q",
        alt: AltKey::Free,
        focus: Focus::Free,
        runs: Runs::Nothing,
    },
    Case {
        what: "on Ctrl+J, bare J",
        cut: Cut::On { binding: "Ctrl+J", platform: LINUX },
        chord: "J",
        alt: AltKey::Free,
        focus: Focus::Free,
        runs: Runs::Nothing,
    },
    Case {
        what: "on Ctrl+J, Ctrl+J, no field",
        cut: Cut::On { binding: "Ctrl+J", platform: LINUX },
        chord: "Ctrl+J",
        alt: AltKey::Free,
        focus: Focus::Free,
        runs: Runs::Cut,
    },
    Case {
        what: "on Ctrl+J, Ctrl+J from a field",
        cut: Cut::On { binding: "Ctrl+J", platform: LINUX },
        chord: "Ctrl+J",
        alt: AltKey::Free,
        focus: Focus::Field,
        runs: Runs::Cut,
    },
    Case {
        what: "on Ctrl+J, bare J from a field",
        cut: Cut::On { binding: "Ctrl+J", platform: LINUX },
        chord: "J",
        alt: AltKey::Free,
        focus: Focus::Field,
        runs: Runs::Nothing,
    },
    Case {
        what: "on Shift+G, bare G",
        cut: Cut::On { binding: "Shift+G", platform: LINUX },
        chord: "G",
        alt: AltKey::Free,
        focus: Focus::Free,
        runs: Runs::Nothing,
    },
    Case {
        what: "on Shift+G, Shift+G",
        cut: Cut::On { binding: "Shift+G", platform: LINUX },
        chord: "Shift+G",
        alt: AltKey::Free,
        focus: Focus::Free,
        runs: Runs::Cut,
    },
    Case {
        what: "Ctrl+Q is not Q",
        cut: Cut::Factory,
        chord: "Ctrl+Q",
        alt: AltKey::Free,
        focus: Focus::Free,
        runs: Runs::Nothing,
    },
    Case {
        what: "the Mac's Control+J is not Cmd+J",
        cut: Cut::On { binding: "Ctrl+J", platform: MAC },
        chord: "Control+J",
        alt: AltKey::Free,
        focus: Focus::Free,
        runs: Runs::Nothing,
    },
    Case {
        what: "the Mac's Control+Q is not Q",
        cut: Cut::Factory,
        chord: "Control+Q",
        alt: AltKey::Free,
        focus: Focus::Free,
        runs: Runs::Nothing,
    },
    Case {
        what: "on the Mac's Control+J, Control+J",
        cut: Cut::On { binding: "Control+J", platform: MAC },
        chord: "Control+J",
        alt: AltKey::Free,
        focus: Focus::Free,
        runs: Runs::Cut,
    },
    Case {
        what: "left with no key, Q",
        cut: Cut::On { binding: "", platform: LINUX },
        chord: "Q",
        alt: AltKey::Free,
        focus: Focus::Free,
        runs: Runs::Nothing,
    },
];

#[test]
fn a_press_runs_the_binding_of_exactly_its_chord_and_a_field_keeps_its_letters() {
    let rows = rows();
    let part = AreaId::new("part").unwrap();
    let cut = action("part.cut");
    let mut wrong = Vec::new();
    for case in CASES {
        let mut hotkeys = HotkeySettings::default();
        if let Cut::On { binding: spelled, platform } = case.cut {
            let request = BindRequest { action: cut.clone(), binding: binding(spelled) };
            let outcome = hotkeys.bind(&rows, platform, request);
            if outcome != BindOutcome::Bound {
                wrong.push(format!("{}: the cut was not bound to {spelled:?}: {outcome:?}", case.what));
                continue;
            }
        }
        let system = match case.cut {
            Cut::On { platform, .. } => platform,
            Cut::Factory => Platform::Linux,
        };
        let press = Press { chord: Chord::parse(case.chord).unwrap(), alt: case.alt, focus: case.focus };
        let keys = PlatformKeys::of(system);
        let ran =
            chord_of(&press, keys).and_then(|chord| hotkeys.action_for(&rows, KeyPress { area: &part, chord, keys }));
        let runs = if ran.as_ref() == Some(&cut) { Runs::Cut } else { Runs::Nothing };
        if ran.is_some() && runs == Runs::Nothing {
            wrong.push(format!("{}: ran {ran:?}", case.what));
        } else if runs != case.runs {
            wrong.push(format!("{}: {runs:?}, expected {:?}", case.what, case.runs));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
