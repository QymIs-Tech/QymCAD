//! The value of every field as the window reads and writes it, and what a change of each field asks of the program.
//!
//! One exhaustive match per direction, over [`FieldId`]: a field added to a section record without a row, a value
//! or an effect does not compile.

use std::collections::BTreeMap;

use qymcad_home::ResourceId;
use qymcad_phrase::{Arg, Key, LanguageChoice, Phrase, Said, Tone, key};
use qymcad_value::{CountRange, LimitError, count_of};

use crate::AddOnStates;
use crate::choice::{Choice, Switched, Toggle};
use crate::field::FieldId;
use crate::general::{
    AutosaveEvery, HelpLanguageChoice, HelpOpens, ImportAsk, KernelThreads, MeshDensity, RecentLimit, StartScreen,
    StartWith, UndoCap,
};
use crate::hotkeys::HotkeySettings;
use crate::layout::{
    BarAlign, BarLines, BarOpacity, BarSet, BarSize, Captions, PanelKey, PanelOpacity, ToolBarPlace, WorkbenchCode,
};
use crate::look::{
    Engine, FaceShading, FieldOfView, GhostAlpha, GizmoSize, IconChoice, MouseNav, OrbitAbout, PickPrecision,
    Projection, Samples, UiScale, UpdateEvery, ViewcubeSize, ZoomAt, ZoomWhileEditing,
};
use crate::machine::{AdapterChoice, MachineState};
use crate::rows::{RowKind, SettingRow};
use crate::snap::{GridStep, SnapInference, TurnStep};
use crate::{ModelEdges, Settings};

/// The value of one setting as the window shows it and passes it back.
#[derive(Clone, Debug, PartialEq)]
pub enum SettingValue {
    /// A number of a number row.
    Number(f64),
    /// The code of a variant of a choice row.
    Choice(String),
    /// A tick box.
    Switch(Switched),
    /// The interface's language.
    Language(LanguageChoice),
    /// The help's language.
    HelpLanguage(HelpLanguageChoice),
    /// A resource by id.
    Resource(ResourceId),
    /// The icon themes.
    Icons(IconChoice),
    /// The panel places.
    Places(BTreeMap<PanelKey, ron::Value>),
    /// The bar buttons of every workbench.
    BarSets(BTreeMap<WorkbenchCode, BarSet>),
    /// The keys.
    Hotkeys(HotkeySettings),
    /// The switches of the add-ons.
    AddOns(AddOnStates),
    /// The graphics adapter.
    Adapter(AdapterChoice),
    /// A whole settings record (a profile imported).
    Profile(Box<Settings>),
    /// A field of a workbench's record, as the workbench stores it.
    Workbench(ron::Value),
}

/// What a change asks of the program besides storing it. The window performs the effects; the store only says them.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Effect {
    /// Rebuild the words in the new language.
    Language,
    /// Show every number with the decimals now set.
    Numbers,
    /// Show the help in the new language.
    HelpLanguage,
    /// Put the new colour scheme in, icons recoloured with it.
    Theme,
    /// Rescale the interface.
    UiScale,
    /// Load the icon cascade again.
    IconThemes,
    /// Drop the cached pictures of the view: projection, shading, ghosts, the engine.
    RenderCache,
    /// Tell the kernel how many cores it has.
    KernelThreads,
    /// Lay the display meshes of the bodies again at the new density.
    MeshDensity,
    /// Trim the undo history to the new length.
    UndoCap,
    /// Restart the autosave clock.
    Autosave,
    /// Trim the recent files to the new limit.
    Recent,
    /// Lay the panels and bars out again.
    Layout,
    /// Read the keys again.
    Hotkeys,
    /// Takes effect at the next start; the window says so.
    Restart,
    /// A workbench's record changed; the workbench reads it again.
    Workbench(WorkbenchCode),
    /// An add-on switched on or off: the registry of the workbenches is built again, its tools, panels, cards,
    /// settings pages and words with it, with no restart.
    AddOns,
}

