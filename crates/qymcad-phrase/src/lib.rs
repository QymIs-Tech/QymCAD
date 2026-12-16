//! What a module says, before it becomes words.
//!
//! A module never forms text for the person. It returns a [`Phrase`] - a catalogue key and typed arguments - and the
//! UI renders it in the person's language (`qymcad-words`). Error types implement [`Said`], exhaustively, so every
//! refusal the program can produce has a phrase and a [`Tone`], and a test can enumerate them against the catalogue.
//!
//! Numbers travel as numbers ([`Arg::Length`], [`Arg::Count`]) so the catalogue can choose plural forms and the UI
//! can format them; a person's own text ([`Arg::Text`]) is shown as typed and never looked up; a list of names
//! ([`Arg::List`]) is joined by the catalogue's own form of a list.
//!
//! [`LanguageCode`] and [`LanguageChoice`] name the language words are said in; they live here because the words, the
//! help and the settings all name languages and none of them may depend on another for it.

mod language;
mod shown;

use std::borrow::Cow;
use std::time::Duration;

use serde::{Deserialize, Serialize};

pub use language::{LanguageChoice, LanguageCode};
pub use shown::{NoWords, ShownWords};

/// A key of the built-in catalogue (`i18n/<lang>/*.ftl`), kebab-case English, e.g. `msg-cut-removed-nothing`.
///
/// Made by the [`key!`] macro from a literal, so every key of the program is greppable and a source rule checks each
/// one against the English catalogue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
pub struct Key(&'static str);

impl Key {
    /// A key from a literal. Use [`key!`] in code; this exists for the macro.
    #[must_use]
    pub const fn new(literal: &'static str) -> Key {
        Key(literal)
    }

    /// The key text.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

/// THE KEY AMONG `known` WRITTEN AS `written`: what a resource file names a built-in title by, turned back into the key
/// of the catalogue it is; `None` for a text that is none of them, which is shown as written. The known keys are spelt
/// by [`key!`] where they are listed, so the check of the catalogue sees each.
#[must_use]
pub fn key_written(written: &str, known: &[Key]) -> Option<Key> {
    known.iter().copied().find(|key| key.as_str() == written)
}

/// A built-in catalogue key from a string literal.
#[macro_export]
macro_rules! key {
    ($literal:literal) => {
        $crate::Key::new($literal)
    };
}

/// The id of a plugin, as declared in its manifest (`vendor.name`).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PluginId(pub String);

/// A key of a plugin's own catalogue. Plugins bring their keys at run time, so they cannot be `&'static str`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PluginKey {
    /// The plugin whose catalogue holds the key.
    pub plugin: PluginId,
    /// The key in that catalogue.
    pub key: String,
}

/// Where a phrase's words are looked up.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize)]
pub enum MessageKey {
    /// The program's own catalogue.
    Builtin(Key),
    /// A plugin's catalogue.
    Plugin(PluginKey),
}

impl MessageKey {
    /// The key as its catalogue spells it, the program's or a plugin's.
    #[must_use]
    pub fn text(&self) -> &str {
        match self {
            MessageKey::Builtin(key) => key.as_str(),
            MessageKey::Plugin(key) => &key.key,
        }
    }
}

/// How many digits after the point a number is shown with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Precision {
    /// No digits after the point.
    Whole,
    /// One digit.
    Tenths,
    /// Two digits.
    Hundredths,
    /// Three digits.
    Thousandths,
}

/// A typed argument of a phrase.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Arg {
    /// A count: the catalogue may choose a plural form by it.
    Count(i64),
    /// A length in millimetres, shown in millimetres with the person's decimals, and the unit after it unless
    /// the place shows digits alone ([`LengthArg`]): the catalogue entry writes no unit of its own after a length.
    Length(LengthArg),
    /// An angle in degrees, shown with the person's decimals; the catalogue entry writes the degree sign.
    Angle(f64),
    /// A plain number with no unit.
    Number(Measure),
    /// A time of the clock, shown as minutes and seconds, the hours before them past the first (`1:23`, `1:02:05`).
    Clock(Duration),
    /// A person's own text (a name, a file name): shown exactly as typed, never looked up.
    Text(String),
    /// A nested phrase (the name of an operation inside a message). Depth is bounded by [`MAX_PHRASE_DEPTH`].
    Phrase(Box<Phrase>),
    /// A list of items (the names of the grounded parts): each item said as an argument alone, then joined in order by
    /// the catalogue's form of a list (the key `list-join`, `{ $head }` and `{ $tail }`), so a language sets its own
    /// separator and no module joins words with a comma of its own. An empty list says nothing.
    List(Vec<Arg>),
}

