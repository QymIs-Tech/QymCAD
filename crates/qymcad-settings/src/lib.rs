//! What a person sets, what the machine remembers, and the keys.
//!
//! - [`Settings`]: the record, by sections, each with one `Default` that is the factory value of every field it holds
//!   ([`GeneralSettings`], [`AppearanceSettings`], [`ViewportSettings`], [`SnappingSettings`], [`GraphicsSettings`],
//!   [`UpdateSettings`], [`LayoutSettings`], [`HotkeySettings`]), plus one record per workbench that the workbench
//!   reads and writes itself. The settings name no workbench and hold no field of one: a tool default (the length a
//!   fresh extrusion starts with) is a field of its workbench's record, declared by a [`WorkbenchRow`] with its
//!   factory value, and read by the tools through [`SettingsStore::workbench_values`].
//! - [`MachineState`]: what this machine remembers apart from preferences (adapter, graphics step, last update check,
//!   recent files), in its own file and never in a profile.
//! - [`SettingRow`], [`own_rows`]: the table the settings window draws, searches and resets from; every value is
//!   judged by its row. [`RowPlace`]: the page and the group a row stands in; [`pages`] and [`groups`]: the list on
//!   the left, read from the rows, so the window names no workbench.
//! - [`SettingsStore`]: the only reader and writer of `settings.ron` and `machine.ron`, and the one door that changes a
//!   setting ([`SettingsStore::apply`]), answering with the [`Effect`]s the program must perform.
//! - [`hotkeys`]: chords, key sequences, the general rows, the refusal table of each system, rebinding with clashes.

mod add_ons;
mod choice;
mod field;
mod general;
pub mod hotkeys;
mod layout;
mod look;
mod machine;
mod page;
mod released;
mod rows;
mod snap;
mod store;
mod value;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub use add_ons::AddOnStates;
pub use choice::{Choice, ChoiceItem, Switched, Toggle, items_of};
pub use field::{FieldId, SectionId};
pub use general::{
    AutosaveEvery, GeneralSettings, HelpLanguageChoice, HelpOpens, ImportAsk, KernelThreads, MeshDensity, RecentLimit,
    StartScreen, StartWith, UndoCap,
};
pub use hotkeys::HotkeySettings;
pub use layout::{
    BarAlign, BarLines, BarLook, BarOpacity, BarSet, BarSize, Captions, LayoutSettings, NotACode, PanelKey,
    PanelOpacity, ToolBarPlace, WorkbenchCode,
};
pub use look::{
    AppearanceSettings, DevWatch, Engine, FaceShading, FieldOfView, GhostAlpha, GizmoSize, GraphicsSettings,
    IconChoice, ModelEdges, MouseNav, OrbitAbout, PickPrecision, Projection, Samples, UiScale, UpdateEvery,
    UpdateSettings, ViewcubeSize, ViewportSettings, ZoomAt, ZoomWhileEditing,
};
pub use machine::{
    AdapterChoice, AdapterPick, Backend, BuildRun, GraphicsStep, LastAsked, MachineState, RanAs, RecentFiles,
    RecentGone, RecentOpen,
};
pub use page::{PageId, RowPlace, Shelf, groups, named_apart, pages};
pub use released::{Carried, carried_from_released, released_action};
pub use rows::{
    Element, RowKind, RowRange, SettingRow, Special, StepWords, WorkbenchField, WorkbenchRow, add_on_places_row,
    own_row, own_rows, workbench_row,
};
pub use snap::{GridStep, SnapInference, SnappingSettings, TurnStep};
pub use store::{Applied, Opened, Saved, SettingsChange, SettingsStore, WorkbenchValue};
pub use value::{ChangeRefused, Effect, SettingValue, effects_of};

/// Everything a person sets. Read and written whole by the [`SettingsStore`]; a field the file does not hold takes
/// its factory value, and a field the program no longer has is dropped, so an old file costs only what changed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Language, help, start, imports, autosave, cores, undo, recent files.
    pub general: GeneralSettings,
    /// Colour scheme, interface scale, icon themes.
    pub appearance: AppearanceSettings,
    /// Projection, shading, the cube, the mouse, picking, ghosts.
    pub viewport: ViewportSettings,
    /// What the cursor and the handles snap to.
    pub snap: SnappingSettings,
    /// The engine and antialiasing.
    pub graphics: GraphicsSettings,
    /// The update check.
    pub update: UpdateSettings,
    /// Panel places and bars.
    pub layout: LayoutSettings,
    /// The keys the person changed.
    pub hotkeys: HotkeySettings,
    /// The switches of the add-ons.
    pub add_ons: AddOnStates,
    /// Each workbench's own record, by its code, as the workbench serialises it.
    pub workbenches: BTreeMap<WorkbenchCode, ron::Value>,
}