/// Why a value was not taken.
#[derive(Clone, Debug, PartialEq)]
pub enum ChangeRefused {
    /// The number is not a value of the row.
    Limit {
        /// The row's label.
        setting: Key,
        /// Why.
        why: LimitError,
    },
    /// The code names no variant of the choice.
    UnknownChoice {
        /// The code passed.
        code: String,
    },
    /// The value is not of the row's kind (a number for a choice).
    WrongKind,
    /// No row declares the field: a workbench field not registered.
    NoSuchRow,
    /// The name of a workbench's row is not a code (`[a-z0-9][a-z0-9-]*`): a tool could not refer to it, so it would
    /// be shown and kept and never read.
    NotACode {
        /// The name given.
        name: String,
    },
}

impl Said for ChangeRefused {
    fn phrase(&self) -> Phrase {
        match self {
            ChangeRefused::Limit { setting, why } => Phrase::new(key!("settings-value-refused"))
                .with("setting", Arg::Phrase(Box::new(Phrase::new(*setting))))
                .with("why", Arg::Phrase(Box::new(why.phrase()))),
            ChangeRefused::UnknownChoice { code } => {
                Phrase::new(key!("settings-unknown-choice")).with("code", Arg::Text(code.clone()))
            }
            ChangeRefused::WrongKind => Phrase::new(key!("settings-wrong-kind")),
            ChangeRefused::NoSuchRow => Phrase::new(key!("settings-no-such-row")),
            ChangeRefused::NotACode { name } => {
                Phrase::new(key!("settings-row-not-a-code")).with("name", Arg::Text(name.clone()))
            }
        }
    }

    fn tone(&self) -> Tone {
        match self {
            ChangeRefused::Limit { .. } | ChangeRefused::UnknownChoice { .. } => Tone::Refusal,
            ChangeRefused::WrongKind | ChangeRefused::NoSuchRow | ChangeRefused::NotACode { .. } => Tone::Error,
        }
    }
}

/// The settings and the machine state together, as one field may live in either.
pub(crate) struct Held<'a> {
    pub(crate) settings: &'a mut Settings,
    pub(crate) machine: &'a mut MachineState,
}

/// A number as stored in a whole field.
fn whole(value: f64) -> Option<u32> {
    count_of(value, CountRange { min: 0, max: u32::MAX })
}

