//! The one folder of the program and its typed sub-folders.
//!
//! The application id and the folder name are two decisions, kept side by side here. The id says who the program is to
//! the desktop, to macOS and to Flathub; the folder says where a person's settings, schemes, templates and parts live.
//! Reported behaviour: settings and crash reports turned up in `~/.local/share/cad`, because the system's folder
//! helper uses only the last of the three parts it is given, and the last part of the id is `cad` - a name any other
//! program may take.
//!
//! One folder on every system, not a "config" beside a "data". Reported behaviour: half a person's files were in
//! `~/.config/qymcad` and half in `~/.local/share/qymcad`.

use std::path::{Path, PathBuf};

use qymcad_phrase::{Phrase, key};

use crate::{Refusal, ResourceKind, UnixSecs};

/// The reverse-DNS name of the program: `cad.qymis.tech` backwards, the project's own site.
pub const APP_ID: &str = "tech.qymis.cad";

/// The first part of the id, as the system's folder helper takes it.
const QUALIFIER: &str = "tech";

/// The second part of the id.
const ORGANISATION: &str = "qymis";

/// The name of the program's folder. Not the last part of the id: see the module comment. `qymcad-next` while the
/// rewrite lives beside the released program, so no run of it reads or writes the released program's settings,
/// schemes or crash journals in `qymcad`; the switch to the released folder is decided when the rewrite replaces it.
const FOLDER: &str = "qymcad-next";

/// The name of the released program's folder, beside this one under the same qualifier and organisation: where its
/// `app.ron` is read from while [`FOLDER`] is still not that folder. Once the two names are one, this path is the own
/// folder and is read once, not twice.
const RELEASED_FOLDER: &str = "qymcad";

/// The folder beside the executable whose presence makes the program portable.
const PORTABLE_MARK: &str = "library";

/// The name of the settings file inside [`Folder::Config`].
const SETTINGS_FILE: &str = "settings.ron";

/// The name of the file of what the machine remembers (chosen adapter, graphics step, last update check), inside
/// [`Folder::Data`].
const MACHINE_FILE: &str = "machine.ron";

/// The name of the released program's settings file, the store of the toolkit it ran on, inside [`Folder::Data`]: read
/// once, when this program finds no settings file of its own.
const RELEASED_SETTINGS_FILE: &str = "app.ron";

/// A folder of the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Folder {
    /// What sets how the program looks and starts (the settings file).
    Config,
    /// What the program remembers of this machine.
    Data,
    /// What can be thrown away and computed again.
    Cache,
    /// Crash reports and the journal of the last run.
    Crashes,
    /// Problem reports the person prepared.
    Reports,
    /// Autosaved copies of documents that have no file of their own yet.
    Autosave,
    /// The folder of one kind of resource.
    Resource(ResourceKind),
}

/// Whether the program runs from a folder of its own that carries its parts library with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Portability {
    /// Installed: every folder is under the person's folder of the program.
    Installed,
    /// Portable: a `library` folder lies beside the executable, and the parts library is written there.
    Portable {
        /// The folder of the executable.
        beside_exe: PathBuf,
    },
}

/// The program's folder on this machine, or the root a check put in its place.
///
/// A value, not a global: a run of checks makes its own with [`Home::under`] and can never write into a person's
/// folder. Reported behaviour: one run of the checks on a working machine replaced a person's settings and filled
/// their crash folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Home {
    root: PathBuf,
    portability: Portability,
    released: Option<PathBuf>,
}

