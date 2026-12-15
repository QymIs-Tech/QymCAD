//! Why a job of the files service did not do what it was asked: a file that does not read, a kernel that could not
//! exchange it, a format that does not go where it was asked, nothing to write, a document or library refusal. Every
//! cause comes with the words and the tone of the code that refused, and reaches the person as a notice of the board.

use std::path::{Path, PathBuf};

use qymcad_doc::Refusal;
use qymcad_home::Refusal as HomeRefusal;
use qymcad_io::{FileRefusal, FormatId};
use qymcad_kernel_port::{ExchangeError, KernelRefusal};
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

/// Why a file job refused.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum FileTrouble {
    /// The file or bundle did not read or write.
    File(FileFault),
    /// The kernel could not read or write an exact file.
    Exchange(ExchangeError),
    /// No format of the table has the extension of the file.
    Unknown {
        /// The file's name.
        file: String,
    },
    /// The format is read, but not into a document as an import: a project is opened, a library part inserted.
    NotLanded {
        /// The name of the format.
        format: &'static str,
    },
    /// The format is not written from what was asked: bodies into a drawing format, a sketch into a model format.
    NotWritten {
        /// The name of the format.
        format: &'static str,
    },
    /// The name typed lacked the extension of its format, and the file of the name with it is there already: the
    /// chooser asked about writing over the name typed, not about this file, so nothing is written over unasked.
    NamedTaken {
        /// The file of the name with its extension.
        path: PathBuf,
    },
    /// Nothing that the format holds is there to write: no format of that id, or a body the kernel gave no mesh of.
    NothingToWrite,
    /// Nothing of what was asked goes into the file, said as the released export said why.
    Nothing(NothingIn),
    /// The document refused: a subtree that cannot be copied, a part that cannot be put in.
    Document(Refusal),
    /// The library or the disk refused.
    Library(HomeRefusal),
    /// One of several files of an export did not write: those before it are written, those after it are not.
    OfSeveral {
        /// How many files were written before it.
        written: usize,
        /// How many files the export writes.
        count: usize,
        /// Why it did not write.
        why: HomeRefusal,
    },
    /// The kernel refused a question the file needed answered: a body tessellated again for a mesh file.
    Kernel(KernelRefusal),
}

/// A file or a bundle that did not read or write, and the words it is said in.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FileFault {
    /// Why.
    pub(crate) refusal: FileRefusal,
    /// The words.
    pub(crate) words: FileWords,
}

/// THE WORDS A FILE THAT DID NOT READ OR WRITE IS SAID IN: a file of another program in the words the released
/// program said for its format and the kind of fault (`io-stl-not-finite-line` with the line and the word,
/// `io-3mf-no-object` with the id, `io-stl-no-triangles`, ...), a bundle of the program's own in the crate's words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FileWords {
    /// A file of the format read ([`FileRefusal::released_read_words`]).
    Read(FormatId),
    /// A file of the format written ([`FileRefusal::released_write_words`]).
    Write(FormatId),
    /// A bundle of the program read or written.
    Bundle,
}

impl FileTrouble {
    /// A file of `format` that did not read.
    pub(crate) fn reading(format: FormatId) -> impl Fn(FileRefusal) -> FileTrouble {
        move |refusal| FileTrouble::File(FileFault { refusal, words: FileWords::Read(format) })
    }

    /// A file of `format` that was not written.
    pub(crate) fn writing(format: FormatId) -> impl Fn(FileRefusal) -> FileTrouble {
        move |refusal| FileTrouble::File(FileFault { refusal, words: FileWords::Write(format) })
    }

    /// A bundle of the program that did not read or write.
    pub(crate) fn bundle(refusal: FileRefusal) -> FileTrouble {
        FileTrouble::File(FileFault { refusal, words: FileWords::Bundle })
    }
}

/// WHY NOTHING GOES INTO A FILE, as the released export told the cases apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum NothingIn {
    /// No visible body.
    Bodies {
        /// The name of the format.
        format: &'static str,
    },
    /// Bodies are shown, but none with an exact shape an exact format takes.
    NoExact {
        /// The name of the format.
        format: &'static str,
    },
    /// The sketch has no curve.
    Sketch,
}

