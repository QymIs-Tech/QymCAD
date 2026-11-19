//! The two shapes of a setting that is not a number: a choice among named variants, and a switch between two.
//!
//! Every such setting is an enum with named variants, never a `bool`: `Projection::Perspective` says what it means
//! where `true` makes the reader work out which of two meanings was meant. Each variant has a stable code (stored in
//! the settings file, and passed by the window as the chosen value) and a catalogue key for its words.

use qymcad_phrase::Key;

/// A setting chosen among named variants.
pub trait Choice: Copy + PartialEq + 'static {
    /// Every variant, in the order the window lists them.
    const ALL: &'static [Self];

    /// The stable code of a variant: what the settings file stores and the window passes back.
    fn code(self) -> &'static str;

    /// The catalogue key of a variant's name.
    fn label(self) -> Key;

    /// The catalogue key of a line saying what a variant does, when it has one.
    #[must_use]
    fn hint(self) -> Option<Key> {
        None
    }

    /// The variant of a code.
    #[must_use]
    fn from_code(code: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|variant| variant.code() == code)
    }
}

/// A variant of a choice as the window shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChoiceItem {
    /// The stable code.
    pub code: &'static str,
    /// The catalogue key of its name.
    pub label: Key,
    /// The catalogue key of what it does, when it has one.
    pub hint: Option<Key>,
}

/// Every variant of a choice as the window shows it.
#[must_use]
pub fn items_of<T: Choice>() -> Vec<ChoiceItem> {
    T::ALL
        .iter()
        .map(|variant| ChoiceItem { code: variant.code(), label: variant.label(), hint: variant.hint() })
        .collect()
}

/// A setting with two states, drawn as one tick box labelled by its row: ticked is [`Toggle::ON`].
pub trait Toggle: Copy + PartialEq + 'static {
    /// The state of a ticked box.
    const ON: Self;
    /// The state of an empty box.
    const OFF: Self;

    /// The state of a tick box.
    #[must_use]
    fn of(switched: Switched) -> Self {
        match switched {
            Switched::On => Self::ON,
            Switched::Off => Self::OFF,
        }
    }

    /// The tick box of this state.
    #[must_use]
    fn switched(self) -> Switched {
        if self == Self::ON { Switched::On } else { Switched::Off }
    }
}

/// The state of a tick box. A file keeps it as a boolean (`true` is ticked), the shape the settings store and every
/// workbench's record keep a switch in; the two conversions are the one place the boolean exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(from = "bool", into = "bool")]
pub enum Switched {
    /// Ticked.
    On,
    /// Not ticked.
    Off,
}

impl From<bool> for Switched {
    fn from(stored: bool) -> Switched {
        if stored { Switched::On } else { Switched::Off }
    }
}

impl From<Switched> for bool {
    fn from(state: Switched) -> bool {
        state == Switched::On
    }
}
