//! The catalogue in one language: the one render of a phrase, of a display name and of a number in a caption.

use std::sync::Arc;

use fluent_bundle::{FluentArgs, FluentValue};
use qymcad_phrase::{
    Arg, DisplayName, Key, LanguageChoice, LanguageCode, LengthArg, MAX_PHRASE_DEPTH, MessageKey, Phrase, UnitWritten,
    key,
};
use qymcad_value::{NumberStyle, Quantity, clock_digits, format_value, plain_digits};

use crate::keys::{key_label, keys_in_text};
use crate::search::find;
use crate::{Catalogue, Forms, KeyStyle, Match, Query, SystemLocale};

/// What a phrase nested deeper than [`MAX_PHRASE_DEPTH`] renders as: a name built from document data cannot recurse
/// without bound and take the stack with it.
const TOO_DEEP: &str = "...";

/// The catalogue in the person's language, with the platform's spelling of keys.
///
/// A value, not a global: the UI root holds one and passes it down, and a change of language builds a new one. Two
/// `Words` in one process (two checks side by side) never speak for each other.
#[derive(Clone)]
pub struct Words {
    catalogue: Arc<Catalogue>,
    language: LanguageCode,
    english: LanguageCode,
    style: KeyStyle,
    numbers: NumberStyle,
}

/// Whether a lookup may fall back to English and then to the key.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fallback {
    /// The language, else English, else the key: what the person sees.
    ToEnglish,
    /// The language only: what a completeness check asks.
    Never,
}

/// How a phrase is rendered: in which language, with which fallback.
struct Render<'a> {
    code: &'a LanguageCode,
    fallback: Fallback,
}

/// The words the program is read in, for what sees no catalogue: a tool, a workbench, a program of a machine.
impl qymcad_phrase::ShownWords for Words {
    fn say(&self, phrase: &Phrase) -> String {
        Words::say(self, phrase)
    }

    fn owned(&self) -> Arc<dyn qymcad_phrase::ShownWords + Send + Sync> {
        Arc::new(self.clone())
    }
}

impl Words {
    /// The words of `catalogue` in the language `choice` resolves to on a machine with `system` locale
    /// ([`Catalogue::resolve`]), writing keys in `style`.
    #[must_use]
    pub fn new(catalogue: Arc<Catalogue>, choice: &LanguageChoice, system: &SystemLocale, style: KeyStyle) -> Words {
        let language = catalogue.resolve(choice, system);
        Words { catalogue, language, english: LanguageCode::english(), style, numbers: NumberStyle::default() }
    }

    /// The same words showing numbers as `numbers` sets (the unit of a length, the decimals): the person's settings.
    #[must_use]
    pub fn with_numbers(self, numbers: NumberStyle) -> Words {
        Words { numbers, ..self }
    }

    /// How numbers are shown.
    #[must_use]
    pub fn numbers(&self) -> &NumberStyle {
        &self.numbers
    }

    /// The language the words speak.
    #[must_use]
    pub fn language(&self) -> &LanguageCode {
        &self.language
    }

    /// How keys are written.
    #[must_use]
    pub fn style(&self) -> KeyStyle {
        self.style
    }

    /// The catalogue behind the words.
    #[must_use]
    pub fn catalogue(&self) -> &Catalogue {
        &self.catalogue
    }

    /// The text of a phrase for the person: in the language, else in English, else the key itself. A visible key
    /// says at once what is missing and shows in a screenshot sent with a report; an empty caption looks like a
    /// broken program. Keys inside the text are written in the platform's style.
    #[must_use]
    pub fn say(&self, phrase: &Phrase) -> String {
        let how = Render { code: &self.language, fallback: Fallback::ToEnglish };
        let text = self.render(phrase, &how, 1).unwrap_or_default();
        keys_in_text(&text, self.style)
    }