impl Home {
    /// The program's folder of the person running it (`~/.local/share/qymcad`, `%APPDATA%\qymis\qymcad\data`,
    /// `~/Library/Application Support/tech.qymis.qymcad`), portable when a `library` folder lies beside the
    /// executable.
    ///
    /// # Errors
    ///
    /// A refusal when the system gives the program no per-user folder (some sandboxes).
    pub fn of_this_user() -> Result<Home, Refusal> {
        let dirs = directories::ProjectDirs::from(QUALIFIER, ORGANISATION, FOLDER)
            .ok_or_else(|| Refusal::failed(Phrase::new(key!("home-no-folder"))))?;
        let released = directories::ProjectDirs::from(QUALIFIER, ORGANISATION, RELEASED_FOLDER)
            .map(|released| released.data_dir().to_path_buf());
        let home = Home { released, ..Home::under(dirs.data_dir().to_path_buf()) };
        let beside = std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf));
        Ok(home.portable_if_marked(beside))
    }

    /// The same home, portable when the folder of the executable `beside` holds a `library` folder; as it is when it
    /// holds none or no folder is known.
    #[must_use]
    pub fn portable_if_marked(self, beside: Option<PathBuf>) -> Home {
        match beside {
            Some(folder) if folder.join(PORTABLE_MARK).is_dir() => self.portable_beside(folder),
            Some(_) | None => self,
        }
    }

    /// Everything the program writes, under `root`. For checks and runs driven from outside, which are the whole
    /// program and must not write where a person keeps their files.
    #[must_use]
    pub fn under(root: PathBuf) -> Home {
        Home { root, portability: Portability::Installed, released: None }
    }

    /// The same home, reading the released program's settings from `folder` too when its own folder has none. For
    /// checks: [`Home::of_this_user`] names the released folder itself.
    #[must_use]
    pub fn with_released_folder(self, folder: PathBuf) -> Home {
        Home { released: Some(folder), ..self }
    }

    /// The same home, portable: the parts library lives in `beside_exe/library/parts`.
    #[must_use]
    pub fn portable_beside(self, beside_exe: PathBuf) -> Home {
        Home { portability: Portability::Portable { beside_exe }, ..self }
    }

    /// The root of the program's folder.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Whether the program is portable.
    #[must_use]
    pub fn portability(&self) -> &Portability {
        &self.portability
    }

    /// The path of a folder. Nothing is created: the writer creates what it writes into.
    #[must_use]
    pub fn folder(&self, folder: Folder) -> PathBuf {
        match folder {
            Folder::Config | Folder::Data => self.root.clone(),
            Folder::Cache => self.root.join("cache"),
            Folder::Crashes => self.root.join("crashes"),
            Folder::Reports => self.root.join("reports"),
            Folder::Autosave => self.root.join("autosave"),
            Folder::Resource(kind) => match (&self.portability, kind.travels()) {
                (Portability::Portable { beside_exe }, true) => joined(beside_exe, kind.subfolder()),
                (Portability::Portable { .. } | Portability::Installed, _) => joined(&self.root, kind.subfolder()),
            },
        }
    }

    /// Whether the folder of `kind` is the portable one beside the executable.
    #[must_use]
    pub fn is_portable_for(&self, kind: ResourceKind) -> bool {
        matches!(self.portability, Portability::Portable { .. }) && kind.travels()
    }

    /// The settings file.
    #[must_use]
    pub fn settings_file(&self) -> PathBuf {
        self.folder(Folder::Config).join(SETTINGS_FILE)
    }

    /// The released program's settings file in the same folder: what a person set before the update.
    #[must_use]
    pub fn released_settings_file(&self) -> PathBuf {
        self.folder(Folder::Data).join(RELEASED_SETTINGS_FILE)
    }

    /// THE RELEASED PROGRAM'S SETTINGS FILES, in the order they are read: the one in this folder, then the one in the
    /// released program's folder (`qymcad`, beside this one) when that is another folder. The first that reads is
    /// carried.
    #[must_use]
    pub fn released_settings_files(&self) -> Vec<PathBuf> {
        let own = self.released_settings_file();
        let released = self.released.as_ref().map(|folder| folder.join(RELEASED_SETTINGS_FILE));
        std::iter::once(own.clone()).chain(released.filter(|file| *file != own)).collect()
    }

    /// The file of what this machine remembers apart from the person's preferences.
    #[must_use]
    pub fn machine_file(&self) -> PathBuf {
        self.folder(Folder::Data).join(MACHINE_FILE)
    }
}

/// A `/`-separated relative path joined onto a folder, one component at a time, so the separator of every system is
/// right.
fn joined(base: &Path, relative: &str) -> PathBuf {
    relative.split('/').fold(base.to_path_buf(), |path, part| path.join(part))
}

/// The name of one run of the program: its process id and the second it started. Two copies running at once never
/// share it, so each keeps its own autosave.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RunId(String);

impl RunId {
    /// The run of this process, started at `started`.
    #[must_use]
    pub fn of_this_process(started: UnixSecs) -> RunId {
        RunId(format!("{}-{}", started.0, std::process::id()))
    }

    /// The name as it appears in file names.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
