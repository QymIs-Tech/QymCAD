//! The one identifier rule: which characters make a name a formula can read.
//!
//! The tokenizer ([`crate::Formula::parse`]), the mention search, renaming and completion ([`caret_word`]) all ask
//! the two character classes of this module, so what is found as a name is exactly what is renamed and what the
//! completion offers. Reported behaviour: a mention search that took every byte >= 0x80 as part of a name while the
//! tokenizer took only letters missed `w` in `w−1` (U+2212 minus) and in `w°`.

use qymcad_phrase::{Arg, Key, Phrase, Said, Tone, key};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A name a formula can read: a letter or `_` first, then letters, digits and `_`, and not the name of a constant.
///
/// Letters are any Unicode letters: names are written in the language of the author (a Cyrillic word for width), and the tokenizer
/// reads them the same way. Names are case-sensitive: `W` and `w` are two names. The field is private, so every
/// `Ident` of the program went through [`Ident::new`].
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Ident(String);

/// Why a text is not a name a formula can read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IdentError {
    /// Nothing but white space.
    Empty,
    /// The first character cannot start a name: `2w` reads as two times `w`, `-w` as minus `w`.
    BadStart {
        /// The character found.
        found: char,
    },
    /// A character that would split the name inside a formula: a space, a dot, an operator, a degree sign.
    BadChar {
        /// The character found.
        found: char,
    },
    /// The name of a constant of formulas (`pi`, `tau`, `e`): a formula reads the constant there, so a value of that
    /// name could never be reached.
    Constant {
        /// The constant's name, as written.
        name: &'static str,
    },
}

/// A whole-identifier rename: every name `from` in a formula becomes `to`, and nothing else changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rename {
    /// The name read now.
    pub from: Ident,
    /// The name read after the rename.
    pub to: Ident,
}

/// The part of a name that ends at the caret: what completion matches value names against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaretWord<'a> {
    /// Byte offset of the first character of the word in the text.
    pub start: usize,
    /// The word; empty when the caret does not stand after a name.
    pub text: &'a str,
}

/// A constant of formulas, read only under its exact lowercase name by [`Ident::new`]; in any other case the name
/// gives way to a value of that spelling (`E`, `Pi`), and falls back to the constant when there is none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Constant {
    /// Half a turn in radians.
    Pi,
    /// A whole turn in radians.
    Tau,
    /// The base of the natural logarithm.
    E,
}

impl Constant {
    /// The constant under this exact spelling.
    pub(crate) fn named(text: &str) -> Option<Constant> {
        match text {
            "pi" => Some(Constant::Pi),
            "tau" => Some(Constant::Tau),
            "e" => Some(Constant::E),
            _ => None,
        }
    }

    /// The constant's name, as a formula writes it.
    pub(crate) const fn spelling(self) -> &'static str {
        match self {
            Constant::Pi => "pi",
            Constant::Tau => "tau",
            Constant::E => "e",
        }
    }

    /// The value of the constant.
    pub(crate) const fn value(self) -> f64 {
        match self {
            Constant::Pi => core::f64::consts::PI,
            Constant::Tau => core::f64::consts::TAU,
            Constant::E => core::f64::consts::E,
        }
    }
}

/// Whether `c` may start a name.
pub(crate) fn starts_name(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

/// Whether `c` may stand inside a name after its first character.
pub(crate) fn continues_name(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl Ident {
    /// The name in `text`, white space around it ignored.
    ///
    /// # Errors
    ///
    /// [`IdentError::Empty`] for blank text, [`IdentError::BadStart`] or [`IdentError::BadChar`] for a character a
    /// name cannot hold there, [`IdentError::Constant`] for the exact name of a constant.
    pub fn new(text: &str) -> Result<Ident, IdentError> {
        let name = text.trim();
        let mut chars = name.chars();
        let Some(first) = chars.next() else {
            return Err(IdentError::Empty);
        };
        if !starts_name(first) {
            return Err(IdentError::BadStart { found: first });
        }
        if let Some(found) = chars.find(|c| !continues_name(*c)) {
            return Err(IdentError::BadChar { found });
        }
        if let Some(constant) = Constant::named(name) {
            return Err(IdentError::Constant { name: constant.spelling() });
        }
        Ok(Ident(name.to_owned()))
    }

    /// THE NEAREST READABLE NAME TO `text`, for a name a file held that a formula cannot read (`a+a`, `2w`, `pi`): every
    /// character a name cannot hold becomes `_`, a start a name cannot begin with gets `v_` before it, nothing at all
    /// is `v`, and the name of a constant gets `_v` after it. The one rule of [`Ident::new`] read the other way: what it
    /// refuses, this mends.
    #[must_use]
    pub fn readable(text: &str) -> Ident {
        let name = text.trim();
        let mut mended: String = name.chars().map(|c| if continues_name(c) { c } else { '_' }).collect();
        match mended.chars().next() {
            None => mended.push('v'),
            Some(first) if !starts_name(first) => mended.insert_str(0, "v_"),
            Some(_) => {}
        }
        if Constant::named(&mended).is_some() {
            mended.push_str("_v");
        }
        Ident(mended)
    }

    /// The name as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Serialize for Ident {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for Ident {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Ident, D::Error> {
        use serde::de::Error as _;
        let text = String::deserialize(deserializer)?;
        Ident::new(&text).map_err(|refused| D::Error::custom(refused.key().as_str()))
    }
}

impl IdentError {
    /// The catalogue key of the refusal; also the text of a file reader's refusal of a stored name.
    const fn key(self) -> Key {
        match self {
            IdentError::Empty => key!("ident-empty"),
            IdentError::BadStart { .. } => key!("ident-bad-start"),
            IdentError::BadChar { .. } => key!("ident-bad-char"),
            IdentError::Constant { .. } => key!("par-name-constant"),
        }
    }
}

impl Said for IdentError {
    fn phrase(&self) -> Phrase {
        let phrase = Phrase::new(self.key());
        match *self {
            IdentError::Empty => phrase,
            // the name said with the constant it belongs to, as the released name row said it (`par-name-constant`)
            IdentError::Constant { name } => phrase.with("name", Arg::Text(name.to_owned())),
            IdentError::BadStart { found } | IdentError::BadChar { found } => phrase.with("found", text_of(found)),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            IdentError::Empty
            | IdentError::BadStart { .. }
            | IdentError::BadChar { .. }
            | IdentError::Constant { .. } => Tone::Refusal,
        }
    }
}

/// A character the person typed, shown as typed.
fn text_of(found: char) -> Arg {
    Arg::Text(found.to_string())
}

/// The part of a name that ends at byte offset `caret` of `text`: the word completion matches value names against.
///
/// The word is cut back to a character that can start a name, so after `12` the word is empty and after `2w` it is
/// `w`. A caret past the end or inside a character is moved back to the nearest character boundary.
#[must_use]
pub fn caret_word(text: &str, caret: usize) -> CaretWord<'_> {
    let mut end = caret.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let before = &text[..end];
    let mut start = end;
    for (at, c) in before.char_indices().rev() {
        if !continues_name(c) {
            break;
        }
        start = at;
    }
    let run = &text[start..end];
    let lead = run.char_indices().find(|(_, c)| starts_name(*c)).map_or(run.len(), |(at, _)| at);
    CaretWord { start: start + lead, text: &run[lead..] }
}
