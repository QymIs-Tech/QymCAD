//! THE TEXT OF A RESOURCE FILE OF THIS CRATE READ AS RON: held to its kind's largest size, text, and the shape of its
//! kind, a fault placed at its line and column. The one job owned here: the reading every resource of the crate - a
//! controller, a machine - starts with, each kind turning the fault into its own problem.

use serde::de::DeserializeOwned;

/// Why the bytes of a file are no RON of the shape asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    },
}

/// THE FILE `bytes` READ AS RON of the shape `T`, held to `limit` bytes; an optional value may be written bare, without
/// `Some(..)`.
pub(crate) fn ron_file<T: DeserializeOwned>(bytes: &[u8], limit: u64) -> Result<T, FileFault> {
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > limit {
        return Err(FileFault::TooBig { limit });
    }
    let text = std::str::from_utf8(bytes).map_err(|_| FileFault::NotText)?;
    let options = ron::Options::default().with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
    options
        .from_str(text)
        .map_err(|error| FileFault::NotRon { line: error.span.start.line, column: error.span.start.col })
}
