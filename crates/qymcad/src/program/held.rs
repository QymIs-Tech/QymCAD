//! WHAT IS DONE ONLY AFTER A YES: the files a workbench made written into a folder that holds files of their names
//! already - the chooser of a folder asks nothing about the files in it - and a file of the person's own deleted from
//! their folder. Each is held while its question is open; yes does it, no lets it go. The one job owned here: whether
//! the question is put, and what its answer does.

use std::path::PathBuf;

use qymcad_phrase::DisplayName;
use qymcad_session::{FileRequest, FilesExportAsk, NamedBytes};
use qymcad_shell::{DialogId, ShellRequest};
use qymcad_tool::{BenchFile, Replace, ShelfAsk, ShelfDoor as _, ShelfRef, WriteInto};

use super::Program;
use super::route::ChosenFor;
use crate::ask::HeldAnswer;
use crate::doors::shelves::ShelfDo;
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
    /// Why the question is put.
    pub(crate) why: ReplaceWhy,
}

/// Why files are held for the answer before they are written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ReplaceWhy {
    /// Files of their names are in the folder already.
    There {
        /// How many.
        count: usize,
    },
    /// Files of their names hold bytes the program did not write there last: changed outside it, or another's.
    Changed {
        /// Their names in the folder.
        names: Vec<String>,
    },
}

/// The files a workbench made as the files door writes them into `folder`, each under the name it is offered under.
pub(crate) fn files_into(files: Vec<BenchFile>, folder: PathBuf) -> FilesExportAsk {
    let files = files
        .into_iter()
        .map(|file| NamedBytes { name: file.stem.with_extension(&file.extension), bytes: file.bytes })
        .collect();
    FilesExportAsk { files, folder }
}

/// THE FILES OF `into` WRITTEN AS ITS `replace` SAYS: at once where the workbench showed each as its own of before,
/// else held for the question while files of their names are in the folder - naming those changed outside the program.
pub(crate) fn written_into(program: &mut Program, into: WriteInto) {
    let WriteInto { files, folder, replace } = into;
    let ask = files_into(files, folder);
    let why = match replace {
        Replace::Shown => None,
        Replace::Changed { names } => Some(ReplaceWhy::Changed { names }),
        Replace::Asked => {
            let count = ask.files.iter().filter(|file| ask.folder.join(&file.name).exists()).count();
            (count > 0).then_some(ReplaceWhy::There { count })
        }
    };
    match why {
        None => program.file(FileRequest::ExportFiles(ask)),
        Some(why) => question(program, Held::Replace(Replacing { ask, why })),
    }
}

/// THE CHANGE `ask` OF THE PERSON'S FOLDER: a file written at once, a file chosen to bring in, a file deleted after
/// the question.
pub(crate) fn shelf_asked(program: &mut Program, ask: ShelfAsk) {
    let file = match ask {
        ShelfAsk::Save(file) => return program.change_shelf(ShelfDo::Save(file)),
        ShelfAsk::Import(kind) => return program.choose(&ChosenFor::ShelfImport(kind)),
        ShelfAsk::Remove(file) => file,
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

/// The answer: yes does what is held, no lets it go, keeping the files changed outside the program writes the rest.
/// The question closes either way.
pub(crate) fn answered(program: &mut Program, answer: HeldAnswer) {
    program.hand.shell_asks.push(ShellRequest::Close(DialogId::new(HELD)));
    let Some(held) = program.hand.held.take() else { return };
    match held {
        Held::Replace(files) => {
            let ask = match answer {
                HeldAnswer::Yes => files.ask,
                HeldAnswer::KeepChanged => kept_changed(files),
                HeldAnswer::No => return,
            };
            if !ask.files.is_empty() {
                program.file(FileRequest::ExportFiles(ask));
            }
        }
        Held::Remove(gone) => match answer {
            HeldAnswer::Yes => program.change_shelf(ShelfDo::Remove(gone.file)),
            HeldAnswer::KeepChanged | HeldAnswer::No => {}
        },
    }
}

/// The files of `files` but those its question named changed outside the program.
fn kept_changed(files: Replacing) -> FilesExportAsk {
    let Replacing { mut ask, why } = files;
    if let ReplaceWhy::Changed { names } = why {
        ask.files.retain(|file| !names.contains(&file.name));
    }
    ask
}