/// The value of `field`.
pub(crate) fn read(settings: &Settings, machine: &MachineState, field: &FieldId) -> SettingValue {
    let general = &settings.general;
    let viewport = &settings.viewport;
    let bar = &settings.layout.bar;
    match field {
        FieldId::Language => SettingValue::Language(general.language.clone()),
        FieldId::HelpLanguage => SettingValue::HelpLanguage(general.help_language.clone()),
        FieldId::HelpOpens => choice(general.help_opens),
        FieldId::StartWith => SettingValue::Switch(general.start_with.switched()),
        FieldId::StartScreen => SettingValue::Switch(general.start_screen.switched()),
        FieldId::ImportAsk => SettingValue::Switch(general.import_ask.switched()),
        FieldId::Autosave => SettingValue::Number(f64::from(u32::from(general.autosave))),
        FieldId::KernelThreads => SettingValue::Number(f64::from(u32::from(general.kernel_threads))),
        FieldId::MeshDensity => choice(general.mesh_density),
        FieldId::UndoCap => SettingValue::Number(f64::from(general.undo_cap.0)),
        FieldId::RecentLimit => SettingValue::Number(f64::from(general.recent_limit.0)),
        FieldId::LengthDecimals => SettingValue::Number(f64::from(general.numbers.length_decimals.count())),
        FieldId::AngleDecimals => SettingValue::Number(f64::from(general.numbers.angle_decimals.count())),
        FieldId::Scheme => SettingValue::Resource(settings.appearance.scheme.clone()),
        FieldId::UiScale => SettingValue::Number(settings.appearance.ui_scale.0),
        FieldId::Icons => SettingValue::Icons(settings.appearance.icons.clone()),
        FieldId::Projection => choice(viewport.projection),
        FieldId::Shading => choice(viewport.shading),
        FieldId::ModelEdges => SettingValue::Switch(viewport.edges.switched()),
        FieldId::Viewcube => choice(viewport.viewcube),
        FieldId::GizmoSize => choice(viewport.gizmo),
        FieldId::Mouse => choice(viewport.mouse),
        FieldId::ZoomAt => choice(viewport.zoom_at),
        FieldId::ZoomEditing => choice(viewport.zoom_editing),
        FieldId::OrbitAbout => choice(viewport.orbit_about),
        FieldId::Pick => choice(viewport.pick),
        FieldId::Ghost => SettingValue::Number(f64::from(viewport.ghost.0)),
        FieldId::FieldOfView => SettingValue::Number(viewport.field_of_view.0),
        FieldId::SnapInference => SettingValue::Switch(settings.snap.inference.switched()),
        FieldId::GridStep => SettingValue::Number(settings.snap.grid.0),
        FieldId::TurnStep => SettingValue::Number(settings.snap.turn.0),
        FieldId::Engine => choice(settings.graphics.engine),
        FieldId::Antialiasing => choice(settings.graphics.antialiasing),
        FieldId::Adapter => SettingValue::Adapter(machine.adapter.clone()),
        FieldId::UpdateEvery => choice(settings.update.every),
        FieldId::Places => SettingValue::Places(settings.layout.places.clone()),
        FieldId::AddOnPlaces(add_on) => {
            SettingValue::Places(settings.layout.add_on_places.get(add_on).cloned().unwrap_or_default())
        }
        FieldId::BarSize => SettingValue::Number(bar.size.0),
        FieldId::BarLines => choice(bar.lines),
        FieldId::BarAlign => choice(bar.align),
        FieldId::ToolBar => choice(bar.tool_bar),
        FieldId::BarOpacity => SettingValue::Number(f64::from(bar.opacity.0)),
        FieldId::PanelOpacity => SettingValue::Number(f64::from(settings.layout.panel_opacity.0)),
        FieldId::BarCaptions => SettingValue::Switch(bar.captions.switched()),
        FieldId::BarSets => SettingValue::BarSets(settings.layout.bar_sets.clone()),
        FieldId::AddOns => SettingValue::AddOns(settings.add_ons.clone()),
        FieldId::Hotkeys => SettingValue::Hotkeys(settings.hotkeys.clone()),
        FieldId::Profile => SettingValue::Profile(Box::new(settings.clone())),
        FieldId::Workbench { bench, name } => match workbench_field(settings, bench, name) {
            Some(ron::Value::Number(number)) => SettingValue::Number(number.into_f64()),
            Some(ron::Value::String(code)) => SettingValue::Choice(code),
            Some(ron::Value::Bool(on)) => SettingValue::Switch(Switched::from(on)),
            Some(raw) => SettingValue::Workbench(raw),
            None => SettingValue::Workbench(ron::Value::Unit),
        },
    }
}

/// The value of a choice field.
fn choice<T: Choice>(variant: T) -> SettingValue {
    SettingValue::Choice(variant.code().to_owned())
}

/// The variant of a choice value.
fn chosen<T: Choice>(value: SettingValue) -> Result<T, ChangeRefused> {
    match value {
        SettingValue::Choice(code) => T::from_code(&code).ok_or(ChangeRefused::UnknownChoice { code }),
        SettingValue::Number(_)
        | SettingValue::Switch(_)
        | SettingValue::Language(_)
        | SettingValue::HelpLanguage(_)
        | SettingValue::Resource(_)
        | SettingValue::Icons(_)
        | SettingValue::Places(_)
        | SettingValue::BarSets(_)
        | SettingValue::AddOns(_)
        | SettingValue::Hotkeys(_)
        | SettingValue::Adapter(_)
        | SettingValue::Profile(_)
        | SettingValue::Workbench(_) => Err(ChangeRefused::WrongKind),
    }
}

/// The state of a switch value.
fn switched<T: Toggle>(value: &SettingValue) -> Result<T, ChangeRefused> {
    match value {
        SettingValue::Switch(state) => Ok(T::of(*state)),
        SettingValue::Number(_)
        | SettingValue::Choice(_)
        | SettingValue::Language(_)
        | SettingValue::HelpLanguage(_)
        | SettingValue::Resource(_)
        | SettingValue::Icons(_)
        | SettingValue::Places(_)
        | SettingValue::BarSets(_)
        | SettingValue::AddOns(_)
        | SettingValue::Hotkeys(_)
        | SettingValue::Adapter(_)
        | SettingValue::Profile(_)
        | SettingValue::Workbench(_) => Err(ChangeRefused::WrongKind),
    }
}