impl Said for FileTrouble {
    fn phrase(&self) -> Phrase {
        match self {
            FileTrouble::File(FileFault { refusal, words }) => match words {
                FileWords::Read(format) => refusal.released_read_words(*format),
                FileWords::Write(format) => refusal.released_write_words(*format),
                FileWords::Bundle => refusal.phrase(),
            },
            FileTrouble::Exchange(error) => error.phrase(),
            // the formats a file is brought in from named, as the released refusal of an import named them
            FileTrouble::Unknown { file } => {
                let names: Vec<&str> = qymcad_io::choosable(qymcad_io::Choose::Import(qymcad_io::Want::Anything))
                    .iter()
                    .map(|format| format.name)
                    .collect();
                Phrase::new(key!("import-unknown"))
                    .with("file", Arg::Text(file.clone()))
                    .with("formats", Arg::Text(names.join(", ")))
            }
            FileTrouble::NotLanded { format } => {
                Phrase::new(key!("session-file-not-imported")).with("format", Arg::Text((*format).to_owned()))
            }
            FileTrouble::NotWritten { format } => {
                Phrase::new(key!("session-file-not-exported")).with("format", Arg::Text((*format).to_owned()))
            }
            FileTrouble::NamedTaken { path } => {
                Phrase::new(key!("session-file-named-taken")).with("path", Arg::path(path))
            }
            FileTrouble::NothingToWrite => Phrase::new(key!("session-export-nothing")),
            FileTrouble::Nothing(nothing) => {
                let named = |words, format: &str| Phrase::new(words).with("format", Arg::Text(format.to_owned()));
                match nothing {
                    NothingIn::Bodies { format } => named(key!("io-mesh-no-bodies"), format),
                    NothingIn::NoExact { format } => named(key!("io-exact-no-brep"), format),
                    NothingIn::Sketch => Phrase::new(key!("io-export-empty-sketch")),
                }
            }
            FileTrouble::Document(refusal) => refusal.phrase(),
            FileTrouble::Library(refusal) => refusal.phrase(),
            FileTrouble::OfSeveral { written, count, why } => Phrase::new(key!("session-files-not-all"))
                .with("why", Arg::Phrase(Box::new(why.phrase())))
                .with("written", Arg::count(*written))
                .with("count", Arg::count(*count)),
            FileTrouble::Kernel(refusal) => refusal.phrase(),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            FileTrouble::File(fault) => fault.refusal.tone(),
            FileTrouble::Exchange(error) => error.tone(),
            FileTrouble::Unknown { .. }
            | FileTrouble::NotLanded { .. }
            | FileTrouble::NotWritten { .. }
            | FileTrouble::NamedTaken { .. }
            | FileTrouble::NothingToWrite
            | FileTrouble::Nothing(_) => Tone::Refusal,
            FileTrouble::Document(refusal) => refusal.tone(),
            FileTrouble::Library(refusal) => refusal.tone(),
            FileTrouble::OfSeveral { why, .. } => why.tone(),
            FileTrouble::Kernel(refusal) => refusal.tone(),
        }
    }
}

/// THE FILE A PERSON'S NAME FOR A FILE OF `format` IS WRITTEN UNDER ([`qymcad_io::named_for`]), or the refusal where
/// the name typed lacked the extension and the file of the name with it is there already: the chooser confirmed
/// writing over the name typed, not over that file.
pub(crate) fn named_file(path: &Path, format: FormatId) -> Result<PathBuf, FileTrouble> {
    named_written(path, format.format().extensions)
}

/// The file a person's name for a file of the extensions `extensions` is written under ([`qymcad_io::named_with`]),
/// refused as [`named_file`] refuses.
pub(crate) fn named_written(path: &Path, extensions: &[&str]) -> Result<PathBuf, FileTrouble> {
    let named = qymcad_io::named_with(path, extensions);
    if named != path && named.exists() { Err(FileTrouble::NamedTaken { path: named }) } else { Ok(named) }
}
