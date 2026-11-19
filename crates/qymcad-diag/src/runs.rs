//! Which runs of the program are alive, told by the lock each run holds on a file of its own.
//!
//! Every run keeps its journal in a file of its own, named after the run ([`crate::Journal::path_of`]), and beside it
//! a lock file of the same name (`<run id>.lock`) that the run locks before its journal is begun and holds until the
//! process ends. The system lets go of the lock when the process ends in any way - a clean end, a panic, a kill, a
//! fault inside a driver - so a lock that cannot be taken is a run that is going, and a lock that can be taken is a
//! run that is over. The lock alone tells, never the journal: a panic caught on a worker thread writes its line and
//! the window goes on, and a run that wrote its end still runs until its process is gone. Reported behaviour: with a
//! panic or an end in the journal read as a run over, a second window took the journal of a window still open away
//! and offered back its autosave. So a second window of the program neither reports the first as a run that stopped
//! without a word nor offers back the autosave the first is still writing, on every system the program runs on.
//!
//! The lock is a file of its own and not the journal: on Windows a locked range cannot be read through another
//! handle, and the journal of a run is read while the run goes (the problem report, the run before).

use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};

use qymcad_home::Home;
use serde::{Deserialize, Serialize};

use crate::journal::Journal;

/// The ending of a run's lock file, beside its journal.
const LOCK_ENDING: &str = ".lock";

/// The process of a run, named in the first line of its journal for a report to quote.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessMark {
    /// The process id.
    pub pid: u32,
}

impl ProcessMark {
    /// The mark of this process.
    #[must_use]
    pub fn of_this_process() -> ProcessMark {
        ProcessMark { pid: std::process::id() }
    }
}

/// Whether a run's lock is held, as another handle finds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RunHold {
    /// The lock could not be taken: a process holds it.
    Held,
    /// The lock was taken and let go at once, or there is no lock file, or the system does not lock files there.
    Free,
}

/// Whether a run of the program is still going.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunLife {
    /// Its lock is held: its process runs, whatever its journal says.
    Alive,
    /// Its process is gone, cleanly or not, or nothing tells that it runs.
    Over,
}

impl RunHold {
    /// The life of a run whose lock is found so: alive exactly while the lock is held.
    pub(crate) fn life(self) -> RunLife {
        match self {
            RunHold::Held => RunLife::Alive,
            RunHold::Free => RunLife::Over,
        }
    }
}

/// The lock a run holds for as long as its process runs. Dropped, or with the process gone, it is let go.
#[derive(Debug)]
pub(crate) struct RunLock {
    /// The locked file; the lock lives as long as this handle.
    _file: File,
}

impl RunLock {
    /// The lock file of the run named `run` in the folder of journals.
    pub(crate) fn file_in(folder: &Path, run: &str) -> PathBuf {
        folder.join(format!("{run}{LOCK_ENDING}"))
    }

    /// The lock file beside the journal at `journal`: the same name with the lock's ending.
    pub(crate) fn beside(journal: &Path) -> PathBuf {
        let stem = journal.file_stem().and_then(|n| n.to_str()).unwrap_or("");
        journal.with_file_name(format!("{stem}{LOCK_ENDING}"))
    }

    /// Make the lock file at `path` and hold it locked; none when the file cannot be made or the system does not lock
    /// files there, and the run is then taken as over by any other start. The file is made and locked by this run
    /// alone and removed only by a start that finds it free with a journal beside it: a start that removed a lock file
    /// it found free and alone would remove one made by a run not yet holding it, which would then lock a file no
    /// other start can find and be taken as over while it goes.
    pub(crate) fn take(path: &Path) -> Option<RunLock> {
        let file = File::create(path).ok()?;
        file.try_lock().ok()?;
        Some(RunLock { _file: file })
    }

    /// Whether the lock at `path` is held. The probe takes a shared lock, so two starts probing at once do not take
    /// each other's probe for a run going; it is let go when the probe's handle closes, before this returns.
    pub(crate) fn hold_of(path: &Path) -> RunHold {
        let Ok(file) = File::open(path) else { return RunHold::Free };
        match file.try_lock_shared() {
            Err(TryLockError::WouldBlock) => RunHold::Held,
            Ok(()) | Err(TryLockError::Error(_)) => RunHold::Free,
        }
    }
}

/// The journals of every run of one home, asked which runs are alive: what the program hands the session as the
/// source of which autosaves are another run's work in progress.
#[derive(Clone, Debug)]
pub struct RunJournals {
    /// The folder the journals of the runs are kept in.
    folder: PathBuf,
}

impl RunJournals {
    /// The journals of the runs of `home`.
    #[must_use]
    pub fn of(home: &Home) -> RunJournals {
        RunJournals { folder: Journal::folder_in(home) }
    }

    /// Whether the run named `run` (its id as its journal, its lock and its autosave folder are named) is alive. A
    /// name that is not a plain file name names no run, and a run whose lock nobody holds is over.
    #[must_use]
    pub fn life(&self, run: &str) -> RunLife {
        let plain = !run.is_empty() && !run.contains(['/', '\\']) && run != "." && run != "..";
        if !plain {
            return RunLife::Over;
        }
        RunLock::hold_of(&RunLock::file_in(&self.folder, run)).life()
    }
}
