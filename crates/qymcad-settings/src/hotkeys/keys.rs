//! The keys of the keyboard a binding can name, and their stored spelling.
//!
//! The spelling is the program's own, stable across releases and the same on every system: a settings profile from
//! one machine means the same keys on another. How a key is shown to the person (`Shift+Cmd+W`, the Apple symbols) is
//! the words crate's job; this table holds only what is stored.

use std::fmt;

/// A key of the keyboard, without modifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[expect(missing_docs, reason = "each variant is the key printed on it; the table below gives its stored spelling")]
pub enum KeyName {
    A,
    B,
    C,
    D,
    E,
    F,
    G,
    H,
    I,
    J,
    K,
    L,
    M,
    N,
    O,
    P,
    Q,
    R,
    S,
    T,
    U,
    V,
    W,
    X,
    Y,
    Z,
    Num0,
    Num1,
    Num2,
    Num3,
    Num4,
    Num5,
    Num6,
    Num7,
    Num8,
    Num9,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    Escape,
    Enter,
    Tab,
    Space,
    Backspace,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
}

/// A key and its stored spelling.
struct Spelling {
    key: KeyName,
    name: &'static str,
}

/// Every key with its stored spelling, in the order of [`KeyName`].
const SPELLINGS: [Spelling; 63] = [
    Spelling { key: KeyName::A, name: "A" },
    Spelling { key: KeyName::B, name: "B" },
    Spelling { key: KeyName::C, name: "C" },
    Spelling { key: KeyName::D, name: "D" },
    Spelling { key: KeyName::E, name: "E" },
    Spelling { key: KeyName::F, name: "F" },
    Spelling { key: KeyName::G, name: "G" },
    Spelling { key: KeyName::H, name: "H" },
    Spelling { key: KeyName::I, name: "I" },
    Spelling { key: KeyName::J, name: "J" },
    Spelling { key: KeyName::K, name: "K" },
    Spelling { key: KeyName::L, name: "L" },
    Spelling { key: KeyName::M, name: "M" },
    Spelling { key: KeyName::N, name: "N" },
    Spelling { key: KeyName::O, name: "O" },
    Spelling { key: KeyName::P, name: "P" },
    Spelling { key: KeyName::Q, name: "Q" },
    Spelling { key: KeyName::R, name: "R" },
    Spelling { key: KeyName::S, name: "S" },
    Spelling { key: KeyName::T, name: "T" },
    Spelling { key: KeyName::U, name: "U" },
    Spelling { key: KeyName::V, name: "V" },
    Spelling { key: KeyName::W, name: "W" },
    Spelling { key: KeyName::X, name: "X" },
    Spelling { key: KeyName::Y, name: "Y" },
    Spelling { key: KeyName::Z, name: "Z" },
    Spelling { key: KeyName::Num0, name: "0" },
    Spelling { key: KeyName::Num1, name: "1" },
    Spelling { key: KeyName::Num2, name: "2" },
    Spelling { key: KeyName::Num3, name: "3" },
    Spelling { key: KeyName::Num4, name: "4" },
    Spelling { key: KeyName::Num5, name: "5" },
    Spelling { key: KeyName::Num6, name: "6" },
    Spelling { key: KeyName::Num7, name: "7" },
    Spelling { key: KeyName::Num8, name: "8" },
    Spelling { key: KeyName::Num9, name: "9" },
    Spelling { key: KeyName::F1, name: "F1" },
    Spelling { key: KeyName::F2, name: "F2" },
    Spelling { key: KeyName::F3, name: "F3" },
    Spelling { key: KeyName::F4, name: "F4" },
    Spelling { key: KeyName::F5, name: "F5" },
    Spelling { key: KeyName::F6, name: "F6" },
    Spelling { key: KeyName::F7, name: "F7" },
    Spelling { key: KeyName::F8, name: "F8" },
    Spelling { key: KeyName::F9, name: "F9" },
    Spelling { key: KeyName::F10, name: "F10" },
    Spelling { key: KeyName::F11, name: "F11" },
    Spelling { key: KeyName::F12, name: "F12" },
    Spelling { key: KeyName::Escape, name: "Escape" },
    Spelling { key: KeyName::Enter, name: "Enter" },
    Spelling { key: KeyName::Tab, name: "Tab" },
    Spelling { key: KeyName::Space, name: "Space" },
    Spelling { key: KeyName::Backspace, name: "Backspace" },
    Spelling { key: KeyName::Delete, name: "Delete" },
    Spelling { key: KeyName::Insert, name: "Insert" },
    Spelling { key: KeyName::Home, name: "Home" },
    Spelling { key: KeyName::End, name: "End" },
    Spelling { key: KeyName::PageUp, name: "PageUp" },
    Spelling { key: KeyName::PageDown, name: "PageDown" },
    Spelling { key: KeyName::ArrowUp, name: "Up" },
    Spelling { key: KeyName::ArrowDown, name: "Down" },
    Spelling { key: KeyName::ArrowLeft, name: "Left" },
    Spelling { key: KeyName::ArrowRight, name: "Right" },
];