/// A number judged by the row of its field.
fn judged(row: &SettingRow, value: &SettingValue) -> Result<f64, ChangeRefused> {
    let SettingValue::Number(number) = value else { return Err(ChangeRefused::WrongKind) };
    let RowKind::Number(range) = &row.kind else { return Err(ChangeRefused::WrongKind) };
    range.spec.judge(*number).map_err(|why| ChangeRefused::Limit { setting: row.label, why })
}

/// A judged number as a whole field.
fn judged_whole(row: &SettingRow, value: &SettingValue) -> Result<u32, ChangeRefused> {
    whole(judged(row, value)?).ok_or(ChangeRefused::WrongKind)
}

/// The decimals `value` asks for, within what a number is shown with.
fn decimals(row: &SettingRow, value: &SettingValue) -> Result<qymcad_value::Decimals, ChangeRefused> {
    let count = u8::try_from(judged_whole(row, value)?).map_err(|_| ChangeRefused::WrongKind)?;
    qymcad_value::Decimals::new(count).ok_or(ChangeRefused::WrongKind)
}

/// Write `value` into the field of `row`. Nothing is written when the value is refused.
pub(crate) fn write(held: &mut Held<'_>, row: &SettingRow, value: SettingValue) -> Result<(), ChangeRefused> {
    let settings = &mut *held.settings;
    match &row.field {
        FieldId::Language => {
            let SettingValue::Language(language) = value else { return Err(ChangeRefused::WrongKind) };
            settings.general.language = language;
        }
        FieldId::HelpLanguage => {
            let SettingValue::HelpLanguage(language) = value else { return Err(ChangeRefused::WrongKind) };
            settings.general.help_language = language;
        }
        FieldId::HelpOpens => settings.general.help_opens = chosen::<HelpOpens>(value)?,
        FieldId::StartWith => settings.general.start_with = switched::<StartWith>(&value)?,
        FieldId::StartScreen => settings.general.start_screen = switched::<StartScreen>(&value)?,
        FieldId::ImportAsk => settings.general.import_ask = switched::<ImportAsk>(&value)?,
        FieldId::Autosave => settings.general.autosave = AutosaveEvery::from(judged_whole(row, &value)?),
        FieldId::KernelThreads => settings.general.kernel_threads = KernelThreads::from(judged_whole(row, &value)?),
        FieldId::MeshDensity => settings.general.mesh_density = chosen::<MeshDensity>(value)?,
        FieldId::UndoCap => settings.general.undo_cap = UndoCap(judged_whole(row, &value)?),
        FieldId::RecentLimit => settings.general.recent_limit = RecentLimit(judged_whole(row, &value)?),
        FieldId::LengthDecimals => settings.general.numbers.length_decimals = decimals(row, &value)?,
        FieldId::AngleDecimals => settings.general.numbers.angle_decimals = decimals(row, &value)?,
        FieldId::Scheme => {
            let SettingValue::Resource(id) = value else { return Err(ChangeRefused::WrongKind) };
            settings.appearance.scheme = id;
        }
        FieldId::UiScale => settings.appearance.ui_scale = UiScale(judged(row, &value)?),
        FieldId::Icons => {
            let SettingValue::Icons(icons) = value else { return Err(ChangeRefused::WrongKind) };
            settings.appearance.icons = icons;
        }
        FieldId::Projection => settings.viewport.projection = chosen::<Projection>(value)?,
        FieldId::Shading => settings.viewport.shading = chosen::<FaceShading>(value)?,
        FieldId::ModelEdges => settings.viewport.edges = switched::<ModelEdges>(&value)?,
        FieldId::Viewcube => settings.viewport.viewcube = chosen::<ViewcubeSize>(value)?,
        FieldId::GizmoSize => settings.viewport.gizmo = chosen::<GizmoSize>(value)?,
        FieldId::Mouse => settings.viewport.mouse = chosen::<MouseNav>(value)?,
        FieldId::ZoomAt => settings.viewport.zoom_at = chosen::<ZoomAt>(value)?,
        FieldId::ZoomEditing => settings.viewport.zoom_editing = chosen::<ZoomWhileEditing>(value)?,
        FieldId::OrbitAbout => settings.viewport.orbit_about = chosen::<OrbitAbout>(value)?,
        FieldId::Pick => settings.viewport.pick = chosen::<PickPrecision>(value)?,
        FieldId::Ghost => settings.viewport.ghost = GhostAlpha(judged_whole(row, &value)?),
        FieldId::FieldOfView => settings.viewport.field_of_view = FieldOfView(judged(row, &value)?),
        FieldId::SnapInference => settings.snap.inference = switched::<SnapInference>(&value)?,
        FieldId::GridStep => settings.snap.grid = GridStep(judged(row, &value)?),
        FieldId::TurnStep => settings.snap.turn = TurnStep(judged(row, &value)?),
        FieldId::Engine => settings.graphics.engine = chosen::<Engine>(value)?,
        FieldId::Antialiasing => settings.graphics.antialiasing = chosen::<Samples>(value)?,
        FieldId::Adapter => {
            let SettingValue::Adapter(adapter) = value else { return Err(ChangeRefused::WrongKind) };
            held.machine.adapter = adapter;
        }
        FieldId::UpdateEvery => settings.update.every = chosen::<UpdateEvery>(value)?,
        FieldId::Places => {
            let SettingValue::Places(places) = value else { return Err(ChangeRefused::WrongKind) };
            settings.layout.places = places;
        }
        FieldId::AddOnPlaces(add_on) => {
            let SettingValue::Places(places) = value else { return Err(ChangeRefused::WrongKind) };
            if places.is_empty() {
                let _was = settings.layout.add_on_places.remove(add_on);
            } else {
                let _was = settings.layout.add_on_places.insert(add_on.clone(), places);
            }
        }
        FieldId::BarSize => settings.layout.bar.size = BarSize(judged(row, &value)?),
        FieldId::BarLines => settings.layout.bar.lines = chosen::<BarLines>(value)?,
        FieldId::BarAlign => settings.layout.bar.align = chosen::<BarAlign>(value)?,
        FieldId::ToolBar => settings.layout.bar.tool_bar = chosen::<ToolBarPlace>(value)?,
        FieldId::BarOpacity => settings.layout.bar.opacity = BarOpacity(judged_whole(row, &value)?),
        FieldId::PanelOpacity => settings.layout.panel_opacity = PanelOpacity(judged_whole(row, &value)?),
        FieldId::BarCaptions => settings.layout.bar.captions = switched::<Captions>(&value)?,
        FieldId::BarSets => {
            let SettingValue::BarSets(sets) = value else { return Err(ChangeRefused::WrongKind) };
            settings.layout.bar_sets = sets;
        }
        FieldId::AddOns => {
            let SettingValue::AddOns(states) = value else { return Err(ChangeRefused::WrongKind) };
            settings.add_ons = states;
        }
        FieldId::Hotkeys => {
            let SettingValue::Hotkeys(hotkeys) = value else { return Err(ChangeRefused::WrongKind) };
            settings.hotkeys = hotkeys;
        }
        FieldId::Profile => {
            let SettingValue::Profile(profile) = value else { return Err(ChangeRefused::WrongKind) };
            *settings = *profile;
        }
        FieldId::Workbench { bench, name } => {
            let stored = workbench_stored(row, value)?;
            set_workbench_field(settings, bench, name, stored);
        }
    }
    Ok(())
}

