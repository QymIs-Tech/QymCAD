//! FILES WHOSE BYTES ARE MADE ALREADY, written as an export is - the same job, folder of exports and words - into one
//! folder. The one job owned here: bytes a workbench made handed to the job of an export.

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
        let written = Written { path: folder, count: files.len(), left_out: 0, what: WrittenWhat::Files };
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
