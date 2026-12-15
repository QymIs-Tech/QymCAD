//! FILES WHOSE BYTES ARE MADE ALREADY, written as an export is - the same job, folder of exports and words: one into
//! the file the person chose, or several into the folder the person chose. The one job owned here: bytes a workbench made
//! handed to the job of an export.

use std::path::PathBuf;

use qymcad_jobs::{JobKind, JobSpec, Presence, Stoppable};
use qymcad_phrase::{Arg, Phrase, key};

use crate::export::{ExportWork, FileOut, Written, WrittenWhat};
use crate::files::FileOutcome;
use crate::session::Session;

/// BYTES A WORKBENCH MADE, written into a file the person chose: a program of a machine, written by the same job,
/// into the same folder of exports and said in the same words as an export of bodies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BytesExportAsk {
    /// The bytes.
    pub bytes: Vec<u8>,
    /// The extension of the file, without its dot (`nc`): added to a name typed without it.
    pub extension: String,
    /// What they are, as the words say it ("G-code program").
    pub kind: qymcad_phrase::Key,
    /// The file.
    pub to: PathBuf,
}

/// FILES A WORKBENCH MADE, written into a folder the person chose (the programs of a setup), each over a file of its
/// name: whether the person agreed to that is the window's question, asked before.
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
    /// Starts the writing of bytes a workbench made, as an export: the same job, the same folder kept.
    pub(crate) fn export_file(&mut self, ask: BytesExportAsk) -> FileOutcome {
        let BytesExportAsk { bytes, extension, kind, to } = ask;
        let path = match crate::trouble::named_written(&to, &[extension.as_str()]) {
            Ok(path) => path,
            Err(trouble) => return self.refuse_file(&trouble),
        };
        let written = Written { path, count: 1, left_out: 0, what: WrittenWhat::File { kind } };
        let spec = JobSpec {
            kind: JobKind::Export,
            presence: Presence::Barrier,
            label: Phrase::new(key!("io-export-file")).with("kind", Arg::Phrase(Box::new(Phrase::new(kind)))),
            stoppable: Stoppable::No,
        };
        self.export_started(
            spec,
            ExportWork::Files { files: vec![FileOut { to: written.path.clone(), bytes }] },
            written,
        )
    }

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