/// THE VALUE A WORKBENCH'S RECORD STORES for `value` in the field of `row`, judged by the row: a number of its range,
/// the code of one of its choices, a switch, a panel's own value. The one judge of a workbench's field: the factory
/// value a workbench declares ([`crate::workbench_row`]), every change of the field and a value read from the file pass
/// it alike, so a tool default never holds a value its row refuses (a switch in a length row, read as no number).
///
/// # Errors
///
/// [`ChangeRefused::Limit`] for a number out of the range, [`ChangeRefused::UnknownChoice`] for a code no choice of
/// the row has, [`ChangeRefused::WrongKind`] for a value of another kind, and for a row of a language or a resource,
/// which a workbench's record does not hold.
pub(crate) fn workbench_stored(row: &SettingRow, value: SettingValue) -> Result<ron::Value, ChangeRefused> {
    match (&row.kind, value) {
        (RowKind::Number(_), SettingValue::Number(number)) => {
            Ok(ron::Value::Number(ron::Number::from(judged(row, &SettingValue::Number(number))?)))
        }
        (RowKind::Choice(items), SettingValue::Choice(code)) => {
            if items.iter().any(|item| item.code == code) {
                Ok(ron::Value::String(code))
            } else {
                Err(ChangeRefused::UnknownChoice { code })
            }
        }
        (RowKind::Switch, SettingValue::Switch(state)) => Ok(ron::Value::Bool(bool::from(state))),
        (RowKind::Panel, SettingValue::Workbench(raw)) => Ok(raw),
        (
            RowKind::Number(_)
            | RowKind::Choice(_)
            | RowKind::Switch
            | RowKind::Language
            | RowKind::Resource(_)
            | RowKind::Panel,
            _,
        ) => Err(ChangeRefused::WrongKind),
    }
}

