//! The state of a tool in hand, as the program writes it (RON of its `ToolState`). The one job owned here: the two
//! things a plugin's tool needs of that form without holding a copy of the whole shape - the state a tool starts
//! with, and the text typed into one of its fields.
//!
//! The host holds the state and hands it to every hook; a hook that does not change it answers it back as it came,
//! so a part of the state this SDK does not know reaches the host unchanged.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::wit::qymcad::plugin::types::Refusal;
use crate::wit::qymcad::plugin::ui_types::{GrabBy, Origin, ToolState};

/// Why the form of a state could not be written or read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StateMiss {
    /// The state could not be written (an origin's plugin id that RON cannot write).
    Unwritable,
    /// The form handed is not a tool state.
    Unreadable,
}

/// A map of the state that is empty in a fresh state: no entry is ever written into it here, so the type of its
/// values is only what an empty map needs to be written.
type Nothing = BTreeMap<String, String>;

/// The form of a fresh state: nothing in any mode, switch, slot or field, editing nothing new, its memo empty, no
/// facts. The field names and their order are the program's `ToolState`'s; a check of this crate reads what this
/// writes back as the program's own state, for every origin.
#[derive(Serialize)]
struct Fresh {
    modes: Nothing,
    switches: Nothing,
    slots: Nothing,
    fields: Nothing,
    per_item: Nothing,
    editing: EditingForm,
    origin: OriginForm,
    memo: MemoForm,
    facts: Vec<String>,
}

/// What a fresh state edits.
#[derive(Serialize)]
enum EditingForm {
    New,
}

/// A tool's own record, empty.
#[derive(Serialize)]
struct MemoForm {
    bytes: Vec<u8>,
}

/// Where a tool was taken, as the program's `Origin` writes itself.
#[derive(Serialize)]
enum OriginForm {
    Button,
    More,
    Key,
    Search,
    Menu,
    CanvasMenu,
    TreeMenu,
    Properties,
    DoubleClick,
    Grab(GrabForm),
    Plugin(PluginIdForm),
}

/// A plugin's id as the program's `PluginId` writes itself: a newtype around its text.
#[derive(Serialize)]
struct PluginIdForm(String);

/// How a press took a tool.
#[derive(Serialize)]
enum GrabForm {
    Click,
    Drag,
}

fn origin_form(origin: &Origin) -> OriginForm {
    match origin {
        Origin::Button => OriginForm::Button,
        Origin::More => OriginForm::More,
        Origin::Key => OriginForm::Key,
        Origin::Search => OriginForm::Search,
        Origin::Menu => OriginForm::Menu,
        Origin::CanvasMenu => OriginForm::CanvasMenu,
        Origin::TreeMenu => OriginForm::TreeMenu,
        Origin::Properties => OriginForm::Properties,
        Origin::DoubleClick => OriginForm::DoubleClick,
        Origin::Grab(GrabBy::Click) => OriginForm::Grab(GrabForm::Click),
        Origin::Grab(GrabBy::Drag) => OriginForm::Grab(GrabForm::Drag),
        Origin::Plugin(id) => OriginForm::Plugin(PluginIdForm(id.clone())),
    }
}

/// The state of a tool taken at `origin` holding nothing: what a tool's `start` answers when the selection, the
/// preset and what it kept give it nothing to hold.
///
/// # Errors
///
/// [`StateMiss::Unwritable`] when the form cannot be written.
pub fn taken(origin: &Origin) -> Result<ToolState, StateMiss> {
    let fresh = Fresh {
        modes: Nothing::new(),
        switches: Nothing::new(),
        slots: Nothing::new(),
        fields: Nothing::new(),
        per_item: Nothing::new(),
        editing: EditingForm::New,
        origin: origin_form(origin),
        memo: MemoForm { bytes: Vec::new() },
        facts: Vec::new(),
    };
    ron::to_string(&fresh).map(|form| ToolState { form }).map_err(|_| StateMiss::Unwritable)
}

/// The fields of a state, each with the text typed into it; every other part of the state is skipped unread.
#[derive(Deserialize)]
struct Fields {
    fields: BTreeMap<String, Typed>,
}

/// What is read of one field: its text as typed.
#[derive(Deserialize)]
struct Typed {
    text: String,
}

/// The text typed into the field `field` of `state`, or `None` when the field holds no entry or its text is empty.
///
/// The text goes to a request as `ValueInput::Formula`: the host reads it with the program's one parser, so a plain
/// number and a formula over the document's names are both taken, and a text that does not read is refused at the
/// field.
///
/// # Errors
///
/// [`StateMiss::Unreadable`] when `state` is not the form of a tool state.
pub fn field_text(state: &ToolState, field: &str) -> Result<Option<String>, StateMiss> {
    let mut fields: Fields = ron::from_str(&state.form).map_err(|_| StateMiss::Unreadable)?;
    Ok(fields.fields.remove(field).map(|typed| typed.text).filter(|text| !text.trim().is_empty()))
}

impl StateMiss {
    /// The refusal a hook answers when the state it was handed or must answer has no form: cause `unsupported`, the
    /// whole request, in the program's words.
    #[must_use]
    pub fn refusal(&self) -> Refusal {
        let key = match self {
            StateMiss::Unwritable => "plugin-state-unwritable",
            StateMiss::Unreadable => "plugin-state-unreadable",
        };
        crate::unsupported(key)
    }
}
