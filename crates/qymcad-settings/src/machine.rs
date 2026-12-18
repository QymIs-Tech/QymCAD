//! What the program remembers of this machine, apart from what the person prefers: the graphics adapter and the
//! step of the safe-graphics ladder, when the update site was last asked, the recent files, the unit last chosen for
//! a format without units.
//!
//! Kept in its own file (`machine.ron`) and never carried by a settings profile: a profile moved to another machine
//! must not bring this machine's graphics card or this machine's file paths with it. Reported behaviour: the chosen
//! adapter lived in a text file of the crash folder and the graphics step in the crash journal, apart from every
//! other setting.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use qymcad_home::UnixSecs;
use qymcad_phrase::{Arg, Key, Phrase, Said, Tone, key};
use serde::{Deserialize, Serialize};

/// A graphics interface of the system an adapter is offered through.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Backend {
    /// Direct3D 12.
    Dx12,
    /// Metal.
    Metal,
    /// Vulkan.
    Vulkan,
    /// OpenGL.
    Gl,
    /// Anything else.
    Other,
}

/// An adapter the person named: the card and the interface it was offered through, as the system reported both. One
/// card is offered through several interfaces, and the one that died is the one to name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdapterPick {
    /// The adapter's name as the driver gives it.
    pub name: String,
    /// The interface.
    pub backend: Backend,
}

/// Which graphics adapter draws.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AdapterChoice {
    /// The program chooses.
    #[default]
    Automatic,
    /// This one, while it is offered and the safe-graphics ladder lets it.
    Named(AdapterPick),
}

/// How far down the safe-graphics ladder the program starts, after starts that did not draw; safest last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GraphicsStep {
    /// The best card and the antialiasing of the settings.
    #[default]
    AsChosen,
    /// Without antialiasing.
    NoAntialiasing,
    /// With the other graphics interface of the same card.
    OtherBackend,
    /// On the processor.
    Processor,
}

impl GraphicsStep {
    /// One step safer; below the processor there is nothing.
    #[must_use]
    pub const fn down(self) -> GraphicsStep {
        match self {
            GraphicsStep::AsChosen => GraphicsStep::NoAntialiasing,
            GraphicsStep::NoAntialiasing => GraphicsStep::OtherBackend,
            GraphicsStep::OtherBackend | GraphicsStep::Processor => GraphicsStep::Processor,
        }
    }

    /// The catalogue key of what the status line says at this step; nothing at the first.
    #[must_use]
    pub const fn key(self) -> Option<Key> {
        match self {
            GraphicsStep::AsChosen => None,
            GraphicsStep::NoAntialiasing => Some(key!("gpu-safe-no-antialiasing")),
            GraphicsStep::OtherBackend => Some(key!("gpu-safe-other-backend")),
            GraphicsStep::Processor => Some(key!("gpu-safe-processor")),
        }
    }
}

/// When the update site was last asked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LastAsked {
    /// Never on this machine.
    #[default]
    Never,
    /// At this moment.
    At(UnixSecs),
}

/// The recent files, the newest first. A history of work, not a preference: a reset of the settings keeps it, and
/// the menu clears it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RecentFiles {
    files: Vec<PathBuf>,
}

impl RecentFiles {
    /// The files, the newest first.
    #[must_use]
    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }

    /// Put `path` first, removing it from further down, and keep at most `limit` files (never fewer than one). An
    /// empty path is no file and is not remembered: a row about nothing would stand in the menu.
    pub fn opened(&mut self, path: &Path, limit: usize) {
        if path.as_os_str().to_string_lossy().trim().is_empty() {
            return;
        }
        let limit = limit.max(1);
        self.files.retain(|file| file != path);
        self.files.insert(0, path.to_path_buf());
        self.files.truncate(limit);
    }

    /// Forget one file (it is gone from the disk).
    pub fn forget(&mut self, path: &Path) {
        self.files.retain(|file| file != path);
    }

    /// Forget every file.
    pub fn clear(&mut self) {
        self.files.clear();
    }

    /// Keep at most `limit` files, the newest.
    pub fn limit(&mut self, limit: usize) {
        self.files.truncate(limit);
    }
}

/// What a file of the recent list is when it is opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecentOpen {
    /// It is there: open it.
    There(PathBuf),
    /// It is gone from the disk (renamed, moved, a drive unmounted); it left the list, and the person is told.
    Gone(RecentGone),
}

/// A file of the recent list that is gone from the disk. A row that does nothing when clicked reads as a broken
/// program, so it is said and dropped, never left silently.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecentGone {
    /// The file.
    pub path: PathBuf,
}

impl Said for RecentGone {
    fn phrase(&self) -> Phrase {
        Phrase::new(key!("recent-missing")).with("path", Arg::path(&self.path))
    }

    fn tone(&self) -> Tone {
        Tone::Refusal
    }
}

/// What the program remembers of this machine.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MachineState {
    /// The adapter chosen.
    pub adapter: AdapterChoice,
    /// The adapter the last run that opened its window drew with: the start tries it first while the choice is the
    /// program's.
    pub drew: Option<AdapterPick>,
    /// The step of the safe-graphics ladder.
    pub graphics_step: GraphicsStep,
    /// When the update site was last asked. Kept beside nothing else: without it "once a day" would mean "at every
    /// start".
    pub update_last_asked: LastAsked,
    /// The recent files.
    pub recent: RecentFiles,
    /// The unit last chosen for a format without units, by the format's code: the next file of it comes in the same.
    pub import_units: BTreeMap<String, String>,
    /// What a tool chose last, kept for the next run of the program, by the tool's code: the choice of each group of
    /// its bar by the code of the group (the machine a machining is done on).
    pub tool_choices: BTreeMap<String, BTreeMap<String, String>>,
    /// The build of the program the last start on this machine ran as.
    pub ran_as: RanAs,
}

/// THE BUILD THE LAST START RAN AS: what tells the first start of another version, which opens no project by itself
/// - a project the version before left can hang the start of this one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RanAs {
    /// No start of this program has run here yet, or one of a version that kept no build: a machine the version before
    /// ran on.
    #[default]
    Never,
    /// The build, as its stamp says it (the release tag, or the version and the commit of a build of no release).
    Build {
        /// The line of the build.
        line: String,
    },
}

/// Whether a start runs the build the last start ran as, or another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildRun {
    /// The same build.
    Same,
    /// Another build, or the first start this program records.
    New,
}

impl MachineState {
    /// WHETHER `build` IS THE BUILD THE LAST START RAN AS ([`RanAs`]): the one rule of the first start of a version.
    #[must_use]
    pub fn build_run(&self, build: &str) -> BuildRun {
        match &self.ran_as {
            RanAs::Build { line } if line == build => BuildRun::Same,
            RanAs::Build { .. } | RanAs::Never => BuildRun::New,
        }
    }
}
