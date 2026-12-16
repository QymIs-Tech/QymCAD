//! THE TEXT OF A RESOURCE FILE OF THIS CRATE READ AS RON: held to its kind's largest size, text, and the shape of its
//! kind, a fault placed at its line and column, with what is wrong there. The one job owned here: the reading every
//! resource of the crate - a controller, a machine - starts with, each kind turning the fault into its own problem.

use qymcad_phrase::{Arg, Phrase, key};
use serde::de::DeserializeOwned;

/// Why the bytes of a file are no RON of the shape asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FileFault {
    /// Larger than the largest file of the kind.
    TooBig {
        /// The largest file of the kind, in bytes.
        limit: u64,
    },
    /// Not text.
    NotText,
    /// Not RON of the shape asked: a field misspelt, a value of the wrong kind, a field missing.
    NotRon {
        /// The line of the fault, from 1.
        line: usize,
        /// The column of the fault, from 1.
        column: usize,
        /// What is wrong there.
        wrong: RonWrong,
    },
}

/// WHAT IS WRONG IN A FILE THAT IS NO RON OF ITS KIND, at the place of the fault.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RonWrong {
    /// A word of no such thing there: a field or a value misspelt.
    Unknown {
        /// The word.
        word: String,
        /// The words the place takes.
        known: &'static [&'static str],
    },
    /// A field left out of the record that ends there.
    Missing {
        /// The field.
        field: &'static str,
    },
    /// A field given twice.
    Twice {
        /// The field.
        field: &'static str,
    },
    /// Anything else: a bracket, a comma or a quote missing, a value of another kind.
    Spelling,
}

impl RonWrong {
    /// What `code` says is wrong.
    fn of(code: ron::Error) -> RonWrong {
        if let ron::Error::NoSuchStructField { expected, found, .. }
        | ron::Error::NoSuchEnumVariant { expected, found, .. } = code
        {
            RonWrong::Unknown { word: found, known: expected }
        } else if let ron::Error::MissingStructField { field, .. } = code {
            RonWrong::Missing { field }
        } else if let ron::Error::DuplicateStructField { field, .. } = code {
            RonWrong::Twice { field }
        } else {
            RonWrong::Spelling
        }
    }

    /// What is wrong, as words that stand inside the words of a problem.
    pub(crate) fn said(&self) -> Arg {
        let phrase = match self {
            RonWrong::Unknown { word, known } => {
                let known = known.iter().map(|word| Arg::Text((*word).to_owned())).collect();
                Phrase::new(key!("post-file-unknown-word"))
                    .with("word", Arg::Text(word.clone()))
                    .with("known", Arg::List(known))
            }
            RonWrong::Missing { field } => {
                Phrase::new(key!("post-file-missing-field")).with("field", Arg::Text((*field).to_owned()))
            }
            RonWrong::Twice { field } => {
                Phrase::new(key!("post-file-field-twice")).with("field", Arg::Text((*field).to_owned()))
            }
            RonWrong::Spelling => Phrase::new(key!("post-file-spelling")),
        };
        Arg::Phrase(Box::new(phrase))
    }
}

/// THE FILE `bytes` READ AS RON of the shape `T`, held to `limit` bytes; an optional value may be written bare, without
/// `Some(..)`.
pub(crate) fn ron_file<T: DeserializeOwned>(bytes: &[u8], limit: u64) -> Result<T, FileFault> {
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > limit {
        return Err(FileFault::TooBig { limit });
    }
    let text = std::str::from_utf8(bytes).map_err(|_| FileFault::NotText)?;
    let options = ron::Options::default().with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
    options.from_str(text).map_err(|error| FileFault::NotRon {
        line: error.span.start.line,
        column: error.span.start.col,
        wrong: RonWrong::of(error.code),
    })
}