impl Arg {
    /// A count: a number of items, lines, steps or places, held at `i64::MAX` past it - the one conversion of a count
    /// into an argument.
    #[must_use]
    pub fn count<T>(n: T) -> Arg
    where
        i64: TryFrom<T>,
    {
        Arg::Count(i64::try_from(n).unwrap_or(i64::MAX))
    }

    /// A place in a list as a person counts it, from 1: the place `index` of a list counted from 0 - the one
    /// conversion of an index into an argument, held at `i64::MAX` past it.
    #[must_use]
    pub fn place<T>(index: T) -> Arg
    where
        i64: TryFrom<T>,
    {
        Arg::Count(i64::try_from(index).map_or(i64::MAX, |n| n.saturating_add(1)))
    }

    /// A path of the person's system, shown as the system writes it: the one conversion of a file or a folder into an
    /// argument.
    #[must_use]
    pub fn path(path: &std::path::Path) -> Arg {
        Arg::Text(path.display().to_string())
    }

    /// A length in millimetres shown with its unit after it (`12.5 mm`, `0.49 in`).
    #[must_use]
    pub const fn length(mm: f64) -> Arg {
        Arg::Length(LengthArg { mm, unit: UnitWritten::After })
    }

    /// A length in millimetres shown as digits alone: a dimension of a sketch, a size in the
    /// name of a step, a number under a field whose unit stands beside it.
    #[must_use]
    pub const fn length_digits(mm: f64) -> Arg {
        Arg::Length(LengthArg { mm, unit: UnitWritten::Left })
    }

    /// A list of display names, in their order: a typed name as text, a made one as a phrase ([`Arg::from`]).
    #[must_use]
    pub fn names(names: impl IntoIterator<Item = DisplayName>) -> Arg {
        Arg::List(names.into_iter().map(Arg::from).collect())
    }

    /// The nesting depth of phrases inside the argument: 0 for an argument with no phrase in it.
    fn depth(&self) -> usize {
        match self {
            Arg::Phrase(inner) => inner.depth(),
            Arg::List(items) => items.iter().map(Arg::depth).max().unwrap_or(0),
            Arg::Count(_) | Arg::Length(_) | Arg::Angle(_) | Arg::Number(_) | Arg::Clock(_) | Arg::Text(_) => 0,
        }
    }
}

/// A length argument: the value in millimetres and whether its unit is written after the digits.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct LengthArg {
    /// The length in millimetres.
    pub mm: f64,
    /// Whether the unit follows the digits.
    pub unit: UnitWritten,
}

/// Whether the unit of a length is written after its digits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub enum UnitWritten {
    /// After the digits: `12.5 mm`.
    After,
    /// Left out, the place shows digits alone: `12.5`.
    Left,
}

/// A number with the precision it is shown with.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Measure {
    /// The value.
    pub value: f64,
    /// The digits shown.
    pub precision: Precision,
}

/// A named argument: the name is the placeholder in the catalogue entry (`{ $count }` -> `count`).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct NamedArg {
    /// The placeholder name.
    pub name: Cow<'static, str>,
    /// The value.
    pub value: Arg,
}

/// The deepest nesting of phrases inside phrases that is rendered; deeper parts render as `...`. A phrase built from
/// document data (an operation name inside a step name inside a message) cannot recurse without bound.
pub const MAX_PHRASE_DEPTH: usize = 8;

/// What a module says: a key and its arguments.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Phrase {
    /// Where the words are.
    pub key: MessageKey,
    /// The arguments, by placeholder name.
    pub args: Vec<NamedArg>,
}