    /// The text of a key of the catalogue said with nothing to fill in ([`Words::say`] of the key alone): the caption
    /// of a button, a title, a hint.
    #[must_use]
    pub fn say_key(&self, key: Key) -> String {
        self.say(&Phrase::new(key))
    }

    /// The text of a phrase in `code` only, nested phrases included; none when that language lacks a key of it. For
    /// completeness checks and for the English form of a search.
    #[must_use]
    pub fn say_in(&self, code: &LanguageCode, phrase: &Phrase) -> Option<String> {
        let how = Render { code, fallback: Fallback::Never };
        self.render(phrase, &how, 1).map(|text| keys_in_text(&text, self.style))
    }

    /// The name of something in the document as shown: a typed name exactly as typed, even when it reads like a
    /// key (a part named `close` stays `close`); a name the program made, in the person's language.
    #[must_use]
    pub fn name(&self, name: &DisplayName) -> String {
        name.said(&|phrase| self.say(phrase))
    }

    /// The digits of `value` of `quantity` as the person reads them ([`format_value`]): a length in the person's
    /// unit, the person's decimals, a dot before the decimals in every language, as in the value field the person
    /// types into; never `-0`. A value that is not finite is written as Rust writes it (`NaN`, `inf`), so the fault
    /// that produced it stays visible.
    #[must_use]
    pub fn digits(&self, quantity: Quantity, value: f64) -> String {
        format_value(&self.numbers, quantity, value).map_or_else(|| value.to_string(), |shown| shown.digits)
    }

    /// The sides of a box as one size: the digits of every side joined by ` x `, the unit once after them (`40 x 30 x
    /// 10 mm`), as a card and the import screen write a size.
    #[must_use]
    pub fn sides(&self, sides: &[f64]) -> String {
        let joined: Vec<String> = sides.iter().map(|side| self.digits(Quantity::Length, *side)).collect();
        joined.join(" x ") + &self.unit(Quantity::Length)
    }

    /// The digits of `value` of `quantity` and the unit after them (`12.5 mm`, `30°`, `3`).
    #[must_use]
    pub fn value(&self, quantity: Quantity, value: f64) -> String {
        self.digits(quantity, value) + &self.unit(quantity)
    }

    /// The unit written after a number of `quantity` (` mm`, `°`) in the language of the words; empty for a number with
    /// no unit.
    #[must_use]
    pub fn unit(&self, quantity: Quantity) -> String {
        qymcad_value::unit_key(quantity).map_or_else(String::new, |unit| self.say(&Phrase::new(unit)))
    }

    /// The label of a key in the platform's style, from its portable spelling (`Ctrl+Shift+W`, several joined by
    /// ` / `): the spelling the settings' `Chord::portable` prints and a profile stores, so one profile means the same
    /// keys on every system and only the drawn label differs.
    #[must_use]
    pub fn key_label(&self, portable: &str) -> String {
        key_label(portable, self.style)
    }

    /// Where `query` stands in a phrase as shown, else in its English form.
    #[must_use]
    pub fn matches(&self, query: &Query, shown: &Phrase) -> Option<Match> {
        let text = self.say(shown);
        let english = if self.language.is_english() { None } else { self.say_in(&self.english, shown) };
        find(query, &Forms { shown: &text, english: english.as_deref() })
    }

    /// Where `query` stands in a display name: a typed name has no English form; a made one is a phrase.
    #[must_use]
    pub fn matches_name(&self, query: &Query, name: &DisplayName) -> Option<Match> {
        match name {
            DisplayName::Given(text) => self.matches_given(query, text),
            DisplayName::Made(phrase) => self.matches(query, phrase),
        }
    }

    /// Where `query` stands in a text of the person's own or of their machine (a name typed, the family of a font, a
    /// row of a list of words): it has no English form.
    #[must_use]
    pub fn matches_given(&self, query: &Query, text: &str) -> Option<Match> {
        find(query, &Forms { shown: text, english: None })
    }

