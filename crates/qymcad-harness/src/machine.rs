//! THE MACHINE A CHECK RUNS THE PROGRAM ON: the size of its screen, the language its system speaks, the home folder
//! the program reads and writes, and whether the program has run there before. The home of a check lives under the
//! build's own folder of checks, never the system's temporary folder, and is removed when the check lets it go.
//!
//! [`Tier`] is how much a run checks, read once from `QYMCAD_TIER`.

use std::path::{Path, PathBuf};

use qymcad::harness::{MachineGraphics, ScreenSize, StartSplash, ThisCopy};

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

/// Whether the program has run on the home before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Greeting {
    /// Nothing in the home: the first start.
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
