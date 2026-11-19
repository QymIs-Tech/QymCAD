//! The edge between the toolkit and the program: the modifiers a selection reads, over all 32 combinations of the
//! keys the toolkit reports; points and rectangles carried across and back over a sweep of the screen's range; every
//! chord of the settings pressed and read back, and the Mac's keys read as the released program read them.

use egui::{Key, Modifiers};
use qymcad_select::{Command, Shift};
use qymcad_settings::hotkeys::{Chord, KeyName, Modifier};
use qymcad_ui::{Pressed, pos_of, press_of, pressed_chord, rect_of, screen_of, screen_rect_of, selection_modifiers};
use qymcad_view::{ScreenPoint, ScreenRect};

/// EVERY KEY THAT ADDS TO A SELECTION ADDS IN THE VIEW AND IN THE TREE ALIKE, over every combination of Shift, Ctrl,
/// Alt, the Mac's command key and the toolkit's command flag: Shift reads as Shift; Ctrl or the command flag reads as
/// the command (Linux and Windows set both for Ctrl, a Mac sets the flag with its command key and Ctrl alone without
/// it); Alt and the Mac key alone add nothing.
#[test]
fn ctrl_and_the_command_key_add_to_a_selection_alike() {
    let mut wrong = Vec::new();
    for bits in 0_u8..32 {
        let keys = Modifiers {
            alt: bits & 1 != 0,
            ctrl: bits & 2 != 0,
            shift: bits & 4 != 0,
            mac_cmd: bits & 8 != 0,
            command: bits & 16 != 0,
        };
        let shift = if keys.shift { Shift::Held } else { Shift::Up };
        let command = if keys.ctrl || keys.command { Command::Held } else { Command::Up };
        let read = selection_modifiers(keys);
        if read.shift != shift || read.command != command {
            wrong.push(format!("{keys:?}: {read:?}"));
        }
    }
    let linux_ctrl = Modifiers { ctrl: true, command: true, ..Modifiers::NONE };
    for keys in [linux_ctrl, Modifiers::COMMAND, Modifiers::MAC_CMD | Modifiers::COMMAND] {
        if selection_modifiers(keys).command != Command::Held {
            wrong.push(format!("{keys:?} does not add"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Numbers across the screen's range, both signs, most of them not held exactly in single precision.
fn sweep() -> Vec<f64> {
    let mut values = vec![0.0];
    for exponent in -3..=4 {
        for mantissa in [1.0, 1.1, 3.3, 7.77, 9.999] {
            let value = mantissa * 10_f64.powi(exponent);
            values.push(value);
            values.push(-value);
        }
    }
    values
}

/// A POINT OF THE VIEW CROSSES TO THE TOOLKIT as the one narrowing rounds each coordinate, and comes back within half
/// a step of single precision.
#[test]
fn a_point_crosses_the_edge_and_back() {
    let values = sweep();
    let mut wrong = Vec::new();
    for &x in &values {
        for &y in &values {
            let point = ScreenPoint { x, y };
            let pos = pos_of(point);
            if pos != egui::pos2(qymcad_math::single(x), qymcad_math::single(y)) {
                wrong.push(format!("{point:?} crossed as {pos:?}"));
            }
            let back = screen_of(pos);
            let near = |was: f64, came: f64| (came - was).abs() <= was.abs() * f64::from(f32::EPSILON) / 2.0;
            if !near(x, back.x) || !near(y, back.y) {
                wrong.push(format!("{point:?} came back {back:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong, first {:?}", wrong.len(), wrong.first());
}

/// A RECTANGLE OF THE VIEW CROSSES CORNER BY CORNER: its corners cross as points, each to its own corner, and come
/// back as the points do.
#[test]
fn a_rectangle_crosses_corner_by_corner() {
    let values = sweep();
    let mut wrong = Vec::new();
    for (&low, &high) in values.iter().zip(values.iter().rev()) {
        let rect = ScreenRect { min: ScreenPoint { x: low, y: high }, max: ScreenPoint { x: high, y: low } };
        let crossed = rect_of(rect);
        if crossed.min != pos_of(rect.min) || crossed.max != pos_of(rect.max) {
            wrong.push(format!("{rect:?} crossed as {crossed:?}"));
        }
        let back = screen_rect_of(crossed);
        if back.min != screen_of(crossed.min) || back.max != screen_of(crossed.max) {
            wrong.push(format!("{rect:?} came back {back:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// EVERY CHORD OF THE SETTINGS CROSSES THE EDGE AND BACK: every key a binding names under every set of Command,
/// Control and Shift, pressed as the toolkit reports it and read back as the same chord.
#[test]
fn every_chord_is_pressed_and_read_back_as_itself() {
    let mut wrong = Vec::new();
    for key in KeyName::all() {
        for bits in 0_u8..8 {
            let mut chord = Chord::bare(key);
            for (bit, modifier) in [(1, Modifier::Command), (2, Modifier::Control), (4, Modifier::Shift)] {
                if bits & bit != 0 {
                    chord = chord.and(modifier);
                }
            }
            let pressed = press_of(&chord);
            if pressed_chord(pressed).as_ref() != Some(&chord) {
                wrong.push(format!("{chord:?} pressed as {pressed:?} reads {:?}", pressed_chord(pressed)));
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong, first {:?}", wrong.len(), wrong.first());
}

/// A press and the chord it must read.
struct Reads {
    what: &'static str,
    modifiers: Modifiers,
    held: &'static [Modifier],
}

/// THE MAC'S CONTROL KEY IS READ AS ITSELF, as the released program read it: Control alone is Control, beside Cmd it
/// is both; Cmd is the command key; off a Mac the Ctrl key is the command key and nothing else; Alt adds nothing.
#[test]
fn the_macs_control_key_is_read_as_itself() {
    let rows = [
        Reads { what: "Control alone (a Mac)", modifiers: Modifiers::CTRL, held: &[Modifier::Control] },
        Reads {
            what: "Control beside Cmd (a Mac)",
            modifiers: Modifiers { ctrl: true, mac_cmd: true, command: true, ..Modifiers::NONE },
            held: &[Modifier::Control, Modifier::Command],
        },
        Reads { what: "Cmd (a Mac)", modifiers: Modifiers::MAC_CMD | Modifiers::COMMAND, held: &[Modifier::Command] },
        Reads {
            what: "Ctrl (Linux, Windows)",
            modifiers: Modifiers { ctrl: true, command: true, ..Modifiers::NONE },
            held: &[Modifier::Command],
        },
        Reads { what: "the command flag alone", modifiers: Modifiers::COMMAND, held: &[Modifier::Command] },
        Reads { what: "Alt", modifiers: Modifiers::ALT, held: &[] },
    ];
    let wrong: Vec<String> = rows
        .iter()
        .filter_map(|row| {
            let mut chord = Chord::bare(KeyName::J);
            for modifier in row.held {
                chord = chord.and(*modifier);
            }
            let read = pressed_chord(Pressed { key: Key::J, modifiers: row.modifiers });
            (read.as_ref() != Some(&chord)).then(|| format!("{}: {read:?}", row.what))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}
