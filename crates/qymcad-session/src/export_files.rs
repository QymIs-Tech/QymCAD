//! FILES WHOSE BYTES ARE MADE ALREADY, written as an export is - the same job, folder of exports and words - into one
//! folder, and noted in the ledger of that folder. The one job owned here: bytes a workbench made handed to the job of
//! an export.

use std::path::PathBuf;

use qymcad_jobs::{JobKind, JobSpec, Presence, Stoppable};
use qymcad_phrase::{Arg, Phrase, key};

use crate::export::{ExportWork, FileOut, Written, WrittenWhat};
use crate::files::FileOutcome;
use crate::session::Session;

/// FILES A WORKBENCH MADE, written into a folder (the programs of a machining), each over a file of its name: whether
/// the person agreed to that is asked before.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilesExportAsk {
    /// The files, in the order they are written.
    pub files: Vec<NamedBytes>,
    /// The folder.
    pub folder: PathBuf,
}

/// A file of an export into a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedBytes {
    /// Its name in the folder, with its extension.
    pub name: String,
    /// Its bytes.
    pub bytes: Vec<u8>,
}

impl Session {
    /// SEVERAL FILES MADE ALREADY written into one folder, by one job.
    pub(crate) fn export_files(&mut self, ask: FilesExportAsk) -> FileOutcome {
        let FilesExportAsk { files, folder } = ask;
        let written =
            Written { path: folder, count: files.len(), left_out: 0, what: WrittenWhat::Files, ledger: Ledger::Kept };
        let spec = JobSpec {
            kind: JobKind::Export,
            presence: Presence::Barrier,
            label: Phrase::new(key!("io-export-files")).with("count", Arg::count(files.len())),
            stoppable: Stoppable::No,
        };
        let files =
            files.into_iter().map(|file| FileOut { to: written.path.join(file.name), bytes: file.bytes }).collect();
        self.export_started(spec, ExportWork::Files { files }, written)
    }
}

/// Whether the ledger of the folder of an export took the files written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ledger {
    /// It did, or none was asked for.
    Kept,
    /// It did not write: the files stand, and a later write asks about them as changed outside the program.
    Unwritten,
}

/// Whether the files of an export are noted in the ledger of their folder.
#[derive(Clone, Copy)]
pub(crate) enum Noting {
    /// Files a workbench made into a folder of its own: they are.
    Noted,
    /// A file the person named: it is not.
    NotAsked,
}

/// `files` NOTED IN THE LEDGER OF THEIR FOLDER, read first so the files written there before stay noted. A ledger that
/// does not write leaves them unnoted - the safe side: the next write asks before it replaces them - and is said.
pub(crate) fn noted_in_ledgers(files: &[FileOut]) -> Ledger {
    let Some(folder) = files.first().and_then(|file| file.to.parent()) else { return Ledger::Kept };
    let mut ledger = qymcad_home::WrittenLedger::read(folder);
    for file in files.iter().filter(|file| file.to.parent() == Some(folder)) {
        if let Some(name) = file.to.file_name().and_then(|name| name.to_str()) {
            ledger.noted(name, &file.bytes);
        }
    }
    // the files are written whether or not the ledger is: an unnoted file is asked about, never lost
    match ledger.write(folder) {
        Ok(()) => Ledger::Kept,
        Err(_unwritten) => Ledger::Unwritten,
    }
}
