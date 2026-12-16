//! Phrases, notices, refusals and names across the boundary.
//!
//! WIT has no recursive types, so a phrase travels flat: the head part, then the parts its `part` arguments name by
//! index. A part may name only parts after itself, and the nesting is at most [`MAX_PHRASE_DEPTH`] deep: what a
//! plugin writes otherwise is refused, never cut.

use std::borrow::Cow;

use qymcad_doc::{InputSlot, Refusal, RefusalCode, RefusalPlace, StructureRefusal};
use qymcad_notice::Notice;
use qymcad_phrase::{
    Arg, DisplayName, MAX_PHRASE_DEPTH, Measure, MessageKey, NamedArg, Phrase, PluginKey, Precision, Said, Tone, key,
};

use super::{Scope, any_in, any_out, value_key_in, value_key_out};
use crate::bindings::wit;

impl Scope<'_> {
    /// A key a plugin wrote: its own catalogue's, or the program's when the program's catalogue has it.
    pub(crate) fn key(&self, key: &wit::MessageKey) -> Option<MessageKey> {
        match key {
            wit::MessageKey::Builtin(text) => self.words.builtin(text).map(MessageKey::Builtin),
            wit::MessageKey::Own(code) => {
                qymcad_value::Code::new(code).ok()?;
                Some(MessageKey::Plugin(PluginKey { plugin: self.plugin.clone(), key: code.clone() }))
            }
        }
    }

    /// A phrase a plugin wrote.
    pub(crate) fn phrase(&self, phrase: &wit::Phrase) -> Option<Phrase> {
        self.part(&phrase.head, &phrase.parts, Nesting { after: None, depth: 1 })
    }

    /// One part and what it names.
    fn part(&self, part: &wit::PhrasePart, parts: &[wit::PhrasePart], at: Nesting) -> Option<Phrase> {
        if at.depth > MAX_PHRASE_DEPTH {
            return None;
        }
        let mut args = Vec::with_capacity(part.args.len());
        for arg in &part.args {
            let value = match &arg.value {
                wit::Arg::Count(n) => self.item(&wit::ListItem::Count(*n), parts, at)?,
                wit::Arg::Length(m) => self.item(&wit::ListItem::Length(*m), parts, at)?,
                wit::Arg::Angle(m) => self.item(&wit::ListItem::Angle(*m), parts, at)?,
                wit::Arg::Number(m) => self.item(&wit::ListItem::Number(*m), parts, at)?,
                wit::Arg::Text(text) => Arg::Text(text.clone()),
                wit::Arg::Part(index) => self.item(&wit::ListItem::Part(*index), parts, at)?,
                wit::Arg::Items(items) => {
                    Arg::List(items.iter().map(|item| self.item(item, parts, at)).collect::<Option<Vec<Arg>>>()?)
                }
            };
            args.push(NamedArg { name: Cow::Owned(arg.name.clone()), value });
        }
        Some(Phrase { key: self.key(&part.key)?, args })
    }

    /// One argument that is not a list, or one item of a list, a plugin wrote.
    fn item(&self, item: &wit::ListItem, parts: &[wit::PhrasePart], at: Nesting) -> Option<Arg> {
        Some(match item {
            wit::ListItem::Count(n) => Arg::Count(*n),
            wit::ListItem::Length(mm) => Arg::length(*mm),
            wit::ListItem::Angle(degrees) => Arg::Angle(*degrees),
            wit::ListItem::Number(m) => Arg::Number(measure_in(*m)),
            wit::ListItem::Text(text) => Arg::Text(text.clone()),
            wit::ListItem::Part(index) => {
                let index = usize::try_from(*index).ok()?;
                if at.after.is_some_and(|after| index <= after) {
                    return None;
                }
                let inner = parts.get(index)?;
                Arg::Phrase(Box::new(self.part(
                    inner,
                    parts,
                    Nesting { after: Some(index), depth: at.depth.saturating_add(1) },
                )?))
            }
        })
    }

    /// A key, as the package writes it for this plugin: its own keys as `own`, the program's as `builtin`. A key of
    /// another plugin is never handed to this one: it is said as the program's words for a phrase of another plugin.
    pub(crate) fn key_out(&self, key: &MessageKey) -> wit::MessageKey {
        match key {
            MessageKey::Builtin(key) => wit::MessageKey::Builtin(key.as_str().to_owned()),
            MessageKey::Plugin(plugin_key) if plugin_key.plugin == *self.plugin => {
                wit::MessageKey::Own(plugin_key.key.clone())
            }
            MessageKey::Plugin(_) => wit::MessageKey::Builtin(key!("plugin-other-words").as_str().to_owned()),
        }
    }

    /// A phrase, as the package writes it for this plugin.
    pub(crate) fn phrase_out(&self, phrase: &Phrase) -> wit::Phrase {
        let mut parts = Vec::new();
        let head = self.part_out(phrase, &mut parts);
        wit::Phrase { head, parts }
    }

    /// One part, its nested phrases appended to `parts` after it.
    fn part_out(&self, phrase: &Phrase, parts: &mut Vec<wit::PhrasePart>) -> wit::PhrasePart {
        let mut args = Vec::with_capacity(phrase.args.len());
        for arg in &phrase.args {
            let value = match &arg.value {
                Arg::List(_) => {
                    let mut items = Vec::new();
                    self.items_out(&arg.value, parts, &mut items);
                    wit::Arg::Items(items)
                }
                single @ (Arg::Count(_)
                | Arg::Length(_)
                | Arg::Angle(_)
                | Arg::Number(_)
                | Arg::Clock(_)
                | Arg::Text(_)
                | Arg::Phrase(_)) => match self.item_out(single, parts) {
                    wit::ListItem::Count(n) => wit::Arg::Count(n),
                    wit::ListItem::Length(m) => wit::Arg::Length(m),
                    wit::ListItem::Angle(m) => wit::Arg::Angle(m),
                    wit::ListItem::Number(m) => wit::Arg::Number(m),
                    wit::ListItem::Text(text) => wit::Arg::Text(text),
                    wit::ListItem::Part(index) => wit::Arg::Part(index),
                },
            };
            args.push(wit::NamedArg { name: arg.name.to_string(), value });
        }
        wit::PhrasePart { key: self.key_out(&phrase.key), args }
    }

    /// The items of a list argument, in order, a list inside it carried as its own items; nested phrases appended to
    /// `parts`.
    fn items_out(&self, arg: &Arg, parts: &mut Vec<wit::PhrasePart>, items: &mut Vec<wit::ListItem>) {
        match arg {
            Arg::List(inner) => {
                for item in inner {
                    self.items_out(item, parts, items);
                }
            }
            Arg::Count(_)
            | Arg::Length(_)
            | Arg::Angle(_)
            | Arg::Number(_)
            | Arg::Clock(_)
            | Arg::Text(_)
            | Arg::Phrase(_) => items.push(self.item_out(arg, parts)),
        }
    }

    /// One argument as an item; a nested phrase appended to `parts` and named by its index. A list is never handed
    /// here ([`Scope::items_out`] takes it apart); were it, it would be said as nothing.
    fn item_out(&self, arg: &Arg, parts: &mut Vec<wit::PhrasePart>) -> wit::ListItem {
        match arg {
            Arg::Count(n) => wit::ListItem::Count(*n),
            Arg::Length(length) => wit::ListItem::Length(length.mm),
            Arg::Angle(degrees) => wit::ListItem::Angle(*degrees),
            Arg::Number(m) => wit::ListItem::Number(measure_out(*m)),
            // the package carries no time: a plugin reads its digits
            Arg::Clock(time) => wit::ListItem::Text(qymcad_value::clock_digits(*time)),
            Arg::Text(text) => wit::ListItem::Text(text.clone()),
            Arg::List(_) => wit::ListItem::Text(String::new()),
            Arg::Phrase(inner) => {
                let index = parts.len();
                // A placeholder keeps the place of the part while its own nested parts are appended after it.
                parts.push(wit::PhrasePart { key: wit::MessageKey::Builtin(String::new()), args: Vec::new() });
                let part = self.part_out(inner, parts);
                if let Some(place) = parts.get_mut(index) {
                    *place = part;
                }
                wit::ListItem::Part(qymcad_value::count32(index))
            }
        }
    }

    /// A notice a plugin wrote.
    pub(crate) fn notice(&self, notice: &wit::Notice) -> Option<Notice> {
        Some(Notice { tone: tone_in(notice.tone), phrase: self.phrase(&notice.phrase)? })
    }

    /// A refusal a plugin wrote: its phrase and tone as a cause said by the layer that owns it, placed where it
    /// says.
    pub(crate) fn refusal(&self, refusal: &wit::Refusal) -> Option<Refusal> {
        let at = match &refusal.at {
            wit::RefusalPlace::Value(key) => RefusalPlace::Value(value_key_in(key)?),
            wit::RefusalPlace::Input(code) => {
                RefusalPlace::Input(InputSlot { code: qymcad_value::Code::new(code).ok()? })
            }
            wit::RefusalPlace::Record(id) => RefusalPlace::Record(any_in(id)?),
            wit::RefusalPlace::Whole => RefusalPlace::Whole,
        };
        let cause = Notice { phrase: self.phrase(&refusal.phrase)?, tone: tone_in(refusal.tone) };
        Some(Refusal { cause: RefusalCode::Said(cause), at })
    }

    /// A refusal of the program, as the package writes it: its cause for code, its phrase for the person.
    pub(crate) fn refusal_out(&self, refusal: &Refusal) -> wit::Refusal {
        self.refusal_as(refusal, cause_of(&refusal.cause))
    }

    /// A refusal of the program under a cause the host names (`moved`, `not-granted`, `unsupported`).
    pub(crate) fn refusal_as(&self, refusal: &Refusal, cause: wit::RefusalCause) -> wit::Refusal {
        let at = match &refusal.at {
            RefusalPlace::Value(key) => value_key_out(key).map_or(wit::RefusalPlace::Whole, wit::RefusalPlace::Value),
            RefusalPlace::Input(slot) => wit::RefusalPlace::Input(slot.code.as_str().to_owned()),
            RefusalPlace::Record(id) => wit::RefusalPlace::Record(any_out(*id)),
            RefusalPlace::Whole => wit::RefusalPlace::Whole,
        };
        wit::Refusal { cause, at, phrase: self.phrase_out(&refusal.phrase()), tone: tone_out(refusal.tone()) }
    }

    /// A refusal of the host itself, about the request as a whole.
    pub(crate) fn host_refusal(&self, cause: wit::RefusalCause, phrase: &Phrase) -> wit::Refusal {
        wit::Refusal {
            cause,
            at: wit::RefusalPlace::Whole,
            phrase: self.phrase_out(phrase),
            tone: tone_out(Tone::Refusal),
        }
    }

    /// A name, as the package writes it.
    pub(crate) fn name_out(&self, name: &DisplayName) -> wit::DisplayName {
        match name {
            DisplayName::Given(text) => wit::DisplayName::Given(text.clone()),
            DisplayName::Made(phrase) => wit::DisplayName::Made(self.phrase_out(phrase)),
        }
    }
}