/// What a change of `field` asks of the program.
#[must_use]
pub fn effects_of(field: &FieldId) -> Vec<Effect> {
    match field {
        FieldId::Language => vec![Effect::Language],
        FieldId::HelpLanguage => vec![Effect::HelpLanguage],
        FieldId::Scheme => vec![Effect::Theme],
        FieldId::UiScale => vec![Effect::UiScale],
        FieldId::Icons => vec![Effect::IconThemes],
        FieldId::Projection | FieldId::Shading | FieldId::ModelEdges | FieldId::Ghost | FieldId::FieldOfView => {
            vec![Effect::RenderCache]
        }
        FieldId::KernelThreads => vec![Effect::KernelThreads],
        FieldId::MeshDensity => vec![Effect::MeshDensity],
        FieldId::UndoCap => vec![Effect::UndoCap],
        FieldId::Autosave => vec![Effect::Autosave],
        FieldId::RecentLimit => vec![Effect::Recent],
        FieldId::LengthDecimals | FieldId::AngleDecimals => vec![Effect::Numbers],
        // the engine is chosen when the window starts, as the antialiasing and the adapter are
        FieldId::Antialiasing | FieldId::Adapter | FieldId::Engine => vec![Effect::Restart],
        FieldId::Places
        | FieldId::AddOnPlaces(_)
        | FieldId::BarSize
        | FieldId::BarLines
        | FieldId::BarAlign
        | FieldId::ToolBar
        | FieldId::BarOpacity
        | FieldId::PanelOpacity
        | FieldId::BarCaptions
        | FieldId::BarSets => vec![Effect::Layout],
        FieldId::Hotkeys => vec![Effect::Hotkeys],
        FieldId::AddOns => vec![Effect::AddOns],
        FieldId::Workbench { bench, .. } => vec![Effect::Workbench(bench.clone())],
        FieldId::HelpOpens
        | FieldId::StartWith
        | FieldId::StartScreen
        | FieldId::ImportAsk
        | FieldId::Viewcube
        | FieldId::GizmoSize
        | FieldId::Mouse
        | FieldId::ZoomAt
        | FieldId::ZoomEditing
        | FieldId::OrbitAbout
        | FieldId::Pick
        | FieldId::UpdateEvery
        | FieldId::SnapInference
        | FieldId::GridStep
        | FieldId::TurnStep
        | FieldId::Profile => Vec::new(),
    }
}

/// One field of a workbench's record, when the record is a map holding it.
fn workbench_field(settings: &Settings, bench: &WorkbenchCode, name: &str) -> Option<ron::Value> {
    let ron::Value::Map(map) = settings.workbenches.get(bench)? else { return None };
    map.get(&ron::Value::String(name.to_owned())).cloned()
}

/// Set one field of a workbench's record, making the record a map when it is not one.
fn set_workbench_field(settings: &mut Settings, bench: &WorkbenchCode, name: &str, stored: ron::Value) {
    let record = settings.workbenches.entry(bench.clone()).or_insert_with(|| ron::Value::Map(ron::Map::new()));
    if !matches!(record, ron::Value::Map(_)) {
        *record = ron::Value::Map(ron::Map::new());
    }
    if let ron::Value::Map(map) = record {
        map.insert(ron::Value::String(name.to_owned()), stored);
    }
}
