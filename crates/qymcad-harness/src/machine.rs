//! THE MACHINE A CHECK RUNS THE PROGRAM ON: the size of its screen, the language its system speaks, the home folder
//! the program reads and writes, and whether the program has run there before. The home of a check lives under the
//! build's own folder of checks, never the system's temporary folder, and is removed when the check lets it go.
//!
//! [`Tier`] is how much a run checks, read once from `QYMCAD_TIER`.

use std::path::{Path, PathBuf};

use qymcad::harness::{MachineGraphics, ScreenSize, StartSplash, ThisCopy, WindowDensity};

use crate::error::DriverError;

/// The folder under the build's folder of checks that every home of a check is made in.
const CHECKS: &str = "qymcad-checks";

/// The window of the checks, points: the size the old whole-window checks used (1280 x 800), wide enough that the
/// bar of every workbench stands on one row.
pub const SCREEN: ScreenSize = ScreenSize { width: 1280.0, height: 800.0 };

/// The most homes one check may make under one name: past that the folder of checks is full of leftovers.
const MOST_HOMES: u32 = 10_000;

/// A HOME FOLDER OF A CHECK, fresh and empty, under `<root>/qymcad-checks/`; removed when dropped. Its name is the
/// check's own name, the process and the first free number, so checks running side by side never share one and no
/// counter is held between them.
#[derive(Debug)]
pub struct CheckHome {
    path: PathBuf,
}

impl CheckHome {
    /// A fresh home named after `check` under `root` (a check passes its build's `CARGO_TARGET_TMPDIR`).
    ///
    /// # Errors
    /// [`DriverError::Folder`] when the folder cannot be made.
    pub fn under(root: &Path, check: &str) -> Result<CheckHome, DriverError> {
        let folder = root.join(CHECKS);
        std::fs::create_dir_all(&folder)
            .map_err(|error| DriverError::Folder { path: folder.clone(), kind: error.kind() })?;
        let process = std::process::id();
        for number in 0..MOST_HOMES {
            let path = folder.join(format!("{check}-{process}-{number}"));
            match std::fs::create_dir(&path) {
                Ok(()) => return Ok(CheckHome { path }),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(DriverError::Folder { path, kind: error.kind() }),
            }
        }
        Err(DriverError::Folder { path: folder, kind: std::io::ErrorKind::AlreadyExists })
    }

    /// Where it is.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// THE SETTINGS OF THE HOME CHANGED before the program starts on it, as a person changes them in the settings:
    /// `change` reads the settings as they open and says the change. Where they do not open clean, nothing is written:
    /// what the program says of them (a broken file put aside, released settings carried over) is the program's to
    /// say, at its start.
    ///
    /// # Errors
    /// [`DriverError::Settings`] when the store refuses the change.
    pub fn change_settings(
        &self,
        change: impl FnOnce(&qymcad_settings::Settings) -> qymcad_settings::SettingsChange,
    ) -> Result<SettingsWritten, DriverError> {
        let opened = qymcad_settings::SettingsStore::open(qymcad_home::Home::under(self.path.clone()));
        if !opened.notes.is_empty() {
            return Ok(SettingsWritten::LeftAsOpened);
        }
        let mut store = opened.store;
        let asked = change(store.settings());
        store.apply(asked).map_err(|refused| DriverError::Settings { refused })?;
        Ok(SettingsWritten::Changed)
    }

    /// A file of the check beside the program's own files: a saved document, a picture.
    #[must_use]
    pub fn file(&self, name: &str) -> PathBuf {
        self.path.join("check").join(name)
    }
}

impl Drop for CheckHome {
    fn drop(&mut self) {
        // A folder a check could not remove is left for the next clean of the build folder; nothing else reads it.
        let _gone = std::fs::remove_dir_all(&self.path);
    }
}

/// What became of a change asked of the settings of a home ([`CheckHome::change_settings`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsWritten {
    /// The change is written.
    Changed,
    /// The settings did not open clean and are left as they opened, for the program to say so.
    LeftAsOpened,
}

/// Whether the program has run on the home before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Greeting {
    /// No run of the program on the home before: the first start (its settings set beforehand where
    /// [`KernelWorkers::Few`] asks it).
    FirstRun,
    /// The program started and ended on the home once before the check's run.
    RunBefore,
}

/// THE MACHINE A CHECK STARTS THE PROGRAM ON.
#[derive(Debug)]
pub struct Machine {
    /// The size of the window, points.
    pub screen: ScreenSize,
    /// The language tag the system speaks (`en`, `ru-RU`).
    pub locale: String,
    /// The home folder.
    pub home: CheckHome,
    /// Whether the program has run there before.
    pub greeting: Greeting,
    /// The graphics adapters the system offers.
    pub graphics: MachineGraphics,
    /// What copy of the program runs there.
    pub copy: ThisCopy,
    /// Whether the window opens under the splash of the start.
    pub splash: StartSplash,
    /// How many workers the program's kernel runs.
    pub kernel: KernelWorkers,
    /// How many pixels a point of the window is drawn with.
    pub density: WindowDensity,
}

/// HOW MANY WORKERS THE KERNEL OF A PROGRAM UNDER A CHECK RUNS. A check runs beside others, one a core (the gate runs
/// as many side by side as the machine has cores); at the factory setting, every core but one, 16 programs run 15
/// workers each, a rebuild takes several times as long as alone, and a step waits past the bound of the driver only
/// when the checks run together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KernelWorkers {
    /// Two, set in the home's settings as a person sets them before the program starts: the parallel paths of the
    /// kernel run in every check. The tier of time, whose checks run one by one and measure the program as the
    /// person's machine runs it, keeps the factory setting.
    Few,
    /// The factory setting, the home left as it is: a check of the settings as they come, of a first start.
    AsFactory,
}

impl Machine {
    /// The ordinary machine of a check: the window of the checks, English, a first start on `home`.
    #[must_use]
    pub fn of(home: CheckHome) -> Machine {
        Machine {
            screen: SCREEN,
            locale: "en".to_owned(),
            home,
            greeting: Greeting::FirstRun,
            graphics: MachineGraphics::NotAsked,
            copy: ThisCopy::unreleased(),
            splash: StartSplash::PassedOver,
            kernel: KernelWorkers::Few,
            density: WindowDensity::Plain,
        }
    }
}

/// HOW MUCH A RUN CHECKS: a check declares its tier, the run reads its own once from `QYMCAD_TIER` (`fast` when
/// unset or unknown), and a check above the run's tier is passed over.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier {
    /// Every change: the chain of real use, the contracts on their first fixture.
    Fast,
    /// Every merge: every fixture of every contract, the generated chains.
    Full,
    /// The day before a release: the long generated chains.
    Release,
    /// The measure of time: budgets of frames and of Apply.
    Time,
}

impl Tier {
    /// The tier of this run, from `QYMCAD_TIER`.
    #[must_use]
    pub fn of_run() -> Tier {
        match std::env::var("QYMCAD_TIER").ok().as_deref() {
            Some("full") => Tier::Full,
            Some("release") => Tier::Release,
            Some("time") => Tier::Time,
            Some(_) | None => Tier::Fast,
        }
    }

    /// Whether a run of this tier runs a check of tier `check`.
    #[must_use]
    pub fn covers(self, check: Tier) -> bool {
        check <= self
    }
}