/// Where a part stands while its arguments are read: after which part, how deep.
#[derive(Clone, Copy)]
struct Nesting {
    after: Option<usize>,
    depth: usize,
}

/// The cause of a refusal of the program, as code reads it.
fn cause_of(code: &RefusalCode) -> wit::RefusalCause {
    match code {
        RefusalCode::Value(_) => wit::RefusalCause::Value,
        RefusalCode::Structure(StructureRefusal::Gone) => wit::RefusalCause::Gone,
        RefusalCode::Structure(
            StructureRefusal::Cycle
            | StructureRefusal::PartTarget
            | StructureRefusal::Root
            | StructureRefusal::PastTheBar
            | StructureRefusal::InUse { .. }
            | StructureRefusal::OrderBreaksInputs
            | StructureRefusal::IdTaken { .. },
        ) => wit::RefusalCause::Structure,
        RefusalCode::Kernel(_) => wit::RefusalCause::Kernel,
        RefusalCode::Broken { .. } => wit::RefusalCause::Broken,
        RefusalCode::Said(_) => wit::RefusalCause::Inputs,
    }
}

/// A tone a plugin wrote.
pub(crate) fn tone_in(tone: wit::Tone) -> Tone {
    match tone {
        wit::Tone::Info => Tone::Info,
        wit::Tone::Done => Tone::Done,
        wit::Tone::Warning => Tone::Warning,
        wit::Tone::Refusal => Tone::Refusal,
        wit::Tone::Error => Tone::Error,
    }
}

/// A tone, as the package writes it.
pub(crate) fn tone_out(tone: Tone) -> wit::Tone {
    match tone {
        Tone::Info => wit::Tone::Info,
        Tone::Done => wit::Tone::Done,
        Tone::Warning => wit::Tone::Warning,
        Tone::Refusal => wit::Tone::Refusal,
        Tone::Error => wit::Tone::Error,
    }
}

fn measure_in(measure: wit::Measure) -> Measure {
    let precision = match measure.precision {
        wit::Precision::Whole => Precision::Whole,
        wit::Precision::Tenths => Precision::Tenths,
        wit::Precision::Hundredths => Precision::Hundredths,
        wit::Precision::Thousandths => Precision::Thousandths,
    };
    Measure { value: measure.value, precision }
}

fn measure_out(measure: Measure) -> wit::Measure {
    let precision = match measure.precision {
        Precision::Whole => wit::Precision::Whole,
        Precision::Tenths => wit::Precision::Tenths,
        Precision::Hundredths => wit::Precision::Hundredths,
        Precision::Thousandths => wit::Precision::Thousandths,
    };
    wit::Measure { value: measure.value, precision }
}
