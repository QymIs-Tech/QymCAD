//! Why a document file was refused, and where: [`LoadError`] and the place it names, [`FieldPath`].

use qymcad_phrase::{Arg, Phrase, Said, Tone, key};
use qymcad_value::LimitError;

use crate::{Fault, ValueKey};

/// Why a document file was not read. Nothing of the file is taken when it is refused: there is no partial document.
#[derive(Clone, Debug, PartialEq)]
pub enum LoadError {
    /// A number of the file is not finite (`NaN`, `inf`): the text reader takes both, every later computation would
    /// carry them.
    NotFinite {
        /// The first such number, in the order of the file.
        at: FieldPath,
    },
    /// A value stored as a plain number is outside the spec its field declares.
    OutOfRange {
        /// The value.
        at: FieldPath,
        /// How it is outside.
        error: LimitError,
    },
    /// The file, or a formula in it, nests deeper than the reader follows.
    TooDeep {
        /// Where the limit was passed.
        at: FieldPath,
        /// The limit passed.
        limit: usize,
    },
    /// The document the file holds breaks invariants of a document ([`crate::Document::audit`]).
    Broken {
        /// Every fault found.
        faults: Vec<Fault>,
    },
    /// The text is not a document file of this schema: damaged, from another program, or an old shape of the file.
    Syntax {
        /// What the text reader said, with the line and column it stopped at. Its own words, for a person who reads
        /// the file by hand; the phrase around it says what happened.
        message: String,
    },
}

/// A place in a document file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldPath {
    /// A field reached from the root of the file, step by step: the part of the document, the id of the record, the
    /// fields down to the number.
    Field(Vec<PathStep>),
    /// A stored value, by its key.
    Value(ValueKey),
    /// A place in the text, where the reader stopped.
    Text(TextSpot),
}

/// One step of a [`FieldPath::Field`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PathStep {
    /// A named field of a structure.
    Field(&'static str),
    /// The record stored under this id.
    Id(u64),
    /// The entry stored under this name.
    Name(String),
    /// The element at this place of a list, from 0.
    Item(usize),
    /// The entry at this place of a map whose key is neither an id nor a name, from 0.
    Entry(usize),
    /// The variant of a choice.
    Variant(&'static str),
}

/// A place in a text, both counted from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextSpot {
    /// The line.
    pub line: usize,
    /// The column, in characters.
    pub column: usize,
}

impl FieldPath {
    /// The place as the file writes it: `relations.#7.phase`; a place in the text as `line:column`.
    #[must_use]
    pub fn written(&self) -> String {
        match self {
            FieldPath::Field(steps) => steps.iter().map(PathStep::written).collect::<Vec<_>>().join("."),
            FieldPath::Value(key) => format!("{key:?}"),
            FieldPath::Text(spot) => format!("{}:{}", spot.line, spot.column),
        }
    }
}

impl PathStep {
    /// The step as the file writes it.
    #[must_use]
    pub fn written(&self) -> String {
        match self {
            PathStep::Field(name) | PathStep::Variant(name) => (*name).to_owned(),
            PathStep::Id(raw) => format!("#{raw}"),
            PathStep::Name(name) => name.clone(),
            PathStep::Item(place) | PathStep::Entry(place) => format!("[{place}]"),
        }
    }
}

impl Said for LoadError {
    fn phrase(&self) -> Phrase {
        match self {
            LoadError::NotFinite { at } => Phrase::new(key!("file-not-finite")).with("at", Arg::Text(at.written())),
            LoadError::OutOfRange { at, error } => Phrase::new(key!("file-value-out-of-range"))
                .with("at", Arg::Text(at.written()))
                .with("limit", Arg::Phrase(Box::new(error.phrase()))),
            LoadError::TooDeep { at, limit } => {
                Phrase::new(key!("file-too-deep")).with("at", Arg::Text(at.written())).with("limit", Arg::count(*limit))
            }
            LoadError::Broken { faults } => Phrase::new(key!("file-broken")).with("count", Arg::count(faults.len())),
            LoadError::Syntax { message } => {
                Phrase::new(key!("file-unreadable")).with("detail", Arg::Text(message.clone()))
            }
        }
    }

    fn tone(&self) -> Tone {
        match self {
            LoadError::NotFinite { .. }
            | LoadError::OutOfRange { .. }
            | LoadError::TooDeep { .. }
            | LoadError::Broken { .. }
            | LoadError::Syntax { .. } => Tone::Error,
        }
    }
}
