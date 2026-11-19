//! Words: the keys a plugin names (its own catalogue's and the program's), the phrases built from them, and the
//! `words` door. The one job owned here: a phrase as the package carries it, flat, with every nested part named by
//! an index that points after itself.
//!
//! A plugin that only shows things on screen never renders a phrase: the host renders every phrase it is handed.
//! [`say`], [`has`] and [`language`] are for a plugin whose text leaves the program; calling one imports `words`.

use crate::wit::qymcad::plugin::types::{Arg, ListItem, MessageKey, NamedArg, Phrase, PhrasePart};
use crate::wit::qymcad::plugin::words as door;

pub use door::Presence;

/// A key of the plugin's own catalogue (`i18n/<lang>.ftl` in its folder, English required). The host resolves it in
/// the calling plugin's catalogue; there is no way to name another plugin's key.
#[must_use]
pub fn own(key: &str) -> MessageKey {
    MessageKey::Own(key.to_owned())
}

/// A key of the program's catalogue, for words the program already has. The host refuses a key the catalogue lacks.
#[must_use]
pub fn builtin(key: &str) -> MessageKey {
    MessageKey::Builtin(key.to_owned())
}

impl Phrase {
    /// A phrase of `key` with no arguments.
    #[must_use]
    pub fn of(key: MessageKey) -> Phrase {
        Phrase { head: PhrasePart { key, args: Vec::new() }, parts: Vec::new() }
    }

    /// A phrase of the plugin's own catalogue with no arguments.
    #[must_use]
    pub fn own(key: &str) -> Phrase {
        Phrase::of(own(key))
    }

    /// A phrase of the program's catalogue with no arguments.
    #[must_use]
    pub fn builtin(key: &str) -> Phrase {
        Phrase::of(builtin(key))
    }

    /// The phrase with one more argument of its head. `Arg::Part` is not given here: a nested phrase is given whole
    /// with [`Phrase::with_phrase`], which writes its index. A list (`Arg::Items`: the names of the parts held) is
    /// given here, its items each said alone and joined by the catalogue's form of a list.
    #[must_use]
    pub fn with(mut self, name: &str, value: Arg) -> Phrase {
        self.head.args.push(NamedArg { name: name.to_owned(), value });
        self
    }

    /// The phrase with a nested phrase as one more argument of its head.
    ///
    /// WIT has no recursive types, so a phrase travels flat: the head, then its parts, and `Arg::Part(i)` names
    /// `parts[i]`. The inner phrase's head and parts are appended after this phrase's parts and every index inside
    /// them is moved by the same offset, so each part still names only parts after itself, which is what the host
    /// checks (with a depth of at most 8).
    #[must_use]
    pub fn with_phrase(mut self, name: &str, inner: Phrase) -> Phrase {
        let base = index_of(self.parts.len());
        let shift = base.saturating_add(1);
        self.parts.push(rebased(inner.head, shift));
        self.parts.extend(inner.parts.into_iter().map(|part| rebased(part, shift)));
        self.head.args.push(NamedArg { name: name.to_owned(), value: Arg::Part(base) });
        self
    }
}

/// A position in a part list as the WIT index type. A list longer than `u32::MAX` parts cannot be written; the
/// largest index stands for it and the host refuses the phrase.
fn index_of(len: usize) -> u32 {
    u32::try_from(len).unwrap_or(u32::MAX)
}

/// A part whose `Arg::Part` indices are moved by `by`: the part was taken from the list of an inner phrase, whose
/// index 0 lands at `by` in the outer list.
fn rebased(part: PhrasePart, by: u32) -> PhrasePart {
    let args = part
        .args
        .into_iter()
        .map(|arg| NamedArg {
            name: arg.name,
            value: match arg.value {
                Arg::Part(index) => Arg::Part(index.saturating_add(by)),
                Arg::Count(n) => Arg::Count(n),
                Arg::Length(m) => Arg::Length(m),
                Arg::Angle(m) => Arg::Angle(m),
                Arg::Number(m) => Arg::Number(m),
                Arg::Text(t) => Arg::Text(t),
                Arg::Items(items) => Arg::Items(items.into_iter().map(|item| rebased_item(item, by)).collect()),
            },
        })
        .collect();
    PhrasePart { key: part.key, args }
}

/// An item of a list whose `ListItem::Part` index is moved by `by`, as [`rebased`] moves an argument.
fn rebased_item(item: ListItem, by: u32) -> ListItem {
    match item {
        ListItem::Part(index) => ListItem::Part(index.saturating_add(by)),
        other @ (ListItem::Count(_)
        | ListItem::Length(_)
        | ListItem::Angle(_)
        | ListItem::Number(_)
        | ListItem::Text(_)) => other,
    }
}

/// The phrase in the person's language, as the program would show it. A key with no entry renders as the key.
#[must_use]
pub fn say(phrase: &Phrase) -> String {
    door::say(phrase)
}

/// Whether the catalogue the key names has an entry for it.
#[must_use]
pub fn has(key: &MessageKey) -> Presence {
    door::has(key)
}

/// The language words are said in: `en`, `ru`, `kk`, ...
#[must_use]
pub fn language() -> String {
    door::language()
}
