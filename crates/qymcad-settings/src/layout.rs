//! Where the panels stand and how the bars of tools look, and the code that names a workbench in the settings.
//!
//! Only what the person changed is stored: where they moved, hid or resized a panel, how they ordered a bar. The
//! defaults come from the code that registers panels and commands, so a panel or a command added later appears for
//! everyone who ever saved a layout.

use std::collections::BTreeMap;

use qymcad_phrase::{Key, key};
use serde::{Deserialize, Serialize};

use crate::choice::{Choice, Toggle};

/// The code of a workbench (`sketch`, `part`, a plugin's own), of the one grammar of a code ([`qymcad_value::Code`]).
/// The settings know workbenches only by this code; each workbench reads and writes its own record under it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct WorkbenchCode(String);

impl WorkbenchCode {
    /// A code; none when the text is not of the alphabet.
    #[must_use]
    pub fn new(code: &str) -> Option<WorkbenchCode> {
        qymcad_value::Code::is_code(code).then(|| WorkbenchCode(code.to_owned()))
    }

    /// The code.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for WorkbenchCode {
    type Error = NotACode;

    fn try_from(text: String) -> Result<WorkbenchCode, NotACode> {
        WorkbenchCode::new(&text).ok_or(NotACode)
    }
}

impl From<WorkbenchCode> for String {
    fn from(code: WorkbenchCode) -> String {
        code.0
    }
}

/// Text that is no code. Met only by the reader of a stored record; the store says the refusal in its own words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotACode;

impl std::fmt::Display for NotACode {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("not a code")
    }
}

/// The key of a panel as the shell registers it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PanelKey(pub String);

/// How many lines of buttons a bar has across its edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BarLines {
    /// One.
    One,
    /// Two.
    #[default]
    Two,
}

impl Choice for BarLines {
    const ALL: &'static [BarLines] = &[BarLines::One, BarLines::Two];

    fn code(self) -> &'static str {
        match self {
            BarLines::One => "one",
            BarLines::Two => "two",
        }
    }

    fn label(self) -> Key {
        match self {
            BarLines::One => key!("settings-bar-lines-one"),
            BarLines::Two => key!("settings-bar-lines-two"),
        }
    }
}

/// WHERE THE OPTIONS OF THE TOOL IN HAND STAND: on the command bar over the view, as they stood first, or in the
/// tool's popup, each on a line of its own over its fields - the command bar then hidden.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolBarPlace {
    /// On the command bar over the view.
    #[default]
    OnTop,
    /// In the popup of the tool, the command bar hidden.
    InBox,
}

impl Choice for ToolBarPlace {
    const ALL: &'static [ToolBarPlace] = &[ToolBarPlace::OnTop, ToolBarPlace::InBox];

    fn code(self) -> &'static str {
        match self {
            ToolBarPlace::OnTop => "on-top",
            ToolBarPlace::InBox => "in-box",
        }
    }

    fn label(self) -> Key {
        match self {
            ToolBarPlace::OnTop => key!("settings-tool-bar-on-top"),
            ToolBarPlace::InBox => key!("settings-tool-bar-in-box"),
        }
    }
}

/// Where the buttons stand along a bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BarAlign {
    /// At its start.
    #[default]
    Start,
    /// In its middle.
    Centre,
    /// At its end.
    End,
}

impl Choice for BarAlign {
    const ALL: &'static [BarAlign] = &[BarAlign::Start, BarAlign::Centre, BarAlign::End];

    fn code(self) -> &'static str {
        match self {
            BarAlign::Start => "start",
            BarAlign::Centre => "centre",
            BarAlign::End => "end",
        }
    }

    fn label(self) -> Key {
        match self {
            BarAlign::Start => key!("settings-bar-align-start"),
            BarAlign::Centre => key!("settings-bar-align-centre"),
            BarAlign::End => key!("settings-bar-align-end"),
        }
    }
}

/// Whether the names of the groups are written on a bar as a line, besides the hints.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Captions {
    /// Not written.
    #[default]
    Hidden,
    /// Written.
    Shown,
}

impl Toggle for Captions {
    const ON: Captions = Captions::Shown;
    const OFF: Captions = Captions::Hidden;
}

/// The side of a button of a bar, in points. The range is in the row table.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BarSize(pub f64);

impl Default for BarSize {
    /// 34 points: the height the buttons had when they were fixed.
    fn default() -> BarSize {
        BarSize(34.0)
    }
}

/// How opaque the ground of a bar is, in percent. The range is in the row table: below 30 percent the buttons are lost
/// against the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BarOpacity(pub u32);

impl Default for BarOpacity {
    /// Opaque.
    fn default() -> BarOpacity {
        BarOpacity(100)
    }
}

/// How opaque the ground of the panels standing over the view is (the tree, the properties, the bars of the path and
/// of the command), in percent: the view lies under every panel but the menu and the line of messages, and shows
/// through as much as this lets it. The range is in the row table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PanelOpacity(pub u32);

impl Default for PanelOpacity {
    /// Opaque.
    fn default() -> PanelOpacity {
        PanelOpacity(100)
    }
}

/// The look of every bar of tools: a person sets the size of a button once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BarLook {
    /// The side of a button.
    pub size: BarSize,
    /// The lines of buttons.
    pub lines: BarLines,
    /// Where the buttons stand.
    pub align: BarAlign,
    /// The opacity of the ground.
    pub opacity: BarOpacity,
    /// Whether group names are written.
    pub captions: Captions,
    /// Where the bar of the tool in hand stands.
    pub tool_bar: ToolBarPlace,
}

/// The buttons of one workbench's bar as the person set them, by the codes of the commands.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BarSet {
    /// The commands in the order the person put them; a command not named here stands after the one the registry puts
    /// before it.
    pub order: Vec<String>,
    /// The commands put into "More": off the bar, still in its list, the search and the keys.
    pub in_more: Vec<String>,
}

/// The layout section.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutSettings {
    /// Where each panel the person moved, hid or resized stands, as the shell's own record of it. An empty map means
    /// "as the workbenches registered them".
    pub places: BTreeMap<PanelKey, ron::Value>,
    /// The look of the bars.
    pub bar: BarLook,
    /// How opaque the panels over the view are.
    pub panel_opacity: PanelOpacity,
    /// The buttons of each workbench's bar the person changed.
    pub bar_sets: BTreeMap<WorkbenchCode, BarSet>,
    /// Where each panel of an add-on stands, by the add-on: kept apart, so it is set and reset on the add-on's page
    /// and kept while the add-on is off.
    pub add_on_places: BTreeMap<WorkbenchCode, BTreeMap<PanelKey, ron::Value>>,
}
