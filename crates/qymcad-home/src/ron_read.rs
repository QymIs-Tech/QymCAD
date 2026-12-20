//! THE TEXT OF A RESOURCE FILE READ AS RON: held to its kind's largest size, text, and the shape of its kind, a fault
//! placed at its line and column with what is wrong there. The one job owned here: the reading every RON resource -
//! a controller, a machine, a library, a manifest - starts with, each kind turning the fault into its own problem.

use qymcad_phrase::{Arg, Phrase, Said, Tone, key};
use serde::de::DeserializeOwned;

/// WHY THE BYTES OF A FILE ARE NO RON of the shape asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RonFault {
    /// Larger than the largest file of the kind.
    TooBig {
        /// The largest file of the kind, in bytes.
        limit: u64,
    },
    /// Not text.
    NotText,
    /// Not RON of the shape asked, at a place of the text.
    NotRon(RonPlaced),
}

/// WHERE A TEXT IS NO RON of the shape asked, and what is wrong there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RonPlaced {
    /// The line of the fault, from 1.
    pub line: usize,
    /// The column of the fault, from 1.
    pub column: usize,
    /// What is wrong there.
    pub wrong: RonWrong,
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
    #[must_use]
    pub fn said(&self) -> Arg {
        Arg::Phrase(Box::new(self.phrase()))
    }
}

impl Said for RonWrong {
    fn phrase(&self) -> Phrase {
        match self {
            RonWrong::Unknown { word, known } => {
                let known = known.iter().map(|word| Arg::Text((*word).to_owned())).collect();
                Phrase::new(key!("ron-file-unknown-word"))
                    .with("word", Arg::Text(word.clone()))
                    .with("known", Arg::List(known))
            }
            RonWrong::Missing { field } => {
                Phrase::new(key!("ron-file-missing-field")).with("field", Arg::Text((*field).to_owned()))
            }
            RonWrong::Twice { field } => {
                Phrase::new(key!("ron-file-field-twice")).with("field", Arg::Text((*field).to_owned()))
            }
            RonWrong::Spelling => Phrase::new(key!("ron-file-spelling")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            RonWrong::Unknown { .. } | RonWrong::Missing { .. } | RonWrong::Twice { .. } | RonWrong::Spelling => {
                Tone::Refusal
            }
        }
    }
}

impl Said for RonFault {
    fn phrase(&self) -> Phrase {
        match self {
            RonFault::TooBig { limit } => Phrase::new(key!("ron-file-too-big")).with("limit", Arg::count(*limit)),
            RonFault::NotText => Phrase::new(key!("ron-file-not-text")),
            RonFault::NotRon(RonPlaced { line, column, wrong }) => Phrase::new(key!("ron-file-not-ron"))
                .with("line", Arg::count(*line))
                .with("column", Arg::count(*column))
                .with("wrong", wrong.said()),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            RonFault::TooBig { .. } | RonFault::NotText | RonFault::NotRon(_) => Tone::Refusal,
        }
    }
}

/// THE TEXT `text` READ AS RON of the shape `T`; an optional value may be written bare, without `Some(..)`.
///
/// # Errors
///
/// The [`RonPlaced`] of the first place that is no RON of the shape.
pub fn ron_text<T: DeserializeOwned>(text: &str) -> Result<T, RonPlaced> {
    let options = ron::Options::default().with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
    options.from_str(text).map_err(|error| RonPlaced {
        line: error.span.start.line,
        column: error.span.start.col,
        wrong: RonWrong::of(error.code),
    })
}

/// THE FILE `bytes` READ AS RON of the shape `T`, held to `limit` bytes, as [`ron_text`] reads its text.
///
/// # Errors
///
/// The [`RonFault`]: too big, not text, or not RON of the shape.
pub fn ron_file<T: DeserializeOwned>(bytes: &[u8], limit: u64) -> Result<T, RonFault> {
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > limit {
        return Err(RonFault::TooBig { limit });
    }
    let text = std::str::from_utf8(bytes).map_err(|_| RonFault::NotText)?;
    ron_text(text).map_err(RonFault::NotRon)
}

/// THE FIELD `format` OF THE RECORD THE FILE `bytes` HOLDS, whatever the record is named, read before the rest of it: so
/// a file of a newer format is said as newer, not as a word this build does not know. `None` where the record has no
/// such field, which the reading of the kind then says.
///
/// # Errors
///
/// The [`RonFault`]: too big, not text, or no RON at all.
pub fn ron_format(bytes: &[u8], limit: u64) -> Result<Option<u32>, RonFault> {
    let head: ron::Value = ron_file(bytes, limit)?;
    let ron::Value::Map(fields) = head else { return Ok(None) };
    Ok(fields.get(&ron::Value::String("format".to_owned())).cloned().and_then(|format| format.into_rust().ok()))
}
