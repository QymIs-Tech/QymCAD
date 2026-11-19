//! The names of actions, the rows that bind them, the general rows, and the rule by which a press becomes a chord.

use std::fmt;

use qymcad_phrase::{Key, MessageKey, key};
use serde::{Deserialize, Serialize};

use super::chord::{Binding, Chord, Modifier};
use super::platform::PlatformKeys;

/// Where an action acts: `general` everywhere, a workbench's area inside that workbench. Of the one grammar of a
/// code ([`qymcad_value::Code`]), which holds no `.`, so it can never hold the `.` that separates it from the action
/// in the stored spelling.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AreaId(String);

/// The code of an action inside its area (`extrude`, `undo`): the same alphabet as an [`AreaId`]. It names what the
/// action does, never its key, so a record `part.extrude = X` never lies to itself.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Code(String);

/// Whether text is a code of the stored spelling: the one grammar of a code ([`qymcad_value::Code`]), the grammar
/// a tool, a command and a workbench are named by, so a code the registry takes is a code the settings take.
fn is_code(text: &str) -> bool {
    qymcad_value::Code::is_code(text)
}

impl AreaId {
    /// The area of the general actions, which act in every area.
    #[must_use]
    pub fn general() -> AreaId {
        AreaId("general".to_owned())
    }

    /// An area from its code; none when the code is not of the alphabet.
    #[must_use]
    pub fn new(code: &str) -> Option<AreaId> {
        is_code(code).then(|| AreaId(code.to_owned()))
    }

    /// The code.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether an action of this area acts in `area`: in its own area, and a general one in every area.
    #[must_use]
    pub fn acts_in(&self, area: &AreaId) -> bool {
        self == area || *self == AreaId::general()
    }

    /// Whether actions of this area and of `other` can collide on a key: the same area, or either general.
    #[must_use]
    pub fn meets(&self, other: &AreaId) -> bool {
        self.acts_in(other) || other.acts_in(self)
    }
}

impl Code {
    /// A code; none when the text is not of the alphabet.
    #[must_use]
    pub fn new(code: &str) -> Option<Code> {
        is_code(code).then(|| Code(code.to_owned()))
    }

    /// The code.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// An action a key can run: its area and its code, stored as `area.code` (`part.extrude`). Declared by the owner of
/// the action and registrable at run time, so a plugin's tool gets keys like a built-in one.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ActionId {
    /// Where it acts.
    pub area: AreaId,
    /// What it does.
    pub action: Code,
}

/// The codes of an action as text, before they are checked against the alphabet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionSpelling<'a> {
    /// The code of the area (`part`).
    pub area: &'a str,
    /// The code of the action (`extrude`).
    pub action: &'a str,
}

impl ActionId {
    /// An action from the codes of its area and itself; none when either is not of the alphabet.
    #[must_use]
    pub fn new(spelling: ActionSpelling<'_>) -> Option<ActionId> {
        Some(ActionId { area: AreaId::new(spelling.area)?, action: Code::new(spelling.action)? })
    }

    /// The action of a stored spelling `area.code`.
    #[must_use]
    pub fn parse(text: &str) -> Option<ActionId> {
        let (area, action) = text.split_once('.')?;
        ActionId::new(ActionSpelling { area, action })
    }
}

/// The stored spelling `area.code`.
impl fmt::Display for ActionId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}", self.area.0, self.action.0)
    }
}

impl TryFrom<String> for ActionId {
    type Error = NotAnAction;

    fn try_from(text: String) -> Result<ActionId, NotAnAction> {
        ActionId::parse(&text).ok_or(NotAnAction)
    }
}

impl From<ActionId> for String {
    fn from(action: ActionId) -> String {
        action.to_string()
    }
}

/// Text that names no action. Met only by the reader of a stored record; the store says the refusal in its own words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotAnAction;

impl fmt::Display for NotAnAction {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("not an action")
    }
}

/// Whether the person may rebind an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rebind {
    /// They may.
    Free,
    /// The key is the one every program gives this action (Esc cancels, Enter applies); it is listed, not rebound.
    Fixed,
}

/// One row of the table of keys. No text: the words of `what` are the catalogue's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotkeyRow {
    /// The action.
    pub action: ActionId,
    /// Its factory binding.
    pub factory: Binding,
    /// What it does, for the reference: a key of the program's catalogue or of a plugin's, so a plugin's command is
    /// listed by its own words.
    pub what: MessageKey,
    /// Whether it may be rebound.
    pub rebind: Rebind,
}

/// A general row as declared.
struct GeneralRow {
    code: &'static str,
    factory: &'static str,
    what: Key,
    rebind: Rebind,
}

