//! What a failure of a person's files says: one record for every resource, settings and diagnostics failure, and the
//! one translation of an operating-system error into words.
//!
//! The system's own text of an error ("Permission denied (os error 13)") is in the machine's language and in English;
//! it never reaches the person. An error is said by its kind, with the path it concerns as the person's own text.

use std::io;
use std::path::{Path, PathBuf};

use qymcad_phrase::{Arg, Key, Phrase, Said, Tone, key};

/// Why a request about a person's files was not carried out: the words, how they weigh, and the file it concerns when
/// there is one.
///
/// The tone travels with the record because one type carries two causes: a request the person can change (a bad name,
/// a file that is not a resource) is a [`Tone::Refusal`]; a disk or system that failed under a sound request is a
/// [`Tone::Error`]. The constructors set it, so a place that shows the record never picks it.
#[derive(Clone, Debug, PartialEq)]
pub struct Refusal {
    /// What to tell the person.
    pub phrase: Phrase,
    /// The file or folder the refusal is about.
    pub path: Option<PathBuf>,
    /// How the words weigh: [`Tone::Refusal`] for what was asked, [`Tone::Error`] for what failed.
    pub tone: Tone,
}

impl Refusal {
    /// A refusal of what was asked, about no file in particular.
    #[must_use]
    pub fn new(phrase: Phrase) -> Refusal {
        Refusal { phrase, path: None, tone: Tone::Refusal }
    }

    /// A refusal of what was asked, about one file or folder.
    #[must_use]
    pub fn at(phrase: Phrase, path: &Path) -> Refusal {
        Refusal { phrase, path: Some(path.to_path_buf()), tone: Tone::Refusal }
    }

    /// A failure the person did not cause (a disk, the system), about no file in particular.
    #[must_use]
    pub fn failed(phrase: Phrase) -> Refusal {
        Refusal { phrase, path: None, tone: Tone::Error }
    }

    /// A failure the person did not cause (a disk, the system), about one file or folder.
    #[must_use]
    pub fn failed_at(phrase: Phrase, path: &Path) -> Refusal {
        Refusal { phrase, path: Some(path.to_path_buf()), tone: Tone::Error }
    }

    /// A file or folder that could not be read, with the system's reason said by its kind.
    #[must_use]
    pub fn read_failed(path: &Path, error: &io::Error) -> Refusal {
        Refusal::failed_at(
            with_path(key!("home-read-failed"), path).with("cause", Arg::Phrase(Box::new(cause(error)))),
            path,
        )
    }

    /// A file or folder that could not be written.
    #[must_use]
    pub fn write_failed(path: &Path, error: &io::Error) -> Refusal {
        Refusal::failed_at(
            with_path(key!("home-write-failed"), path).with("cause", Arg::Phrase(Box::new(cause(error)))),
            path,
        )
    }

    /// A file or folder that could not be removed.
    #[must_use]
    pub fn remove_failed(path: &Path, error: &io::Error) -> Refusal {
        Refusal::failed_at(
            with_path(key!("home-remove-failed"), path).with("cause", Arg::Phrase(Box::new(cause(error)))),
            path,
        )
    }
}

/// A refusal is said as its phrase, with the tone its constructor gave it.
impl Said for Refusal {
    fn phrase(&self) -> Phrase {
        self.phrase.clone()
    }

    fn tone(&self) -> Tone {
        self.tone
    }
}

/// A phrase with the path as the person's own text under the placeholder `path`.
pub(crate) fn with_path(key: Key, path: &Path) -> Phrase {
    Phrase::new(key).with("path", Arg::path(path))
}

/// The reason of a system error, said by its kind. The kinds a person can act on have words of their own; every other
/// kind is "the system refused", since its own text would be in the machine's language.
fn cause(error: &io::Error) -> Phrase {
    let kind = error.kind();
    let said = if kind == io::ErrorKind::NotFound {
        key!("home-cause-not-found")
    } else if kind == io::ErrorKind::PermissionDenied {
        key!("home-cause-denied")
    } else if kind == io::ErrorKind::AlreadyExists {
        key!("home-cause-exists")
    } else if kind == io::ErrorKind::StorageFull {
        key!("home-cause-full")
    } else if kind == io::ErrorKind::ReadOnlyFilesystem {
        key!("home-cause-read-only")
    } else if kind == io::ErrorKind::InvalidData || kind == io::ErrorKind::UnexpectedEof {
        key!("home-cause-damaged")
    } else {
        key!("home-cause-other")
    };
    Phrase::new(said)
}
