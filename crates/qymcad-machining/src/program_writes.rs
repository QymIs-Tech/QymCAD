//! WHAT A PRESS THAT WRITES PROGRAMS WRITES, AND WHY NOT: the files of the programs chosen that stand unwritten, and
//! the refusal that keeps a program whole - a file refused, a path over an old copy of its part or a path striking a
//! clamp or a part, each written only by the button that says so. The one job owned here: that judgement, read before
//! a folder is asked for; what stands in the window is [`crate::programs_window`]'s.

use std::collections::BTreeSet;

use qymcad_cam::{CamSection, ProgramOf};
use qymcad_doc::Refusal;
use qymcad_phrase::{Notice, Phrase, Tone, key};
use qymcad_tool::BenchFile;

use crate::derived::Seen;
use crate::kit::{KitAt, KitFrom};
use crate::marks::MachineRates;
use crate::output::OutputSaid;
use crate::program_records::operation_said;
use crate::programs::{FileMade, FileStands, ProgramsMade};
use crate::row_state::RowsRead;
use crate::section::told;

/// Whether a program is written over what a press alone refuses: only the button that says so writes it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Asked {
    /// It is refused, saying where it is asked for.
    #[default]
    Refused,
    /// It is written.
    Written,
}

/// What the person asked written anyway, each by its own button.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct WriteAsked {
    /// A program cut over an old copy of its part.
    pub(crate) old: Asked,
    /// A program whose paths strike a clamp or a part.
    pub(crate) clashes: Asked,
}

/// The programs a press writes, and what over.
pub(crate) struct Writes {
    /// The programs.
    pub(crate) programs: Vec<ProgramOf>,
    /// What is written anyway.
    pub(crate) asked: WriteAsked,
}

/// The files a press writes, and the names of those among them changed outside the program.
pub(crate) struct Unwritten {
    /// The files.
    pub(crate) files: Vec<BenchFile>,
    /// The names of those changed outside the program.
    pub(crate) changed: Vec<String>,
}

/// THE FILES OF THE PROGRAMS `writes` CHOOSES THAT A PRESS WRITES: every one made, but those that stand written in the
/// folder as `stands` says - in the order of every file of `made`; all of them while the folder is not read yet. Those
/// changed outside the program are named for the question.
pub(crate) fn unwritten(made: &ProgramsMade, stands: Option<&[FileStands]>, writes: &Writes) -> Unwritten {
    let mut out = Unwritten { files: Vec::new(), changed: Vec::new() };
    let mut place = 0;
    for program in made.programs.iter() {
        let chosen = writes.programs.contains(&program.of);
        for file in &program.files {
            let now = stands.and_then(|stands| stands.get(place)).copied();
            place += 1;
            if let Ok(bytes) = &file.made
                && chosen
                && now != Some(FileStands::Written)
            {
                if now == Some(FileStands::ChangedOutside) {
                    out.changed.push(bytes.file.stem.with_extension(&bytes.file.extension));
                }
                out.files.push((*bytes.file).clone());
            }
        }
    }
    out
}

/// What the write reads beside the programs made: the rows of the plan, the section and where its kit is read from.
pub(crate) struct WriteRead<'a> {
    /// The rows of the plan: what an operation's path says.
    pub(crate) rows: &'a RowsRead<'a>,
    /// The section.
    pub(crate) section: &'a CamSection,
    /// Where the machines of the setups are read from.
    pub(crate) from: KitFrom<'a>,
}

/// WHY THE PROGRAMS `writes` CHOOSES ARE NOT WRITTEN: the first file of them refused, or cutting an old copy not asked
/// for, naming its operation; then every operation of them whose path strikes a clamp or a part, named together, while
/// that is not asked for - and a word to wait while a path is still being checked, so nothing is written unchecked.
/// `None` when every one may be written.
pub(crate) fn write_refused(made: &ProgramsMade, read: &WriteRead<'_>, writes: &Writes) -> Option<Notice> {
    let files: Vec<&FileMade> = made
        .programs
        .iter()
        .filter(|program| writes.programs.contains(&program.of))
        .flat_map(|program| &program.files)
        .collect();
    if let Some(refused) = files.iter().find_map(|file| file_refused(file, read, writes)) {
        return Some(Notice::of(&refused));
    }
    match writes.asked.clashes {
        Asked::Written => None,
        Asked::Refused => clashes_refused(&files, read),
    }
}

/// Why the file `file` is not written: refused when made, or cutting an old copy not asked for.
fn file_refused(file: &FileMade, read: &WriteRead<'_>, writes: &Writes) -> Option<Refusal> {
    let section = read.section;
    if let Err(why) = &file.made {
        let operation = operation_said(section, file.operation);
        return Some(told(&OutputSaid::NotWritten { operation, why: why.clone() }));
    }
    let entry = section.operation_entry(file.operation)?;
    let old = read.rows.old_copy(entry).filter(|_| writes.asked.old == Asked::Refused)?;
    Some(told(&OutputSaid::OldCopy { why: old.phrase }))
}

/// THE OPERATIONS OF `files` WHOSE PATHS STRIKE a clamp or a part, named together with the words of the first; a word
/// to wait while one is still being checked; `None` when none strikes.
fn clashes_refused(files: &[&FileMade], read: &WriteRead<'_>) -> Option<Notice> {
    let section = read.section;
    let mut rates = MachineRates::default();
    let mut operations = Vec::new();
    let mut why: Option<Phrase> = None;
    // the check is of the whole path of an operation: one cut copy by copy is asked of once
    let mut asked = BTreeSet::new();
    for file in files.iter().filter(|file| asked.insert(file.operation)) {
        let Some(entry) = section.operation_entry(file.operation) else { continue };
        // a machine that does not read times no move: its paths are not checked, as their rows say
        let Some(flying) = rates.flying(section, KitAt { setup: entry.op.setup, from: read.from }) else { continue };
        match read.rows.clashed(entry, &flying) {
            Seen::Ready(Some(said)) => {
                operations.push(operation_said(section, file.operation));
                why.get_or_insert(said);
            }
            Seen::Ready(None) | Seen::Refused(_) => {}
            Seen::Waiting => {
                return Some(Notice { tone: Tone::Info, phrase: Phrase::new(key!("cam-write-clashes-checking")) });
            }
        }
    }
    let why = why?;
    Some(Notice::of(&told(&OutputSaid::Clashes { operations, why })))
}
