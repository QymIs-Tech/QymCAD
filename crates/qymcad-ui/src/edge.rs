//! The edge between the toolkit and the program: the toolkit lays out and draws in `f32` points, the view computes in
//! `f64`. A point or a rectangle crosses here, narrowed once ([`qymcad_math::single`]); whether the view is seen at a
//! point of the toolkit; the modifiers a selection reads, and a key with its modifiers as a chord of the settings and
//! back, are taken here from the toolkit's.

use egui::{Pos2, Rect};
use qymcad_select::{Command, Modifiers, Shift};
use qymcad_settings::hotkeys::{Chord, KeyName, Modifier};
use qymcad_view::{ScreenPoint, ScreenRect};

/// A point of the view as a point of the toolkit.
#[must_use]
pub fn pos_of(point: ScreenPoint) -> Pos2 {
    Pos2 { x: qymcad_math::single(point.x), y: qymcad_math::single(point.y) }
}

/// A point of the toolkit as a point of the view.
#[must_use]
pub fn screen_of(point: Pos2) -> ScreenPoint {
    ScreenPoint { x: f64::from(point.x), y: f64::from(point.y) }
}

/// A rectangle of the view as the toolkit's.
#[must_use]
pub fn rect_of(rect: ScreenRect) -> Rect {
    Rect { min: pos_of(rect.min), max: pos_of(rect.max) }
}

/// A rectangle of the toolkit as the view's.
#[must_use]
pub fn screen_rect_of(rect: Rect) -> ScreenRect {
    ScreenRect { min: screen_of(rect.min), max: screen_of(rect.max) }
}

/// Whether the view, laid in `view`, is itself seen at `at`: inside it, and no layer over the back there (a box,
/// a popup, a window) - the view is a panel at the back.
#[must_use]
pub fn view_seen_at(ctx: &egui::Context, view: Rect, at: Pos2) -> bool {
    view.contains(at) && ctx.layer_id_at(at).is_none_or(|layer| layer.order == egui::Order::Background)
}

/// The modifiers a selection reads, from the toolkit's: Shift, and Ctrl or the command key of a Mac, which add to a
/// selection alike in the view and in the tree.
#[must_use]
pub fn selection_modifiers(held: egui::Modifiers) -> Modifiers {
    Modifiers {
        shift: if held.shift { Shift::Held } else { Shift::Up },
        command: if held.ctrl || held.command { Command::Held } else { Command::Up },
    }
}

/// A key the toolkit reports pressed, with the modifiers held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pressed {
    /// The key.
    pub key: egui::Key,
    /// The modifiers held.
    pub modifiers: egui::Modifiers,
}

/// THE CHORD of a key the toolkit reports with its modifiers, Alt aside; none for a key no binding can name. The
/// toolkit reports the command key as `command` everywhere and the physical Ctrl key as `ctrl`: off a Mac they are
/// one key, on a Mac `command` is Cmd (`mac_cmd`) and `ctrl` is Control. So Control is `ctrl` that is not the command
/// key, or `ctrl` held beside Cmd.
#[must_use]
pub fn pressed_chord(pressed: Pressed) -> Option<Chord> {
    let held = pressed.modifiers;
    let mut chord = Chord::bare(key_name(pressed.key)?);
    if held.command {
        chord = chord.and(Modifier::Command);
    }
    if held.ctrl && (held.mac_cmd || !held.command) {
        chord = chord.and(Modifier::Control);
    }
    if held.shift {
        chord = chord.and(Modifier::Shift);
    }
    Some(chord)
}

/// THE PRESS OF A CHORD as the toolkit reports it on a Mac, the one system with both keys: the command key as Cmd
/// (`mac_cmd` and `command`), Control as the physical Ctrl key. [`pressed_chord`] reads it back as the same chord.
#[must_use]
pub fn press_of(chord: &Chord) -> Pressed {
    let mut modifiers = egui::Modifiers::NONE;
    for modifier in &chord.modifiers {
        modifiers |= match modifier {
            Modifier::Command => egui::Modifiers::MAC_CMD | egui::Modifiers::COMMAND,
            Modifier::Control => egui::Modifiers::CTRL,
            Modifier::Shift => egui::Modifiers::SHIFT,
        };
    }
    Pressed { key: key_of(chord.key), modifiers }
}

/// The name the settings give a key of the toolkit; none for a key no binding names (the toolkit names about a
/// hundred, punctuation among them). Read through [`key_of`], so the two directions are one table.
fn key_name(key: egui::Key) -> Option<KeyName> {
    KeyName::all().into_iter().find(|name| key_of(*name) == key)
}

/// The toolkit's key of a key the settings name.
fn key_of(name: KeyName) -> egui::Key {
    use egui::Key as K;
    match name {
        KeyName::A => K::A,
        KeyName::B => K::B,
        KeyName::C => K::C,
        KeyName::D => K::D,
        KeyName::E => K::E,
        KeyName::F => K::F,
        KeyName::G => K::G,
        KeyName::H => K::H,
        KeyName::I => K::I,
        KeyName::J => K::J,
        KeyName::K => K::K,
        KeyName::L => K::L,
        KeyName::M => K::M,
        KeyName::N => K::N,
        KeyName::O => K::O,
        KeyName::P => K::P,
        KeyName::Q => K::Q,
        KeyName::R => K::R,
        KeyName::S => K::S,
        KeyName::T => K::T,
        KeyName::U => K::U,
        KeyName::V => K::V,
        KeyName::W => K::W,
        KeyName::X => K::X,
        KeyName::Y => K::Y,
        KeyName::Z => K::Z,
        KeyName::Num0 => K::Num0,
        KeyName::Num1 => K::Num1,
        KeyName::Num2 => K::Num2,
        KeyName::Num3 => K::Num3,
        KeyName::Num4 => K::Num4,
        KeyName::Num5 => K::Num5,
        KeyName::Num6 => K::Num6,
        KeyName::Num7 => K::Num7,
        KeyName::Num8 => K::Num8,
        KeyName::Num9 => K::Num9,
        KeyName::F1 => K::F1,
        KeyName::F2 => K::F2,
        KeyName::F3 => K::F3,
        KeyName::F4 => K::F4,
        KeyName::F5 => K::F5,
        KeyName::F6 => K::F6,
        KeyName::F7 => K::F7,
        KeyName::F8 => K::F8,
        KeyName::F9 => K::F9,
        KeyName::F10 => K::F10,
        KeyName::F11 => K::F11,
        KeyName::F12 => K::F12,
        KeyName::Escape => K::Escape,
        KeyName::Enter => K::Enter,
        KeyName::Tab => K::Tab,
        KeyName::Space => K::Space,
        KeyName::Backspace => K::Backspace,
        KeyName::Delete => K::Delete,
        KeyName::Insert => K::Insert,
        KeyName::Home => K::Home,
        KeyName::End => K::End,
        KeyName::PageUp => K::PageUp,
        KeyName::PageDown => K::PageDown,
        KeyName::ArrowUp => K::ArrowUp,
        KeyName::ArrowDown => K::ArrowDown,
        KeyName::ArrowLeft => K::ArrowLeft,
        KeyName::ArrowRight => K::ArrowRight,
    }
}