impl Phrase {
    /// The phrase of a key of either catalogue with no arguments.
    #[must_use]
    pub fn of_key(key: MessageKey) -> Phrase {
        Phrase { key, args: Vec::new() }
    }

    /// A phrase of the built-in catalogue with no arguments.
    #[must_use]
    pub fn new(key: Key) -> Phrase {
        Phrase::of_key(MessageKey::Builtin(key))
    }

    /// A phrase of a plugin's catalogue with no arguments.
    #[must_use]
    pub fn of_plugin(key: PluginKey) -> Phrase {
        Phrase::of_key(MessageKey::Plugin(key))
    }

    /// The phrase with one more argument.
    #[must_use]
    pub fn with(mut self, name: &'static str, value: Arg) -> Phrase {
        self.args.push(NamedArg { name: Cow::Borrowed(name), value });
        self
    }

    /// The nesting depth: 1 for a phrase without nested phrases; a phrase inside a list counts as nested.
    #[must_use]
    pub fn depth(&self) -> usize {
        1 + self.args.iter().map(|a| a.value.depth()).max().unwrap_or(0)
    }
}

/// How a message weighs. The tone belongs to what produced the message, never to the place that shows it: the same
/// refusal is a refusal on the status line, on the tool's plate and in a test.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Tone {
    /// Something to know; nothing went wrong.
    Info,
    /// A request was carried out.
    Done,
    /// Carried out, but not wholly as asked (edges dropped, a reference found by place).
    Warning,
    /// Not carried out because of what was asked; the person can change the request.
    Refusal,
    /// Not carried out because something failed that the person did not cause.
    Error,
}

/// A value that can tell the person what it is. Implemented by every error and refusal type of the program, with an
/// exhaustive match (no `_` arm), so a new variant without words does not compile.
pub trait Said {
    /// The phrase for the person.
    fn phrase(&self) -> Phrase;
    /// How the phrase weighs.
    fn tone(&self) -> Tone;
}

/// The name of something in the document: either typed by the person, or made by the program from a kind and an
/// ordinal ("Sketch 3"). A program-made name is a phrase, so it shows in the person's language and follows a change
/// of kind; a typed name is never looked up.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum DisplayName {
    /// Typed by the person.
    Given(String),
    /// Made by the program.
    Made(Phrase),
}

impl DisplayName {
    /// The words of the name: a typed name exactly as typed, even when it reads like a key (a part named `close` stays
    /// `close`); a made name as `say` says its phrase - the one reading of a name every set of words shares.
    #[must_use]
    pub fn said(&self, say: &dyn Fn(&Phrase) -> String) -> String {
        match self {
            DisplayName::Given(text) => text.clone(),
            DisplayName::Made(phrase) => say(phrase),
        }
    }
}

impl From<DisplayName> for Arg {
    /// A name as a phrase argument: a typed name as text, never looked up; a made name as a nested phrase, so the
    /// words of a message say it in the person's language.
    fn from(name: DisplayName) -> Arg {
        match name {
            DisplayName::Given(text) => Arg::Text(text),
            DisplayName::Made(phrase) => Arg::Phrase(Box::new(phrase)),
        }
    }
}

/// A message to the person: what is said and how it weighs.
#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    /// How the message weighs; decides its place on the board and its look on screen.
    pub tone: Tone,
    /// What is said, before it becomes words.
    pub phrase: Phrase,
}

impl Notice {
    /// The notice of a value that can tell the person what it is: its phrase with its own tone. Every refusal, fault
    /// and note of the program becomes a notice this way, so no call site chooses a tone.
    #[must_use]
    pub fn of(said: &dyn Said) -> Notice {
        Notice { tone: said.tone(), phrase: said.phrase() }
    }
}

/// A notice is itself something said, so it nests where a [`Said`] value is asked.
impl Said for Notice {
    fn phrase(&self) -> Phrase {
        self.phrase.clone()
    }

    fn tone(&self) -> Tone {
        self.tone
    }
}
