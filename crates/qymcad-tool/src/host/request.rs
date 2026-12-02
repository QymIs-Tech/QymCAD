//! A REQUEST TO TAKE A TOOL: the tool, its preset, how it starts and where the person took it.

use super::{GrabBy, GrabStart, PluginId, Preset, ReopenTarget, ToolId};

/// A request to take a tool.
#[derive(Clone, Debug, PartialEq)]
pub struct TakeRequest {
    /// The tool.
    pub tool: ToolId,
    /// The modes and switches the command presets.
    pub preset: Option<Preset>,
    /// Fresh, or reopened on a record.
    pub start: StartKind,
    /// Where the person took it.
    pub origin: Origin,
}

impl TakeRequest {
    /// The tool taken fresh, with what was selected before, its modes and switches as `preset` sets them.
    #[must_use]
    pub fn fresh(tool: ToolId, preset: Option<Preset>, origin: Origin) -> TakeRequest {
        TakeRequest { tool, preset, start: StartKind::Fresh, origin }
    }
}

/// How a tool is taken.
#[derive(Clone, Debug, PartialEq)]
pub enum StartKind {
    /// Fresh, with what was selected before.
    Fresh,
    /// Reopened on a record it made.
    Reopen(ReopenTarget),
    /// Opened with the values of a record it made, as a new operation: a node copied and pasted, as the released
    /// paste of a feature reopened its command with its values for a new node (`paste_feature`).
    Again(ReopenTarget),
    /// Fresh, by a press on a thing of the view with nothing in hand ([`crate::BodyGrab`]): the selection as the grab
    /// hands it, then the press given to the tool as its first pick. Boxed: a pick is many times the size of the other
    /// starts.
    Grabbed(Box<GrabStart>),
}

/// Where a person took a tool or ran a command. Every door runs the same row the same way; the origin is kept for the
/// journal, for tests that compare doors, and in the state of the tool in hand ([`crate::ToolState::origin`]).
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Origin {
    /// A button of the bar.
    Button,
    /// The "More" list of the bar.
    More,
    /// A key.
    Key,
    /// The command search.
    Search,
    /// A menu.
    Menu,
    /// The menu of the canvas.
    CanvasMenu,
    /// The menu of a tree row.
    TreeMenu,
    /// A button of the properties.
    Properties,
    /// A double click (a tree row, a sketch item, a glyph): reopen.
    DoubleClick,
    /// A press on a thing of the view with nothing in hand ([`crate::BodyGrab`]).
    Grab(GrabBy),
    /// A plugin.
    Plugin(PluginId),
}

impl Origin {
    /// Whether a click on a thing of the view with nothing in hand took the tool ([`crate::BodyGrab`]): such a tool - the
    /// gizmo - stands on the selection, and the view treats the person as having nothing in hand.
    #[must_use]
    pub fn taken_by_click(&self) -> bool {
        *self == Origin::Grab(GrabBy::Click)
    }
}
