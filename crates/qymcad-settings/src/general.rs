//! The general section: language, help, what the program starts with, imports, autosave, cores, undo, recent files.
//!
//! Every number here is a type of its own with its range in the row table (`rows.rs`), and every switch an enum, so
//! the factory value of each field is written once, in its section's `Default`.

use qymcad_phrase::{Key, LanguageChoice, LanguageCode, key};
use qymcad_value::NumberStyle;
use serde::{Deserialize, Serialize};

use crate::choice::{Choice, Toggle};

/// The language of the help, apart from the interface's. CAD terms are English, and someone working in a translated
/// interface may want to read the articles in English, to match manuals and forums; the reverse holds too.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HelpLanguageChoice {
    /// The interface's language.
    #[default]
    AsInterface,
    /// This language.
    Chosen(LanguageCode),
}

/// Where a help article opens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HelpOpens {
    /// In the program's own window: engineering software explains itself without the internet.
    #[default]
    InWindow,
    /// On the site, in the browser: handy on a second monitor.
    OnSite,
}

impl Choice for HelpOpens {
    const ALL: &'static [HelpOpens] = &[HelpOpens::InWindow, HelpOpens::OnSite];

    fn code(self) -> &'static str {
        match self {
            HelpOpens::InWindow => "in-window",
            HelpOpens::OnSite => "on-site",
        }
    }

    fn label(self) -> Key {
        match self {
            HelpOpens::InWindow => key!("settings-help-open-window"),
            HelpOpens::OnSite => key!("settings-help-open-browser"),
        }
    }
}

/// Which document the program opens with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StartWith {
    /// The project open when the program closed; with none, an empty document.
    #[default]
    LastProject,
    /// An empty document.
    EmptyDocument,
}

impl Toggle for StartWith {
    const ON: StartWith = StartWith::LastProject;
    const OFF: StartWith = StartWith::EmptyDocument;
}

/// Whether the start screen comes up by itself on an empty document. Apart from [`StartWith`]: one answers which
/// document, the other whether to be greeted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StartScreen {
    /// It comes up.
    #[default]
    Shown,
    /// An empty document simply opens; the screen stays reachable from the menu.
    Hidden,
}

impl Toggle for StartScreen {
    const ON: StartScreen = StartScreen::Shown;
    const OFF: StartScreen = StartScreen::Hidden;
}

/// When an import asks for its units and scale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ImportAsk {
    /// Only for a file without units and for a model under 1 mm or over 10 m.
    #[default]
    WhenUnclear,
    /// On every import.
    Always,
}

impl Toggle for ImportAsk {
    const ON: ImportAsk = ImportAsk::Always;
    const OFF: ImportAsk = ImportAsk::WhenUnclear;
}

/// How often an autosave is written. Stored as seconds, 0 for never; the range is in the row table.
///
/// A setting rather than a constant: on a heavy assembly the write is noticeable, and some want fifteen minutes while
/// others want thirty seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "u32", into = "u32")]
pub enum AutosaveEvery {
    /// No autosave.
    Never,
    /// Every this many seconds.
    Seconds(u32),
}

impl Default for AutosaveEvery {
    /// Three minutes.
    fn default() -> AutosaveEvery {
        AutosaveEvery::Seconds(180)
    }
}

impl From<u32> for AutosaveEvery {
    fn from(seconds: u32) -> AutosaveEvery {
        if seconds == 0 { AutosaveEvery::Never } else { AutosaveEvery::Seconds(seconds) }
    }
}

impl From<AutosaveEvery> for u32 {
    fn from(every: AutosaveEvery) -> u32 {
        match every {
            AutosaveEvery::Never => 0,
            AutosaveEvery::Seconds(seconds) => seconds,
        }
    }
}

/// How many cores a rebuild may take. Stored as a count, 0 for all but one.
///
/// A count rather than a count and a tick: one core is the off switch, and a flag beside it would allow "off, eight
/// cores", which means nothing. All but one by default, so the machine stays usable while a heavy rebuild runs.
/// Measured on the reference documents: the scenario document rebuilds in 17.2 s on all cores against 20.3 s on one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "u32", into = "u32")]
pub enum KernelThreads {
    /// Every core but one.
    #[default]
    AllButOne,
    /// Exactly this many.
    Exactly(u32),
}

impl From<u32> for KernelThreads {
    fn from(cores: u32) -> KernelThreads {
        if cores == 0 { KernelThreads::AllButOne } else { KernelThreads::Exactly(cores) }
    }
}

impl From<KernelThreads> for u32 {
    fn from(threads: KernelThreads) -> u32 {
        match threads {
            KernelThreads::AllButOne => 0,
            KernelThreads::Exactly(cores) => cores,
        }
    }
}

/// How many undo steps are kept. Memory against the length of the history is a person's choice: a snapshot of an
/// assembly weighs tens of megabytes, and some people roll back fifty steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UndoCap(pub u32);

impl Default for UndoCap {
    /// Forty steps.
    fn default() -> UndoCap {
        UndoCap(40)
    }
}

/// How many recent files are remembered. A screen-long list is useless: it is searched by eye.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RecentLimit(pub u32);

impl Default for RecentLimit {
    /// Ten files.
    fn default() -> RecentLimit {
        RecentLimit(10)
    }
}

/// HOW FINELY BODIES ARE DRAWN: the step their display meshes are laid at. A drawing setting of the program, not of the
/// document. Reported behaviour: the precision kept in the document made bodies angular whatever was chosen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MeshDensity {
    /// Coarse and fast: heavy assemblies.
    Draft,
    /// The ordinary step.
    #[default]
    Normal,
    /// Round faces drawn smooth up close; a rebuild takes longer.
    Fine,
}

impl Choice for MeshDensity {
    const ALL: &'static [MeshDensity] = &[MeshDensity::Draft, MeshDensity::Normal, MeshDensity::Fine];

    fn code(self) -> &'static str {
        match self {
            MeshDensity::Draft => "draft",
            MeshDensity::Normal => "normal",
            MeshDensity::Fine => "fine",
        }
    }

    fn label(self) -> Key {
        match self {
            MeshDensity::Draft => key!("quality-draft"),
            MeshDensity::Normal => key!("quality-normal"),
            MeshDensity::Fine => key!("quality-fine"),
        }
    }
}

/// The general section.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralSettings {
    /// The interface's language.
    pub language: LanguageChoice,
    /// The help's language.
    pub help_language: HelpLanguageChoice,
    /// Where the help opens.
    pub help_opens: HelpOpens,
    /// Which document the program opens with.
    pub start_with: StartWith,
    /// Whether the start screen comes up.
    pub start_screen: StartScreen,
    /// When an import asks for units.
    pub import_ask: ImportAsk,
    /// How often an autosave is written.
    pub autosave: AutosaveEvery,
    /// How many cores a rebuild takes.
    pub kernel_threads: KernelThreads,
    /// How finely bodies are drawn.
    pub mesh_density: MeshDensity,
    /// How many undo steps are kept.
    pub undo_cap: UndoCap,
    /// How many recent files are remembered.
    pub recent_limit: RecentLimit,
    /// How numbers are shown: the decimals of a length (millimetres) and of an angle (degrees); the words of the program
    /// read it ([`qymcad_value::format_value`]).
    pub numbers: NumberStyle,
}