/// The general actions: the ladder of every dialogue (fixed) and the commands of the program that act in every area.
/// Undo, redo, save and the clipboard are rows like any other, so they can be rebound and a clash with them is asked,
/// not silently lost.
const GENERAL: [GeneralRow; 21] = [
    GeneralRow { code: "cancel", factory: "Escape", what: key!("hotkey-general-cancel"), rebind: Rebind::Fixed },
    GeneralRow { code: "apply", factory: "Enter", what: key!("hotkey-general-apply"), rebind: Rebind::Fixed },
    GeneralRow { code: "delete", factory: "Delete", what: key!("hotkey-general-delete"), rebind: Rebind::Fixed },
    // delete answers Backspace as well, as the released window took both keys
    GeneralRow {
        code: "delete-back",
        factory: "Backspace",
        what: key!("hotkey-general-delete-back"),
        rebind: Rebind::Fixed,
    },
    GeneralRow { code: "rename", factory: "F2", what: key!("hotkey-general-rename"), rebind: Rebind::Fixed },
    GeneralRow {
        code: "exit-context",
        factory: "Ctrl+Enter",
        what: key!("hotkey-general-exit-context"),
        rebind: Rebind::Fixed,
    },
    GeneralRow { code: "undo", factory: "Ctrl+Z", what: key!("hotkey-general-undo"), rebind: Rebind::Free },
    GeneralRow { code: "redo", factory: "Ctrl+Y", what: key!("hotkey-general-redo"), rebind: Rebind::Free },
    // redo answers Ctrl+Shift+Z as well, as it did in the released program beside Ctrl+Y
    GeneralRow {
        code: "redo-shift",
        factory: "Ctrl+Shift+Z",
        what: key!("hotkey-general-redo-shift"),
        rebind: Rebind::Free,
    },
    GeneralRow { code: "save", factory: "Ctrl+S", what: key!("hotkey-general-save"), rebind: Rebind::Free },
    GeneralRow { code: "save-as", factory: "Ctrl+Shift+S", what: key!("hotkey-general-save-as"), rebind: Rebind::Free },
    GeneralRow { code: "copy", factory: "Ctrl+C", what: key!("hotkey-general-copy"), rebind: Rebind::Free },
    GeneralRow { code: "cut", factory: "Ctrl+X", what: key!("hotkey-general-cut"), rebind: Rebind::Free },
    GeneralRow { code: "paste", factory: "Ctrl+V", what: key!("hotkey-general-paste"), rebind: Rebind::Free },
    GeneralRow { code: "select-all", factory: "Ctrl+A", what: key!("hotkey-general-select-all"), rebind: Rebind::Free },
    GeneralRow { code: "search", factory: "Ctrl+K", what: key!("hotkey-general-search"), rebind: Rebind::Free },
    // the search of the commands answers Space as well while the keyboard is free, as released
    GeneralRow {
        code: "search-space",
        factory: "Space",
        what: key!("hotkey-general-search-space"),
        rebind: Rebind::Fixed,
    },
    GeneralRow { code: "help", factory: "F1", what: key!("hotkey-general-help"), rebind: Rebind::Fixed },
    // held, not pressed: while a tool waits for a face, the near faces are seen through (the Part's setting "while a
    // key is held")
    GeneralRow { code: "see-through", factory: "W", what: key!("hotkey-general-see-through"), rebind: Rebind::Free },
    // "Select other": the face behind or before under the pointer; Alt with the wheel does the same in the view
    GeneralRow {
        code: "select-other-behind",
        factory: "V",
        what: key!("hotkey-general-select-other-behind"),
        rebind: Rebind::Free,
    },
    GeneralRow {
        code: "select-other-before",
        factory: "Shift+V",
        what: key!("hotkey-general-select-other-before"),
        rebind: Rebind::Free,
    },
];

/// The rows of the general area. Every factory spelling above parses (a check reads them all), so no row is dropped.
#[must_use]
pub fn general_rows() -> Vec<HotkeyRow> {
    GENERAL
        .iter()
        .filter_map(|row| {
            Some(HotkeyRow {
                action: ActionId { area: AreaId::general(), action: Code::new(row.code)? },
                factory: Binding::parse(row.factory)?,
                what: MessageKey::Builtin(row.what),
                rebind: row.rebind,
            })
        })
        .collect()
}

/// Whether a text field has the keyboard focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    /// A field is being typed into: a bare letter is text.
    Field,
    /// No field has the focus.
    Free,
}

/// Whether Alt is held with a press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AltKey {
    /// Held.
    Held,
    /// Not held.
    Free,
}

/// A press of the keyboard as the window reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Press {
    /// The key and the modifiers of a binding.
    pub chord: Chord,
    /// Whether Alt was held besides.
    pub alt: AltKey,
    /// Whether a field had the focus.
    pub focus: Focus,
}

/// The chord a press runs bindings with, or none when it is typing. With no field focused a press is its chord, Alt
/// or not. In a field a press without Alt belongs to the field (a letter is text, Ctrl+Z undoes the typing, Ctrl+W
/// erases a word), but for a chord with Ctrl the field of this system (`keys`) does not keep: Ctrl types nothing, so
/// Ctrl+J reaches its binding from a field, as released. With Alt a press reaches the binding of its chord, so Alt+U
/// runs what U runs.
#[must_use]
pub fn chord_of<'p>(press: &'p Press, keys: &PlatformKeys) -> Option<&'p Chord> {
    match (press.focus, press.alt) {
        (Focus::Free, AltKey::Free | AltKey::Held) | (Focus::Field, AltKey::Held) => Some(&press.chord),
        (Focus::Field, AltKey::Free) => {
            (press.chord.holds(Modifier::Command) && keys.refusal(&press.chord).is_none()).then_some(&press.chord)
        }
    }
}

/// The chords of a key sequence pressed so far.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyTrail {
    chords: Vec<Chord>,
}

impl KeyTrail {
    /// An empty trail.
    #[must_use]
    pub fn new() -> KeyTrail {
        KeyTrail::default()
    }

    /// The chords pressed so far.
    #[must_use]
    pub fn chords(&self) -> &[Chord] {
        &self.chords
    }

    /// Forget the chords pressed: a sequence ended, or the person moved away.
    pub fn clear(&mut self) {
        self.chords.clear();
    }

    /// One more chord pressed.
    pub(crate) fn push(&mut self, chord: Chord) {
        self.chords.push(chord);
    }
}

/// What a press means while key sequences are followed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Followed {
    /// The chords pressed are a whole binding of this action.
    Action(ActionId),
    /// They begin a sequence; the next chord decides.
    Waiting,
    /// They are no binding.
    Nothing,
}