    /// Where `query` stands in a name given as its forms, for names that are not phrases (a help title).
    #[must_use]
    pub fn matches_text(&self, query: &Query, forms: &Forms<'_>) -> Option<Match> {
        find(query, forms)
    }

    /// The text of a phrase as `how` says, nested phrases rendered `depth` levels down.
    fn render(&self, phrase: &Phrase, how: &Render<'_>, depth: usize) -> Option<String> {
        if depth > MAX_PHRASE_DEPTH {
            return Some(TOO_DEEP.to_owned());
        }
        let mut args = FluentArgs::new();
        for arg in &phrase.args {
            let value: FluentValue<'_> = match &arg.value {
                // A count stays a number, so a selector of the catalogue picks the plural form by it.
                Arg::Count(count) => FluentValue::from(*count),
                other @ (Arg::Length(_)
                | Arg::Angle(_)
                | Arg::Number(_)
                | Arg::Clock(_)
                | Arg::Text(_)
                | Arg::Phrase(_)
                | Arg::List(_)) => FluentValue::from(self.said_arg(other, how, depth + 1)?),
            };
            args.set(arg.name.clone(), value);
        }
        let own = self.lookup(&phrase.key, how.code, &args);
        match how.fallback {
            Fallback::Never => own,
            Fallback::ToEnglish => {
                let found = own.or_else(|| self.lookup(&phrase.key, &self.english, &args));
                Some(found.unwrap_or_else(|| phrase.key.text().to_owned()))
            }
        }
    }

    /// The text of an argument, a phrase in it rendered `depth` levels down: the one render of an argument, inside a
    /// phrase and as an item of a list alike. A count is written as a number; inside a phrase it stays a number for
    /// the catalogue's plural selector instead.
    fn said_arg(&self, arg: &Arg, how: &Render<'_>, depth: usize) -> Option<String> {
        match arg {
            Arg::Count(count) => Some(count.to_string()),
            Arg::Length(LengthArg { mm, unit: UnitWritten::After }) => Some(self.value(Quantity::Length, *mm)),
            Arg::Length(LengthArg { mm, unit: UnitWritten::Left }) => Some(self.digits(Quantity::Length, *mm)),
            Arg::Angle(degrees) => Some(self.digits(Quantity::Angle, *degrees)),
            Arg::Number(measure) if measure.value.is_finite() => Some(plain_digits(measure.value, measure.precision)),
            Arg::Number(measure) => Some(measure.value.to_string()),
            Arg::Clock(time) => Some(clock_digits(*time)),
            Arg::Text(text) => Some(text.clone()),
            Arg::Phrase(inner) => self.render(inner, how, depth),
            Arg::List(items) => self.list(items, how, depth),
        }
    }

    /// The text of a list: every item said alone, a phrase in it `depth` levels down as a phrase standing in the list's
    /// place would be, then joined in order by the catalogue's form of a list (`list-join` with `head` and `tail`), so
    /// the separator is the language's own; nothing for an empty list. A list adds no level of nesting, as
    /// [`Phrase::depth`] counts: a list inside a list is more items. The join holds only the text already said, so it
    /// nests nothing and is rendered as a phrase of its own, at the top.
    fn list(&self, items: &[Arg], how: &Render<'_>, depth: usize) -> Option<String> {
        let mut said = items.iter().map(|item| self.said_arg(item, how, depth));
        let Some(first) = said.next() else { return Some(String::new()) };
        let mut joined = first?;
        for next in said {
            let join = Phrase::new(key!("list-join")).with("head", Arg::Text(joined)).with("tail", Arg::Text(next?));
            joined = self.render(&join, how, 1)?;
        }
        Some(joined)
    }

    /// The words of `key` in `code` with `args`, from the catalogue that holds the key.
    fn lookup(&self, key: &MessageKey, code: &LanguageCode, args: &FluentArgs<'_>) -> Option<String> {
        self.catalogue.language(key, code).and_then(|language| language.format(key.text(), Some(args)))
    }
}
