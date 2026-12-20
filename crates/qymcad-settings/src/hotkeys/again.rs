//! What the key of the tool in hand does pressed again: put the tool down, as it always did, or take the tool's next
//! way of drawing - the circle by its centre, by two points, touching two curves, by three points, and round again.
//! Kept beside the bindings and apart from them: the bindings record only what differs from the factory, this is one
//! choice of the person's.

use qymcad_phrase::{Key, key};
use serde::{Deserialize, Serialize};

use crate::choice::Choice;

/// What the key of the tool in hand does pressed again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum KeyAgain {
    /// The tool is put down.
    #[default]
    PutsDown,
    /// The tool takes its next way of drawing; a tool with one way is put down.
    NextWay,
}

impl Choice for KeyAgain {
    const ALL: &'static [KeyAgain] = &[KeyAgain::PutsDown, KeyAgain::NextWay];

    fn code(self) -> &'static str {
        match self {
            KeyAgain::PutsDown => "puts-down",
            KeyAgain::NextWay => "next-way",
        }
    }

    fn label(self) -> Key {
        match self {
            KeyAgain::PutsDown => key!("settings-again-puts-down"),
            KeyAgain::NextWay => key!("settings-again-next-way"),
        }
    }

    fn hint(self) -> Option<Key> {
        match self {
            KeyAgain::PutsDown => None,
            KeyAgain::NextWay => Some(key!("settings-again-next-way-hint")),
        }
    }
}

/// How the keyboard behaves, apart from which key runs what.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyboardSettings {
    /// What the key of the tool in hand does pressed again.
    pub again: KeyAgain,
}