impl KeyName {
    /// Every key, in the order of the enum.
    #[must_use]
    pub fn all() -> Vec<KeyName> {
        SPELLINGS.iter().map(|spelling| spelling.key).collect()
    }

    /// The stored spelling: `A`, `0`, `F5`, `Escape`, `Up`.
    #[must_use]
    pub fn name(self) -> &'static str {
        SPELLINGS.iter().find(|spelling| spelling.key == self).map_or("", |spelling| spelling.name)
    }

    /// The key a spelling names, case aside; `Esc` is taken for `Escape`.
    #[must_use]
    pub fn parse(text: &str) -> Option<KeyName> {
        if text.eq_ignore_ascii_case("Esc") {
            return Some(KeyName::Escape);
        }
        SPELLINGS.iter().find(|spelling| spelling.name.eq_ignore_ascii_case(text)).map(|spelling| spelling.key)
    }

    /// Whether the key can carry a binding: letters, digits and F3-F12.
    ///
    /// Every other key already means something that must not move. Space opens the search, F1 is help, F2 renames,
    /// the arrows and Home/End walk a caret through a field, Tab walks the focus, Enter, Esc and Delete are the ladder
    /// of every dialogue. Bound to a tool, any of them would quietly stop doing what every program does with it.
    #[must_use]
    pub const fn bindable(self) -> Bindable {
        match self {
            KeyName::F1
            | KeyName::F2
            | KeyName::Escape
            | KeyName::Enter
            | KeyName::Tab
            | KeyName::Space
            | KeyName::Backspace
            | KeyName::Delete
            | KeyName::Insert
            | KeyName::Home
            | KeyName::End
            | KeyName::PageUp
            | KeyName::PageDown
            | KeyName::ArrowUp
            | KeyName::ArrowDown
            | KeyName::ArrowLeft
            | KeyName::ArrowRight => Bindable::Kept,
            KeyName::A
            | KeyName::B
            | KeyName::C
            | KeyName::D
            | KeyName::E
            | KeyName::F
            | KeyName::G
            | KeyName::H
            | KeyName::I
            | KeyName::J
            | KeyName::K
            | KeyName::L
            | KeyName::M
            | KeyName::N
            | KeyName::O
            | KeyName::P
            | KeyName::Q
            | KeyName::R
            | KeyName::S
            | KeyName::T
            | KeyName::U
            | KeyName::V
            | KeyName::W
            | KeyName::X
            | KeyName::Y
            | KeyName::Z
            | KeyName::Num0
            | KeyName::Num1
            | KeyName::Num2
            | KeyName::Num3
            | KeyName::Num4
            | KeyName::Num5
            | KeyName::Num6
            | KeyName::Num7
            | KeyName::Num8
            | KeyName::Num9
            | KeyName::F3
            | KeyName::F4
            | KeyName::F5
            | KeyName::F6
            | KeyName::F7
            | KeyName::F8
            | KeyName::F9
            | KeyName::F10
            | KeyName::F11
            | KeyName::F12 => Bindable::Free,
        }
    }
}

/// Whether a key can carry a binding the person chooses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bindable {
    /// It can.
    Free,
    /// It keeps the meaning every program gives it.
    Kept,
}

impl fmt::Display for KeyName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}
