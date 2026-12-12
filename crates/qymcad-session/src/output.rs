//! The one output type of every job the session starts: the job runner is generic over it, so the runner knows no
//! document, rebuild or file type, and the session matches every landing exhaustively.

use qymcad_rebuild::Rebuilt;

use crate::autosave::RecoveryOffer;
use crate::drawings::ShapeLanded;
use crate::export::Written;
use crate::filejobs::{LoadedFile, SavedFile};
use crate::import::ImportRead;
use crate::kinds::Classified;
use crate::library::{PartRead, SavedPart};
use crate::probe::TrialDone;
use crate::trouble::FileTrouble;

/// What a job of the session gives back.
#[derive(Debug)]
pub(crate) enum JobOut {
    /// The derived data of a revision.
    Rebuilt(Box<Rebuilt>),
    /// A bundle read and its document built.
    Loaded(Box<LoadedFile>),
    /// The document written to its file, or a template written.
    Saved(SavedFile),
    /// The head written to the run's autosave folder.
    Autosaved,
    /// The answer of a trial.
    Trial(Box<TrialDone>),
    /// The autosave folders left by other runs.
    Found(Vec<RecoveryOffer>),
    /// Autosave folders removed.
    Forgot,
    /// A file read for an import, waiting to land.
    Imported(Box<ImportRead>),
    /// A file written by an export, of bodies or of a sketch.
    Exported(Written),
    /// A part written into the library.
    PartSaved(SavedPart),
    /// A part of the library read, waiting to be put in.
    PartRead(Box<PartRead>),
    /// A file job refused, and why.
    Failed(FileFailed),
    /// The regions of each kind of surface a mesh body was found to hold.
    Classified(Classified),
    /// An exact shape an add-on keeps drawn for the view, or the kernel's refusal.
    Drawn(ShapeLanded),
    /// A value an add-on derives, or its refusal.
    Derived(crate::derived::DerivedLanded),
}

impl From<Rebuilt> for JobOut {
    fn from(rebuilt: Rebuilt) -> JobOut {
        JobOut::Rebuilt(Box::new(rebuilt))
    }
}

/// Which file job refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FileWhat {
    /// Opening a document.
    Open,
    /// Saving it, or a template.
    Save,
    /// Its autosave.
    Autosave,
    /// Reading a file to import.
    Import,
    /// Writing an export.
    Export,
    /// Saving a part to the library, or reading one to insert.
    Library,
}

/// A file job that refused.
#[derive(Debug)]
pub(crate) struct FileFailed {
    /// Which job.
    pub(crate) what: FileWhat,
    /// Why.
    pub(crate) refusal: FileTrouble,
}
