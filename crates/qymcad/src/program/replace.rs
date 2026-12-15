//! THE FILES A WORKBENCH MADE, WRITTEN INTO THE FOLDER CHOSEN: the chooser of a folder asks nothing about the files in
//! it, so where files of these names are there already the person is asked once for all of them. Yes writes every
//! file, no writes none. The one job owned here: whether the question is put, and what its answer does.

use std::path::PathBuf;

use qymcad_session::{FileRequest, FilesExportAsk, NamedBytes};
use qymcad_shell::{DialogId, ShellRequest};
use qymcad_tool::BenchFile;

use super::Program;
use crate::ask::YesNo;
use crate::panels::dialogs::REPLACE_FILES;

/// The files held for the answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Replacing {
    /// What is written on yes.
    pub(crate) ask: FilesExportAsk,
    /// How many of the files are in the folder already.
    pub(crate) there: usize,
}

/// `files` WRITTEN INTO `folder`, or held for the question while files of their names are in it.
pub(crate) fn written_into(program: &mut Program, files: Vec<BenchFile>, folder: PathBuf) {
    let files = files
        .into_iter()
        .map(|file| NamedBytes { name: file.stem.with_extension(&file.extension), bytes: file.bytes })
        .collect();
    let ask = FilesExportAsk { files, folder };
    let there = ask.files.iter().filter(|file| ask.folder.join(&file.name).exists()).count();
    if there == 0 {
        program.file(FileRequest::ExportFiles(ask));
        return;
    }
    program.hand.replacing = Some(Replacing { ask, there });
    program.hand.shell_asks.push(ShellRequest::Open(DialogId::new(REPLACE_FILES)));
}

/// The answer: yes writes the files held, no lets them go. The question closes either way.
pub(crate) fn answered(program: &mut Program, answer: YesNo) {
    program.hand.shell_asks.push(ShellRequest::Close(DialogId::new(REPLACE_FILES)));
    let Some(held) = program.hand.replacing.take() else { return };
    match answer {
        YesNo::Yes => program.file(FileRequest::ExportFiles(held.ask)),
        YesNo::No => {}
    }
}
