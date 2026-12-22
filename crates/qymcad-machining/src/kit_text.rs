//! A MACHINE OR A CONTROLLER AS A TEXT BEING EDITED. The one job owned here: the file of a kind read by its kind's one
//! reader as it is typed, what is wrong in it and where, and a copy of it under a name of its own.

use std::sync::Arc;

use qymcad_doc::Refusal;
use qymcad_home::{ResourceId, ResourceKind};
use qymcad_notice::Notice;
use qymcad_phrase::{Phrase, Said, ShownWords, Tone, key};
use qymcad_post::{Controller, ControllerProblem, CopyAs, Machine, MachineProblem};
use qymcad_tool::{Code, ShelfDoor, ShelfItem, copied_id, copied_name};

use crate::kit::{KitRead, kit_with};

/// The kinds of files the window edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum KitKind {
    /// A controller.
    Controller,
    /// A machine.
    Machine,
}

impl KitKind {
    /// Both, in the order of the window.
    pub(crate) const ALL: [KitKind; 2] = [KitKind::Controller, KitKind::Machine];

    /// Its kind on the shelf.
    pub(crate) fn resource(self) -> ResourceKind {
        match self {
            KitKind::Controller => ResourceKind::Controller,
            KitKind::Machine => ResourceKind::Machine,
        }
    }

    /// The word the id of a copy is made of when the id copied makes none a list can hold.
    fn word(self) -> &'static str {
        match self {
            KitKind::Controller => "controller",
            KitKind::Machine => "machine",
        }
    }
}

/// A text that does not read.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TextFault {
    /// Why.
    pub(crate) notice: Notice,
    /// The line at fault, from 1, when the reader knows it.
    pub(crate) line: Option<usize>,
}

impl TextFault {
    /// The fault of the file of a controller.
    fn of_controller(problem: &ControllerProblem) -> TextFault {
        let line = if let ControllerProblem::NotRon { line, .. } = problem { Some(*line) } else { None };
        TextFault { notice: Notice::of(problem), line }
    }

    /// The fault of the file of a machine.
    fn of_machine(problem: &MachineProblem) -> TextFault {
        let line = if let MachineProblem::NotRon { line, .. } = problem { Some(*line) } else { None };
        TextFault { notice: Notice::of(problem), line }
    }
}

/// A file of the window read.
#[derive(Clone, Debug)]
pub(crate) enum KitFile {
    /// A controller.
    Controller(Arc<Controller>),
    /// A machine.
    Machine(Arc<Machine>),
}

impl KitFile {
    /// THE TEXT `text` READ as a file of `kind`, by the one reader of the kind.
    ///
    /// # Errors
    ///
    /// The first thing that does not read.
    pub(crate) fn read(kind: KitKind, text: &str) -> Result<KitFile, TextFault> {
        let bytes = text.as_bytes();
        match kind {
            KitKind::Controller => Controller::parse(bytes)
                .map(|read| KitFile::Controller(Arc::new(read)))
                .map_err(|problem| TextFault::of_controller(&problem)),
            KitKind::Machine => Machine::parse(bytes)
                .map(|read| KitFile::Machine(Arc::new(read)))
                .map_err(|problem| TextFault::of_machine(&problem)),
        }
    }

    /// The id the file holds.
    pub(crate) fn id(&self) -> &ResourceId {
        match self {
            KitFile::Controller(read) => read.id(),
            KitFile::Machine(read) => read.id(),
        }
    }

    /// What a program is written with by the file: a controller alone, a machine with the controller of the shelf it
    /// names.
    pub(crate) fn kit(&self, shelves: &dyn ShelfDoor) -> Result<KitRead, Refusal> {
        match self {
            KitFile::Controller(read) => Ok(KitRead { machine: None, controller: Arc::clone(read) }),
            KitFile::Machine(read) => kit_with(Arc::clone(read), shelves),
        }
    }
}

/// A copy of a file, to be written as the person's own.
pub(crate) struct KitCopy {
    /// Its id.
    pub(crate) id: ResourceId,
    /// Its text.
    pub(crate) text: String,
}

/// THE COPY OF THE FILE `item` of `kind`, standing as `text`, as the person's own file: the same letters, the comments
/// with them, under an id no file of the kind holds and the name "... (copy)". The id is one the list of "Set up"
/// takes.
///
/// # Errors
///
/// The text does not read, or no id is free.
pub(crate) fn copy_of(item: &ShelfItem, kind: KitKind, from: &CopyFrom<'_>) -> Result<KitCopy, Notice> {
    let items = from.shelves.items(kind.resource());
    let ids = || items.iter().map(|held| &held.id).chain(from.typed);
    let taken = |id: &str| ids().any(|held| held.as_str() == id);
    let listed = |id: &ResourceId| Code::new(id.as_str()).is_ok();
    let id = copied_id(item.id.as_str(), &taken)
        .filter(listed)
        .or_else(|| copied_id(kind.word(), &taken))
        .ok_or_else(|| Notice::of(&KitTextSaid::NoFreeId))?;
    let names: Vec<String> = items.iter().map(|held| from.words.name(&held.name)).collect();
    let name = copied_name(&from.words.name(&item.name), &names, from.words);
    let to = CopyAs { id: &id, name: &name };
    let text = match kind {
        KitKind::Controller => Controller::copied(from.text, to).map_err(|problem| Notice::of(&problem)),
        KitKind::Machine => Machine::copied(from.text, to).map_err(|problem| Notice::of(&problem)),
    }?;
    Ok(KitCopy { id, text })
}

/// What a copy is made from besides the file itself.
#[derive(Clone, Copy)]
pub(crate) struct CopyFrom<'a> {
    /// The text as it stands, edited or not.
    pub(crate) text: &'a str,
    /// The files of the kind something is typed into and not written: one broken outside the program is off the shelf,
    /// and its id is taken still.
    pub(crate) typed: &'a [ResourceId],
    /// The shelf: the ids and the names taken.
    pub(crate) shelves: &'a dyn ShelfDoor,
    /// The words the name is said in.
    pub(crate) words: &'a dyn ShownWords,
}

/// What the window says of a file beyond what its reader says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum KitTextSaid {
    /// No id is free for a copy.
    NoFreeId,
    /// The id in the text is not the id the file is known by.
    IdChanged {
        /// The id the file is known by.
        id: ResourceId,
    },
    /// The id is one the list of "Set up" does not take.
    IdNotListed,
    /// A record changed in the window is taken nowhere before it is written.
    WriteFirst,
    /// The library to write out has no file of its own on the shelf any more.
    LibraryGone,
}

impl Said for KitTextSaid {
    fn phrase(&self) -> Phrase {
        match self {
            KitTextSaid::NoFreeId => Phrase::new(key!("cam-kit-no-free-id")),
            KitTextSaid::IdChanged { id } => {
                Phrase::new(key!("cam-kit-id-changed")).with("id", qymcad_phrase::Arg::Text(id.as_str().to_owned()))
            }
            KitTextSaid::IdNotListed => Phrase::new(key!("cam-kit-id-not-listed")),
            KitTextSaid::WriteFirst => Phrase::new(key!("cam-lib-write-first")),
            KitTextSaid::LibraryGone => Phrase::new(key!("cam-lib-export-gone")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            KitTextSaid::NoFreeId | KitTextSaid::IdChanged { .. } | KitTextSaid::LibraryGone => Tone::Refusal,
            KitTextSaid::IdNotListed => Tone::Warning,
            KitTextSaid::WriteFirst => Tone::Info,
        }
    }
}
