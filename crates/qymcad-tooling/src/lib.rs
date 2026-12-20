//! THE LIBRARIES OF CUTTERS AND OF MATERIALS A MACHINING READS: a library of cutters and a library of materials, each a
//! RON file of records keyed within it, read at the boundary and checked record by record by the one law of
//! `qymcad-toolpath` ([`ToolRecord::refused`], [`MaterialRecord::problem`]), changed record by record and written back;
//! the built-in ones baked in. The one job owned here: the shape of a library file, its parse, its check, its changes
//! and its text, and the built-in libraries.
//!
//! - [`Library`], [`LibraryEntry`], [`Shelvable`]: a library of records of one kind.
//! - [`ToolLibrary`], [`built_in_tool_libraries`]: the cutters.
//! - [`MaterialLibrary`], [`built_in_material_libraries`]: the materials.
//! - [`LibraryProblem`]: why a file is no library, said.
//! - [`described`] and the `shown` names of a library and its records: the names a person reads.

mod library;
mod names;

pub use library::{Library, LibraryEntry, LibraryFile, Shelvable, of_ron, row_ron, to_ron};
pub use names::{described, made_of, shown_material, shown_or_key, shown_tool};

use include_dir::{Dir, include_dir};
use qymcad_home::{BuiltIn, ResourceKind, RonFault, RonPlaced, RonWrong};
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};
use qymcad_toolpath::{Holder, InputRefusal, MaterialProblem, MaterialRecord, ToolRecord};

/// The built-in libraries of cutters, embedded at build time. Read only.
static BUILT_IN_TOOLS: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/libraries/tools");

/// The built-in libraries of holders, embedded at build time. Read only.
static BUILT_IN_HOLDERS: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/libraries/holders");

/// The built-in libraries of materials, embedded at build time. Read only.
static BUILT_IN_MATERIALS: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/libraries/materials");

/// A library of cutters.
pub type ToolLibrary = Library<ToolRecord>;

/// A library of holders.
pub type HolderLibrary = Library<Holder>;

/// A library of materials.
pub type MaterialLibrary = Library<MaterialRecord>;

/// The built-in libraries of cutters as the resource engine takes them.
#[must_use]
pub fn built_in_tool_libraries() -> Vec<BuiltIn> {
    BuiltIn::all_in(&BUILT_IN_TOOLS, ResourceKind::ToolLibrary)
}

/// The built-in libraries of holders as the resource engine takes them.
#[must_use]
pub fn built_in_holder_libraries() -> Vec<BuiltIn> {
    BuiltIn::all_in(&BUILT_IN_HOLDERS, ResourceKind::HolderLibrary)
}

/// The built-in libraries of materials as the resource engine takes them.
#[must_use]
pub fn built_in_material_libraries() -> Vec<BuiltIn> {
    BuiltIn::all_in(&BUILT_IN_MATERIALS, ResourceKind::MaterialLibrary)
}

/// Why a file is no library.
#[derive(Clone, Debug, PartialEq)]
pub enum LibraryProblem {
    /// A folder was given where a library is one file.
    NotAFile,
    /// The file is larger than any library.
    TooBig {
        /// The largest library file read, bytes.
        limit: u64,
    },
    /// The file is not text.
    NotText,
    /// The text is not a library in RON.
    NotRon {
        /// The line of the fault, from 1.
        line: usize,
        /// The column of the fault, from 1.
        column: usize,
        /// What is wrong there.
        wrong: RonWrong,
    },
    /// The file is of a newer format than this build reads.
    Newer {
        /// The format of the file.
        format: u32,
    },
    /// The id is empty, holds a control character, or has spaces at its ends.
    BadId,
    /// A key of a record is no key: lower-case letters, digits and dashes, up to 64.
    BadKey {
        /// The key as written.
        key: String,
    },
    /// Two records of the library have one key.
    KeyTwice {
        /// The key.
        key: String,
    },
    /// The sizes of a cutter are no cutter.
    Cutter {
        /// The key of the cutter.
        key: String,
        /// Why.
        refusal: InputRefusal,
    },
    /// A material does not read.
    Material {
        /// The key of the material.
        key: String,
        /// Why.
        problem: MaterialProblem,
    },
    /// A record of another kind (a template of operations) is refused by its own law.
    Record {
        /// The key of the record.
        key: String,
        /// Why, in the words of its law.
        why: Phrase,
    },
    /// The library could not be written as text.
    NotWritten,
}

impl From<RonFault> for LibraryProblem {
    fn from(fault: RonFault) -> LibraryProblem {
        match fault {
            RonFault::TooBig { limit } => LibraryProblem::TooBig { limit },
            RonFault::NotText => LibraryProblem::NotText,
            RonFault::NotRon(RonPlaced { line, column, wrong }) => LibraryProblem::NotRon { line, column, wrong },
        }
    }
}

impl Said for LibraryProblem {
    fn phrase(&self) -> Phrase {
        match self {
            LibraryProblem::NotAFile => Phrase::new(key!("tooling-not-a-file")),
            LibraryProblem::TooBig { limit } => Phrase::new(key!("tooling-too-big")).with("limit", Arg::count(*limit)),
            LibraryProblem::NotText => Phrase::new(key!("tooling-not-text")),
            LibraryProblem::NotRon { line, column, wrong } => Phrase::new(key!("tooling-not-ron"))
                .with("line", Arg::count(*line))
                .with("column", Arg::count(*column))
                .with("wrong", wrong.said()),
            LibraryProblem::Newer { format } => Phrase::new(key!("tooling-newer")).with("format", Arg::count(*format)),
            LibraryProblem::BadId => Phrase::new(key!("tooling-bad-id")),
            LibraryProblem::BadKey { key } => Phrase::new(key!("tooling-bad-key")).with("key", Arg::Text(key.clone())),
            LibraryProblem::KeyTwice { key } => {
                Phrase::new(key!("tooling-key-twice")).with("key", Arg::Text(key.clone()))
            }
            LibraryProblem::Cutter { key, refusal } => Phrase::new(key!("tooling-cutter-refused"))
                .with("key", Arg::Text(key.clone()))
                .with("why", Arg::Phrase(Box::new(refusal.phrase()))),
            LibraryProblem::Material { key, problem } => Phrase::new(key!("tooling-material-unread"))
                .with("key", Arg::Text(key.clone()))
                .with("why", Arg::Phrase(Box::new(problem.phrase()))),
            LibraryProblem::Record { key, why } => Phrase::new(key!("tooling-record-refused"))
                .with("key", Arg::Text(key.clone()))
                .with("why", Arg::Phrase(Box::new(why.clone()))),
            LibraryProblem::NotWritten => Phrase::new(key!("tooling-not-written")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            LibraryProblem::NotAFile
            | LibraryProblem::TooBig { .. }
            | LibraryProblem::NotText
            | LibraryProblem::NotRon { .. }
            | LibraryProblem::Newer { .. }
            | LibraryProblem::BadId
            | LibraryProblem::BadKey { .. }
            | LibraryProblem::KeyTwice { .. }
            | LibraryProblem::Cutter { .. }
            | LibraryProblem::Material { .. }
            | LibraryProblem::Record { .. }
            | LibraryProblem::NotWritten => Tone::Error,
        }
    }
}
