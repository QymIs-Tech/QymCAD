//! The combinations each system keeps: one table per system, holding every combination a binding is refused on that
//! system, so a new rule for one of them is a row in its table, not a condition threaded through the rebinding code.
//!
//! What each table holds, and who takes the key first:
//!
//! * a text field: egui erases with Ctrl+H, Ctrl+U and Ctrl+W on Linux and Windows; on a Mac it erases with
//!   Control+H/K/U/W and walks the caret with Control+A/B/E/F/N/P - a tool there would run while the expression lost a
//!   word or the caret jumped. On every system it selects, copies, cuts, pastes, undoes and redoes with Ctrl+A/C/X/V/Z/Y,
//!   with or without Shift;
//! * the system and the window: on a Mac the application menu hides the program on Cmd+H and quits it on Cmd+Q, and
//!   macOS itself takes the screenshots (Shift+Cmd+3/4/5), logging out (Shift+Cmd+Q), locking the screen
//!   (Control+Cmd+Q) and the keyboard-navigation keys (Control+F3..F8).
//!
//! The keys that cannot carry a binding at all (Space, F1, F2, Enter, Esc, Tab, the arrows) are the program's rule, not
//! a system's, and stay with [`super::KeyName::bindable`].

use qymcad_home::Platform;
use qymcad_phrase::{Key, key};

use super::chord::{Chord, Modifier};

/// Which presses a kept row stands for besides its own combination.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    /// Only this combination: a menu item answers to its exact chord, so Shift+Cmd+H is not Cmd+H.
    Exact,
    /// This combination with any other modifier held as well: a field erasing under Ctrl does not look at Shift.
    Any,
    /// The same, except with Shift: the caret keys of a Mac field ask for Control without Shift.
    AnyButShift,
}

/// One combination a system keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kept {
    /// The combination in the stored spelling.
    pub chord: &'static str,
    /// Which presses it covers.
    pub held: Held,
    /// Why it is kept: the catalogue key of the words shown.
    pub why: Key,
}

impl Kept {
    /// A row of a table.
    const fn new(chord: &'static str, held: Held, why: Key) -> Kept {
        Kept { chord, held, why }
    }

    /// Whether `pressed` is this row's combination, with what else `held` allows.
    #[must_use]
    pub fn covers(&self, pressed: &Chord) -> bool {
        let Some(kept) = Chord::parse(self.chord) else { return false };
        if kept.key != pressed.key {
            return false;
        }
        let wanted_held = kept.modifiers.iter().all(|modifier| pressed.holds(*modifier));
        match self.held {
            Held::Exact => kept.modifiers == pressed.modifiers,
            Held::Any => wanted_held,
            Held::AnyButShift => wanted_held && !pressed.holds(Modifier::Shift),
        }
    }
}

/// Whether a keyboard has the Mac's Control key apart from the command key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlKey {
    /// It has (a Mac).
    Present,
    /// Its Ctrl is the command key; a binding with Control cannot be pressed.
    Absent,
}

/// The rules of one system.
#[derive(Clone, Copy, Debug)]
pub struct PlatformKeys {
    /// The system.
    pub platform: Platform,
    /// Whether the Mac's Control key exists there.
    pub control: ControlKey,
    /// Every combination refused there, in groups several systems share.
    pub kept: &'static [&'static [Kept]],
}

/// What a text field takes on every system under the command key: select all, copy, cut, paste, undo, redo.
const FIELD_COMMON: [Kept; 6] = [
    Kept::new("Ctrl+A", Held::Any, key!("hotkeys-reserved")),
    Kept::new("Ctrl+C", Held::Any, key!("hotkeys-reserved")),
    Kept::new("Ctrl+V", Held::Any, key!("hotkeys-reserved")),
    Kept::new("Ctrl+X", Held::Any, key!("hotkeys-reserved")),
    Kept::new("Ctrl+Y", Held::Any, key!("hotkeys-reserved")),
    Kept::new("Ctrl+Z", Held::Any, key!("hotkeys-reserved")),
];

/// egui's text field erases under Ctrl on Linux and Windows: H a character, U the line before the caret, W the word
/// before it.
const FIELD_ERASERS: [Kept; 3] = [
    Kept::new("Ctrl+H", Held::Any, key!("hotkeys-field-edits")),
    Kept::new("Ctrl+U", Held::Any, key!("hotkeys-field-edits")),
    Kept::new("Ctrl+W", Held::Any, key!("hotkeys-field-edits")),
];

