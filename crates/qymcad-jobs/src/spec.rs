//! What a job is before it runs: its kind, how it shows, its label, whether it may be stopped, and its id.

use qymcad_phrase::{Key, Phrase, key};

/// The kinds of work done off the window's thread. Every thread of the program that is not the window's runs one of
/// these, so the end of the program can wait for each of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum JobKind {
    /// Deriving the bodies and placements of a revision.
    Rebuild,
    /// Opening a project file.
    Load,
    /// Saving the project by the person's request.
    Save,
    /// Saving a copy for recovery.
    Autosave,
    /// Looking after the files the program keeps for itself: looking for the autosaves other runs left, removing one.
    Upkeep,
    /// Reading a file of another format.
    Import,
    /// Writing a file of another format.
    Export,
    /// Building the command in hand on copies before Enter.
    Trial,
    /// Recognising the faces of a mesh for the preview of a command.
    Recognise,
    /// Loading the exact shapes of imported solids into the kernel after an open.
    RaiseImports,
    /// Checking the placed bodies for interference.
    Interference,
    /// One question to the kernel that may take long.
    Question,
}

impl JobKind {
    /// Every kind, in the order of the enum: the one list checks and the catalogue walk over.
    pub const ALL: [JobKind; 12] = [
        JobKind::Rebuild,
        JobKind::Load,
        JobKind::Save,
        JobKind::Autosave,
        JobKind::Upkeep,
        JobKind::Import,
        JobKind::Export,
        JobKind::Trial,
        JobKind::Recognise,
        JobKind::RaiseImports,
        JobKind::Interference,
        JobKind::Question,
    ];

    /// The catalogue key of the kind's name.
    #[must_use]
    pub const fn key(self) -> Key {
        match self {
            JobKind::Rebuild => key!("job-kind-rebuild"),
            JobKind::Load => key!("job-kind-load"),
            JobKind::Save => key!("job-kind-save"),
            JobKind::Autosave => key!("job-kind-autosave"),
            JobKind::Upkeep => key!("job-kind-upkeep"),
            JobKind::Import => key!("job-kind-import"),
            JobKind::Export => key!("job-kind-export"),
            JobKind::Trial => key!("job-kind-trial"),
            JobKind::Recognise => key!("job-kind-recognise"),
            JobKind::RaiseImports => key!("job-kind-raise-imports"),
            JobKind::Interference => key!("job-kind-interference"),
            JobKind::Question => key!("job-kind-question"),
        }
    }

    /// Whether a job of the kind writes a file the person wants: the end of the program waits for it to its end, and
    /// gives up the others.
    #[must_use]
    pub const fn writes_a_file(self) -> bool {
        match self {
            JobKind::Save | JobKind::Autosave | JobKind::Export => true,
            JobKind::Rebuild
            | JobKind::Load
            | JobKind::Upkeep
            | JobKind::Import
            | JobKind::Trial
            | JobKind::Recognise
            | JobKind::RaiseImports
            | JobKind::Interference
            | JobKind::Question => false,
        }
    }

    /// The kind's name as a phrase, for a message about a job.
    #[must_use]
    pub fn name(self) -> Phrase {
        Phrase::new(self.key())
    }
}

/// How a running job shows in the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Presence {
    /// A modal card: the window takes no input while it runs (a load, an import, an export).
    Barrier,
    /// A card over the view with the panels dimmed and held, the view itself left to look about: a long rebuild (a
    /// thread in it, or half the timeline or more), as the released program showed one.
    Loud,
    /// A sign or a veil: the document stays editable (a rebuild, a save, a trial).
    Quiet,
    /// Nothing on screen: a rebuild with no node to build (bodies read from the file's blobs, a settling pass), which
    /// the released window did not say.
    Unseen,
}

/// Whether the person, or the end of the program, may stop the job.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stoppable {
    /// It listens to its stop between steps.
    Yes,
    /// It is all or nothing: a file write stopped halfway is a broken file.
    No,
}

/// What a job is started with.
#[derive(Clone, Debug, PartialEq)]
pub struct JobSpec {
    /// The kind.
    pub kind: JobKind,
    /// How it shows.
    pub presence: Presence,
    /// What the card or the sign says while it runs.
    pub label: Phrase,
    /// Whether it may be stopped.
    pub stoppable: Stoppable,
}

/// The id of a started job, unique within its runner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct JobId(u64);

impl JobId {
    /// The id after this one.
    pub(crate) const fn next(self) -> JobId {
        JobId(self.0 + 1)
    }

    /// The first id of a runner.
    pub(crate) const FIRST: JobId = JobId(1);
}
