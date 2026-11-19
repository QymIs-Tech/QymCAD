//! What the shell refuses, as typed values with their words: a request about a panel or a dialog nobody registered, a
//! change the place cannot take, and a contribution whose keys are already taken.

use qymcad_phrase::{Arg, Phrase, Said, Tone, key};
use qymcad_settings::PanelKey;

use crate::contribution::{CardKey, ContributionId};
use crate::dialog::DialogId;

/// A REQUEST OF THE SHELL THAT IS NOT HONOURED. Nothing changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShellRefusal {
    /// No contribution registered a panel under this key.
    UnknownPanel {
        /// The key asked for.
        key: PanelKey,
    },
    /// The panel stands in the menu or the middle, which no layout moves, hides or resizes.
    NotInLayout {
        /// The panel.
        key: PanelKey,
    },
    /// The panel stays at the edge it was registered at.
    Pinned {
        /// The panel.
        key: PanelKey,
    },
    /// The panel is never hidden.
    NeverHidden {
        /// The panel.
        key: PanelKey,
    },
    /// Only a panel at the top or the bottom stands over the view.
    OverAtSide {
        /// The panel.
        key: PanelKey,
    },
    /// No contribution registered a dialog under this id.
    UnknownDialog {
        /// The id asked for.
        id: DialogId,
    },
}

impl Said for ShellRefusal {
    fn phrase(&self) -> Phrase {
        match self {
            ShellRefusal::UnknownPanel { key } => {
                Phrase::new(key!("shell-unknown-panel")).with("panel", Arg::Text(key.0.clone()))
            }
            ShellRefusal::NotInLayout { key } => {
                Phrase::new(key!("shell-not-in-layout")).with("panel", Arg::Text(key.0.clone()))
            }
            ShellRefusal::Pinned { key } => {
                Phrase::new(key!("shell-panel-pinned")).with("panel", Arg::Text(key.0.clone()))
            }
            ShellRefusal::NeverHidden { key } => {
                Phrase::new(key!("shell-panel-never-hidden")).with("panel", Arg::Text(key.0.clone()))
            }
            ShellRefusal::OverAtSide { key } => {
                Phrase::new(key!("shell-over-only-top-bottom")).with("panel", Arg::Text(key.0.clone()))
            }
            ShellRefusal::UnknownDialog { id } => {
                Phrase::new(key!("shell-unknown-dialog")).with("dialog", Arg::Text(id.as_str().to_owned()))
            }
        }
    }

    fn tone(&self) -> Tone {
        match self {
            ShellRefusal::NotInLayout { .. }
            | ShellRefusal::Pinned { .. }
            | ShellRefusal::NeverHidden { .. }
            | ShellRefusal::OverAtSide { .. } => Tone::Refusal,
            ShellRefusal::UnknownPanel { .. } | ShellRefusal::UnknownDialog { .. } => Tone::Error,
        }
    }
}

/// A CONTRIBUTION THAT IS NOT REGISTERED, because something of it is already there. Nothing of it was registered: a
/// contribution comes in whole or not at all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegisterRefusal {
    /// A contribution of this id is already registered.
    ContributionTaken {
        /// The id.
        id: ContributionId,
    },
    /// A panel of this key is already registered (by this contribution or another).
    PanelTaken {
        /// The key.
        key: PanelKey,
    },
    /// A card of this key is already registered.
    CardTaken {
        /// The key.
        key: CardKey,
    },
    /// A dialog of this id is already registered.
    DialogTaken {
        /// The id.
        id: DialogId,
    },
}

impl Said for RegisterRefusal {
    fn phrase(&self) -> Phrase {
        match self {
            RegisterRefusal::ContributionTaken { id } => {
                Phrase::new(key!("shell-contribution-taken")).with("contribution", Arg::Text(id.as_str().to_owned()))
            }
            RegisterRefusal::PanelTaken { key } => {
                Phrase::new(key!("shell-panel-taken")).with("panel", Arg::Text(key.0.clone()))
            }
            RegisterRefusal::CardTaken { key } => {
                Phrase::new(key!("shell-card-taken")).with("card", Arg::Text(key.as_str().to_owned()))
            }
            RegisterRefusal::DialogTaken { id } => {
                Phrase::new(key!("shell-dialog-taken")).with("dialog", Arg::Text(id.as_str().to_owned()))
            }
        }
    }

    fn tone(&self) -> Tone {
        match self {
            RegisterRefusal::ContributionTaken { .. }
            | RegisterRefusal::PanelTaken { .. }
            | RegisterRefusal::CardTaken { .. }
            | RegisterRefusal::DialogTaken { .. } => Tone::Error,
        }
    }
}
