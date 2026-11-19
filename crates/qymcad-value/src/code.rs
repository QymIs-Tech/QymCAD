//! The one grammar of a stored code: the name of a tool, a command, a slot, a field, a workbench, a key area, an
//! action, an add-on section. The one job owned here: a code is checked once, when it is made, against one rule, so
//! the tool registry, the settings, the document and the plugin boundary never hold a code another of them refuses.
//!
//! The rule is `[a-z0-9][a-z0-9-]{0,63}`. There is no `.`: the stored spelling of an action is `area.code`, and a code
//! that held the separator could not be read back.
//!
//! A code of the program's own source is a literal checked when the program is built ([`code!`](crate::code!)); a
//! code a plugin or a file brings is checked at run time ([`Code::new`]). Both are the same type.

use std::borrow::Cow;
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use qymcad_phrase::{Arg, Key, Phrase, Said, Tone, key};

/// The longest code taken, in bytes: long enough for `plugin-vendor-name-bench`, short enough for a settings key.
pub const CODE_LIMIT: usize = 64;

/// A checked code: `[a-z0-9][a-z0-9-]{0,63}`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Code(Cow<'static, str>);

/// Why text is not a code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CodeError {
    /// The text is empty.
    Empty,
    /// The first character is not a lower-case ASCII letter or a digit.
    BadStart {
        /// The character found.
        found: char,
    },
    /// A character outside `a-z`, `0-9` and `-`.
    BadChar {
        /// The character found.
        found: char,
    },
    /// Longer than [`CODE_LIMIT`].
    TooLong {
        /// The longest taken.
        limit: usize,
    },
    /// A code of the grammar the place it is given to keeps for the program itself: `general`, the area of keys
    /// every workbench shares, is no code of a workbench.
    Reserved {
        /// The code refused.
        code: String,
    },
}

/// Whether a byte may start a code.
const fn starts(byte: u8) -> bool {
    byte.is_ascii_lowercase() || byte.is_ascii_digit()
}

/// Whether a byte may stand inside a code.
const fn inside(byte: u8) -> bool {
    starts(byte) || byte == b'-'
}

/// Whether `text` is of the grammar. Bytes, so the check runs when the program is built; every byte the grammar
/// takes is ASCII, so a byte outside it is refused whatever character it belongs to.
const fn fits(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.is_empty() || bytes.len() > CODE_LIMIT || !starts(bytes[0]) {
        return false;
    }
    let mut at = 1;
    while at < bytes.len() {
        if !inside(bytes[at]) {
            return false;
        }
        at += 1;
    }
    true
}

impl Code {
    /// The code `text`.
    ///
    /// # Errors
    ///
    /// The first [`CodeError`] the text meets: empty, a bad first character, a character outside the alphabet, too
    /// long.
    pub fn new(text: &str) -> Result<Code, CodeError> {
        let mut chars = text.chars();
        let Some(first) = chars.next() else {
            return Err(CodeError::Empty);
        };
        if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
            return Err(CodeError::BadStart { found: first });
        }
        if let Some(found) = chars.find(|c| !(c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-')) {
            return Err(CodeError::BadChar { found });
        }
        if text.len() > CODE_LIMIT {
            return Err(CodeError::TooLong { limit: CODE_LIMIT });
        }
        Ok(Code(Cow::Owned(text.to_owned())))
    }

    /// Whether `text` is a code: the answer of [`Code::new`] without the code.
    #[must_use]
    pub const fn is_code(text: &str) -> bool {
        fits(text)
    }

    /// The code of a literal of the program's source, or `None` when the literal is outside the grammar. Use
    /// [`code!`](crate::code!), which asks this when the program is built and stops the build on `None`.
    #[must_use]
    pub const fn fixed(text: &'static str) -> Option<Code> {
        if fits(text) { Some(Code(Cow::Borrowed(text))) } else { None }
    }

    /// The code text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The code of a literal, checked when the program is built: a literal outside the grammar is a build error, never
/// a refusal at run time. `code!("import-scale")`.
#[macro_export]
macro_rules! code {
    ($literal:literal) => {
        // Evaluated when the program is built: a literal that is no code stops the build here, named in the error.
        const { $crate::Code::fixed($literal).expect(concat!("not a code: ", $literal)) }
    };
}

impl fmt::Display for Code {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Serialize for Code {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for Code {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Code, D::Error> {
        use serde::de::Error as _;
        let text = String::deserialize(deserializer)?;
        Code::new(&text).map_err(|refused| D::Error::custom(refused.key().as_str()))
    }
}

impl CodeError {
    /// The catalogue key of the refusal; also the text of a file reader's refusal of a stored code.
    fn key(&self) -> Key {
        match self {
            CodeError::Empty => key!("code-empty"),
            CodeError::BadStart { .. } => key!("code-bad-start"),
            CodeError::BadChar { .. } => key!("code-bad-char"),
            CodeError::TooLong { .. } => key!("code-too-long"),
            CodeError::Reserved { .. } => key!("code-reserved"),
        }
    }
}

impl Said for CodeError {
    fn phrase(&self) -> Phrase {
        let phrase = Phrase::new(self.key());
        match self {
            CodeError::Empty => phrase,
            CodeError::BadStart { found } | CodeError::BadChar { found } => {
                phrase.with("found", Arg::Text(found.to_string()))
            }
            CodeError::TooLong { limit } => phrase.with("limit", Arg::count(*limit)),
            CodeError::Reserved { code } => phrase.with("code", Arg::Text(code.clone())),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            CodeError::Empty
            | CodeError::BadStart { .. }
            | CodeError::BadChar { .. }
            | CodeError::TooLong { .. }
            | CodeError::Reserved { .. } => Tone::Error,
        }
    }
}