/// egui's text field on a Mac, under Control: H, K, U, W erase (Shift or not), A and E go to the start and the end of
/// the line, B and F a character back and forth, P and N a line up and down (without Shift).
const MAC_FIELD: [Kept; 10] = [
    Kept::new("Control+H", Held::Any, key!("hotkeys-mac-field-edits")),
    Kept::new("Control+K", Held::Any, key!("hotkeys-mac-field-edits")),
    Kept::new("Control+U", Held::Any, key!("hotkeys-mac-field-edits")),
    Kept::new("Control+W", Held::Any, key!("hotkeys-mac-field-edits")),
    Kept::new("Control+A", Held::AnyButShift, key!("hotkeys-mac-field-edits")),
    Kept::new("Control+E", Held::AnyButShift, key!("hotkeys-mac-field-edits")),
    Kept::new("Control+B", Held::AnyButShift, key!("hotkeys-mac-field-edits")),
    Kept::new("Control+F", Held::AnyButShift, key!("hotkeys-mac-field-edits")),
    Kept::new("Control+P", Held::AnyButShift, key!("hotkeys-mac-field-edits")),
    Kept::new("Control+N", Held::AnyButShift, key!("hotkeys-mac-field-edits")),
];

/// What macOS and the application menu take before the program hears a key.
const MAC_SYSTEM: [Kept; 13] = [
    Kept::new("Ctrl+H", Held::Exact, key!("hotkeys-os-hide")),
    Kept::new("Ctrl+Q", Held::Exact, key!("hotkeys-os-quit")),
    Kept::new("Ctrl+Shift+Q", Held::Exact, key!("hotkeys-os-system")),
    Kept::new("Control+Ctrl+Q", Held::Exact, key!("hotkeys-os-system")),
    Kept::new("Ctrl+Shift+3", Held::Exact, key!("hotkeys-os-system")),
    Kept::new("Ctrl+Shift+4", Held::Exact, key!("hotkeys-os-system")),
    Kept::new("Ctrl+Shift+5", Held::Exact, key!("hotkeys-os-system")),
    Kept::new("Control+F3", Held::Exact, key!("hotkeys-os-system")),
    Kept::new("Control+F4", Held::Exact, key!("hotkeys-os-system")),
    Kept::new("Control+F5", Held::Exact, key!("hotkeys-os-system")),
    Kept::new("Control+F6", Held::Exact, key!("hotkeys-os-system")),
    Kept::new("Control+F7", Held::Exact, key!("hotkeys-os-system")),
    Kept::new("Control+F8", Held::Exact, key!("hotkeys-os-system")),
];

/// Linux.
const LINUX: PlatformKeys =
    PlatformKeys { platform: Platform::Linux, control: ControlKey::Absent, kept: &[&FIELD_COMMON, &FIELD_ERASERS] };

/// The same as Linux today, and a table of its own, so a Windows rule never has to be a Linux one too.
const WINDOWS: PlatformKeys =
    PlatformKeys { platform: Platform::Windows, control: ControlKey::Absent, kept: &[&FIELD_COMMON, &FIELD_ERASERS] };

/// macOS.
const MAC: PlatformKeys = PlatformKeys {
    platform: Platform::Mac,
    control: ControlKey::Present,
    kept: &[&FIELD_COMMON, &MAC_SYSTEM, &MAC_FIELD],
};

impl PlatformKeys {
    /// The table of a system.
    #[must_use]
    pub const fn of(platform: Platform) -> &'static PlatformKeys {
        match platform {
            Platform::Linux => &LINUX,
            Platform::Windows => &WINDOWS,
            Platform::Mac => &MAC,
        }
    }

    /// Why this system will not let a chord reach a tool: the catalogue key of the reason, or none.
    #[must_use]
    pub fn refusal(&self, chord: &Chord) -> Option<Key> {
        if chord.holds(Modifier::Control) && self.control == ControlKey::Absent {
            return Some(key!("hotkeys-mac-only"));
        }
        self.rows().find(|kept| kept.covers(chord)).map(|kept| kept.why)
    }

    /// Every row of the table.
    pub fn rows(&self) -> impl Iterator<Item = &'static Kept> + use<> {
        let kept: &'static [&'static [Kept]] = self.kept;
        kept.iter().flat_map(|group| group.iter())
    }
}
