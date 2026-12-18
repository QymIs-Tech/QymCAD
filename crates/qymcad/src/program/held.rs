//! WHAT IS DONE ONLY AFTER A YES: the files a workbench made written into a folder that holds files of their names
//! already - the chooser of a folder asks nothing about the files in it - and a file of the person's own deleted from
//! their folder. Each is held while its question is open; yes does it, no lets it go. The one job owned here: whether
//! the question is put, and what its answer does.

use std::path::PathBuf;

use qymcad_phrase::DisplayName;
use qymcad_session::{FileRequest, FilesExportAsk, NamedBytes};
use qymcad_shell::{DialogId, ShellRequest};
use qymcad_tool::{BenchFile, ShelfAsk, ShelfDoor as _, ShelfRef};

use super::Program;
use crate::ask::YesNo;
use crate::panels::dialogs::HELD;

/// What is held for a yes.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Held {
    /// Files written over files of their names.
    Replace(Replacing),
    /// A file of the person's own deleted.
    Remove(Removing),
}

/// The file to delete.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Removing {
    /// The file.
    pub(crate) file: ShelfRef,
    /// The name the person knows it by.
    pub(crate) name: DisplayName,
}

/// The files held for the answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Replacing {
    /// What is written on yes.
    pub(crate) ask: FilesExportAsk,
    /// How many of the files are in the folder already.
    pub(crate) there: usize,
}

/// The files a workbench made as the files door writes them into `folder`, each under the name it is offered under.
pub(crate) fn files_into(files: Vec<BenchFile>, folder: PathBuf) -> FilesExportAsk {
    let files = files
        .into_iter()
        .map(|file| NamedBytes { name: file.stem.with_extension(&file.extension), bytes: file.bytes })
        .collect();
    FilesExportAsk { files, folder }
}

/// `files` WRITTEN INTO `folder`, or held for the question while files of their names are in it.
pub(crate) fn written_into(program: &mut Program, files: Vec<BenchFile>, folder: PathBuf) {
    let ask = files_into(files, folder);
    let there = ask.files.iter().filter(|file| ask.folder.join(&file.name).exists()).count();
    if there == 0 {
        program.file(FileRequest::ExportFiles(ask));
        return;
    }
    question(program, Held::Replace(Replacing { ask, there }));
}

/// THE CHANGE `ask` OF THE PERSON'S FOLDER: a file written at once, a file deleted after the question.
pub(crate) fn shelf_asked(program: &mut Program, ask: ShelfAsk) {
    let ShelfAsk::Remove(file) = ask else {
        program.change_shelf(ask);
        return;
    };
    let shelved = program.world.shelves.items(file.kind).iter().find(|item| item.id == file.id);
    let name = shelved.map_or_else(|| DisplayName::Given(file.id.as_str().to_owned()), |item| item.name.clone());
    question(program, Held::Remove(Removing { file, name }));
}

/// The question about `held` put.
fn question(program: &mut Program, held: Held) {
    program.hand.held = Some(held);
    program.hand.shell_asks.push(ShellRequest::Open(DialogId::new(HELD)));
}

/// The answer: yes does what is held, no lets it go. The question closes either way.
pub(crate) fn answered(program: &mut Program, answer: YesNo) {
    program.hand.shell_asks.push(ShellRequest::Close(DialogId::new(HELD)));
    let Some(held) = program.hand.held.take() else { return };
    match (answer, held) {
        (YesNo::Yes, Held::Replace(files)) => program.file(FileRequest::ExportFiles(files.ask)),
        (YesNo::Yes, Held::Remove(gone)) => program.change_shelf(ShelfAsk::Remove(gone.file)),
        (YesNo::No, _) => {}
    }
}
