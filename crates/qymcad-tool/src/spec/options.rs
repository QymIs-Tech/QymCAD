//! THE OPTIONS OF A TOOL as data: its groups of exclusive modes, its switches and its one-shot buttons, with what each
//! shows. The one job owned here: what stands on the bar of a tool, or in its box where its layout puts it, beside its
//! slots and its fields.

use qymcad_phrase::MessageKey;
use serde::{Deserialize, Serialize};

use crate::{ChoiceKey, IconRef, ModeKey, PressKey, Shown, SwitchKey};

/// A group of exclusive modes on the bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModeGroup {
    /// Which group.
    pub key: ModeKey,
    /// The caption before the choices, when it has one.
    pub caption: Option<MessageKey>,
    /// The choices, in the order shown in its drop-down list.
    pub choices: Vec<ModeChoice>,
    /// The choice of a fresh take.
    pub default: ChoiceKey,
    /// When it is shown.
    pub shown: Shown,
    /// Where it stands on the bar.
    pub place: GroupPlace,
}

impl ModeGroup {
    /// A group with no caption, always shown, in the row of the bar, opening on `default`.
    #[must_use]
    pub fn plain(key: ModeKey, choices: Vec<ModeChoice>, default: ChoiceKey) -> ModeGroup {
        ModeGroup { key, caption: None, choices, default, shown: Shown::Always, place: GroupPlace::Row }
    }
}

/// WHERE A MODE GROUP STANDS ON THE BAR. Every group is a drop-down list showing the choice in force, its choices one
/// of several. Reported behaviour: a row of buttons of the transition of a fillet wraps the bar to a second row and
/// moves the view under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GroupPlace {
    /// In the row of the options, after the switches.
    Row,
    /// First on the bar, by its head, before the switches: the group names what the tool makes (the kind of a
    /// relation), as the released bar laid it.
    First,
}

/// One choice of a mode group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModeChoice {
    /// Which choice.
    pub key: ChoiceKey,
    /// Its word.
    pub word: MessageKey,
    /// Its icon, when it has one.
    pub icon: Option<IconRef>,
    /// The words said when the pointer rests on it (what the way does), when the choice's own word does not say it.
    pub hint: Option<MessageKey>,
}

/// An on/off switch on the bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwitchSpec {
    /// Which switch.
    pub key: SwitchKey,
    /// Its word.
    pub word: MessageKey,
    /// Its state on a fresh take.
    pub default: Lit,
    /// When it is shown.
    pub shown: Shown,
    /// The words said when the pointer rests on it, when its own word does not say what it does.
    pub hint: Option<MessageKey>,
    /// How it is drawn: a tick box, or a glyph that stays pressed in while it is on.
    pub look: SwitchLook,
}

/// How a switch is drawn.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum SwitchLook {
    /// A tick box with its word.
    #[default]
    Tick,
    /// A glyph button that stays pressed in while the switch is on, its face and its words under the pointer by its
    /// state, as the released lock of a freedom (closed: the value is set and held; open: free). Each face says its
    /// own words; the switch's `hint` is not said.
    Held(HeldFaces),
    /// A button of a glyph and the switch's words that stays pressed in while the switch is on, as the released
    /// "Pick axis" of an end of a joint: a thing to do, not a state ticked.
    Pressed(crate::ItemGlyph),
}

/// The two faces of a held switch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldFaces {
    /// While it is on.
    pub on: HeldFace,
    /// While it is off.
    pub off: HeldFace,
}

/// A face of a held switch: its glyph and what it says under the pointer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldFace {
    /// The glyph.
    pub glyph: crate::ItemGlyph,
    /// The words under the pointer.
    pub tip: MessageKey,
}

/// What a one-shot button shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PressFace {
    /// Its word alone.
    Words,
    /// An icon before its word.
    IconWords(IconRef),
    /// The icon alone, its word under the pointer: the buttons of a player, known by their signs, of which a row of
    /// words would not stand on one line.
    Icon(IconRef),
}

impl PressFace {
    /// The icon it shows, when it shows one.
    #[must_use]
    pub fn icon(&self) -> Option<&IconRef> {
        match self {
            PressFace::Words => None,
            PressFace::IconWords(icon) | PressFace::Icon(icon) => Some(icon),
        }
    }
}

/// A one-shot button on the bar (flip, swap the reference face, reset the axis). Its key is a command row of the
/// workbench that presses the button of this key on whichever of its tools is in hand and shows it
/// ([`crate::Runs::Press`]), so the key is rebound, searched and shown like any other.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PressSpec {
    /// Which button.
    pub key: PressKey,
    /// Its word.
    pub word: MessageKey,
    /// What it shows: its word, an icon beside it, or the icon alone.
    pub face: PressFace,
    /// When it is shown.
    pub shown: Shown,
    /// The words said when the pointer rests on it (what the press does), when its word does not say it.
    pub hint: Option<MessageKey>,
}

/// Whether a switch is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Lit {
    /// On.
    On,
    /// Off.
    Off,
}

impl Lit {
    /// The other state.
    #[must_use]
    pub fn flipped(self) -> Lit {
        match self {
            Lit::On => Lit::Off,
            Lit::Off => Lit::On,
        }
    }
}

impl From<qymcad_settings::Switched> for Lit {
    fn from(ticked: qymcad_settings::Switched) -> Lit {
        match ticked {
            qymcad_settings::Switched::On => Lit::On,
            qymcad_settings::Switched::Off => Lit::Off,
        }
    }
}

impl From<Lit> for qymcad_settings::Switched {
    fn from(lit: Lit) -> qymcad_settings::Switched {
        match lit {
            Lit::On => qymcad_settings::Switched::On,
            Lit::Off => qymcad_settings::Switched::Off,
        }
    }
}
