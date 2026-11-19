//! A key with its modifiers, a binding of one or more of them, and their stored spelling.
//!
//! `Ctrl` is the platform's command key (Cmd on a Mac), as everywhere in the program: the factory layout and a profile
//! mean the same keys on every system. `Control` is the Mac's own Control key, a modifier of its own there. Alt is not
//! a modifier of a binding: it is the way to reach a bare binding from inside a text field (Alt+U instead of U), and a
//! binding that needed Alt would be unreachable exactly there.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use super::keys::KeyName;

/// A modifier a binding may hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Modifier {
    /// The Mac's own Control key; off a Mac no key is it.
    Control,
    /// The command key: Ctrl on Linux and Windows, Cmd on a Mac. Spelled `Ctrl`.
    Command,
    /// Shift.
    Shift,
}

impl Modifier {
    /// The stored spelling.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Modifier::Control => "Control",
            Modifier::Command => "Ctrl",
            Modifier::Shift => "Shift",
        }
    }

    /// The modifier a spelling names.
    fn parse(text: &str) -> Option<Modifier> {
        [Modifier::Control, Modifier::Command, Modifier::Shift]
            .into_iter()
            .find(|modifier| modifier.name().eq_ignore_ascii_case(text))
    }
}

/// A key with its modifiers: `W`, `Shift+W`, `Ctrl+J`, `Ctrl+Shift+F5`, `Control+J`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Chord {
    /// The modifiers held.
    pub modifiers: BTreeSet<Modifier>,
    /// The key pressed.
    pub key: KeyName,
}

impl Chord {
    /// A bare key.
    #[must_use]
    pub fn bare(key: KeyName) -> Chord {
        Chord { modifiers: BTreeSet::new(), key }
    }

    /// The chord with one more modifier held.
    #[must_use]
    pub fn and(mut self, modifier: Modifier) -> Chord {
        self.modifiers.insert(modifier);
        self
    }

    /// Whether `modifier` is held.
    #[must_use]
    pub fn holds(&self, modifier: Modifier) -> bool {
        self.modifiers.contains(&modifier)
    }

    /// The chord a spelling names, the parts in any order: `Shift+Ctrl+W` and `Ctrl+Shift+W` are one chord. None for
    /// anything else: an empty text, an unknown key or modifier, a modifier written twice, `Alt`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Chord> {
        let mut parts: Vec<&str> = text.split('+').map(str::trim).collect();
        let key = KeyName::parse(parts.pop()?)?;
        let mut chord = Chord::bare(key);
        for part in parts {
            let modifier = Modifier::parse(part)?;
            if !chord.modifiers.insert(modifier) {
                return None;
            }
        }
        Some(chord)
    }

    /// The portable spelling, modifiers in a fixed order (`Control+Ctrl+Shift+K`): what a profile stores and what the
    /// words crate's `Words::key_label` takes to write the chord the platform's way. Every system reads the same keys
    /// from one profile because only the drawn label follows the platform.
    #[must_use]
    pub fn portable(&self) -> String {
        self.to_string()
    }
}

/// The portable spelling ([`Chord::portable`]).
impl fmt::Display for Chord {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for modifier in &self.modifiers {
            write!(formatter, "{}+", modifier.name())?;
        }
        formatter.write_str(self.key.name())
    }
}

/// The separator of the chords of a key sequence in its stored spelling.
const SEQUENCE_SEPARATOR: &str = ", ";

/// What an action is bound to.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Binding {
    /// One chord.
    Chord(Chord),
    /// Two or more chords pressed one after another (`Ctrl+K, Ctrl+S`).
    Sequence(Vec<Chord>),
    /// Deliberately no key.
    Unbound,
}

impl Binding {
    /// The binding a spelling names: empty for none, one chord, or chords separated by `, `. A sequence of one chord is
    /// that chord, so one binding has one spelling.
    #[must_use]
    pub fn parse(text: &str) -> Option<Binding> {
        let text = text.trim();
        if text.is_empty() {
            return Some(Binding::Unbound);
        }
        let chords: Option<Vec<Chord>> = text.split(',').map(Chord::parse).collect();
        Binding::of(chords?)
    }

    /// The binding of a run of chords: none for no chord, a chord for one, a sequence for more.
    #[must_use]
    pub fn of(mut chords: Vec<Chord>) -> Option<Binding> {
        match chords.len() {
            0 => None,
            1 => chords.pop().map(Binding::Chord),
            _ => Some(Binding::Sequence(chords)),
        }
    }

    /// The chords pressed, in order; none for an unbound action.
    #[must_use]
    pub fn chords(&self) -> &[Chord] {
        match self {
            Binding::Chord(chord) => std::slice::from_ref(chord),
            Binding::Sequence(chords) => chords,
            Binding::Unbound => &[],
        }
    }

    /// Whether pressing this binding to its end also presses `other` to its end on the way, or the other way round:
    /// two such bindings cannot both be reached. `Ctrl+K` and `Ctrl+K, Ctrl+S` overlap; `Ctrl+K, S` and `Ctrl+K, T` do
    /// not. An unbound action overlaps nothing.
    #[must_use]
    pub fn overlaps(&self, other: &Binding) -> bool {
        let mine = self.chords();
        let theirs = other.chords();
        if mine.is_empty() || theirs.is_empty() {
            return false;
        }
        let shared = mine.len().min(theirs.len());
        mine.get(..shared) == theirs.get(..shared)
    }

    /// The portable spelling: the chords' [`Chord::portable`] joined by `, `, empty for an unbound action.
    #[must_use]
    pub fn portable(&self) -> String {
        self.to_string()
    }
}

/// The portable spelling ([`Binding::portable`]).
impl fmt::Display for Binding {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let spelled: Vec<String> = self.chords().iter().map(ToString::to_string).collect();
        formatter.write_str(&spelled.join(SEQUENCE_SEPARATOR))
    }
}

impl TryFrom<String> for Binding {
    type Error = NotABinding;

    fn try_from(text: String) -> Result<Binding, NotABinding> {
        Binding::parse(&text).ok_or(NotABinding)
    }
}

impl From<Binding> for String {
    fn from(binding: Binding) -> String {
        binding.to_string()
    }
}

/// Text that spells no binding. Met only by the reader of a stored record; the store says the refusal to the person in
/// its own words, and this text is for the reader's error chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotABinding;

impl fmt::Display for NotABinding {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("not a key binding")
    }
}
