//! How a key is written on screen. The settings and the catalogue keep the portable spelling (`Ctrl+Shift+W`,
//! "Copy (Ctrl+C)"): a profile means the same keys on every system and a sentence is translated once. Only what is
//! drawn follows the platform: on a Mac `Shift+Cmd+W`, or the four Apple symbols when the font that holds them is
//! loaded. The one job owned here is that rewrite; [`crate::Words`] applies it to every text it renders, so a key
//! inside a sentence changes with the key in the table and a Mac never shows both spellings at once.

use std::collections::BTreeSet;

/// How keys are written on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyStyle {
    /// As stored: `Ctrl+Shift+W`.
    Plain,
    /// A Mac with the font of the key symbols loaded: Control, Option, Shift, Command as Apple writes them, in
    /// Apple's order.
    MacSymbols,
    /// A Mac without that font: `Shift+Cmd+W`. Words where a glyph would be a box.
    MacWords,
}

impl KeyStyle {
    /// The style of the platform the program was built for, before the fonts are known: words on a Mac, the stored
    /// spelling elsewhere. The UI root moves a Mac to [`KeyStyle::MacSymbols`] once the symbol font is loaded.
    #[must_use]
    pub fn native() -> KeyStyle {
        if cfg!(target_os = "macos") { KeyStyle::MacWords } else { KeyStyle::Plain }
    }
}

/// A modifier as a Mac writes it, in Apple's order: Control, Option, Shift, Command.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum MacModifier {
    Control,
    Option,
    Shift,
    Command,
}

impl MacModifier {
    /// The modifier a stored word stands for. `Ctrl` in the stored form IS the command key (it is what the
    /// shortcuts of other systems press with Ctrl); `Control` is the Mac's own Control key; `Alt` is Option.
    fn of_stored(word: &str) -> Option<MacModifier> {
        match word {
            "Control" => Some(MacModifier::Control),
            "Alt" => Some(MacModifier::Option),
            "Shift" => Some(MacModifier::Shift),
            "Ctrl" => Some(MacModifier::Command),
            _ => None,
        }
    }

    /// The Apple symbol of the modifier: written as escapes, the glyphs are drawn only under
    /// [`KeyStyle::MacSymbols`], when the font that holds them is loaded.
    fn symbol(self) -> char {
        match self {
            MacModifier::Control => '\u{2303}',
            MacModifier::Option => '\u{2325}',
            MacModifier::Shift => '\u{21E7}',
            MacModifier::Command => '\u{2318}',
        }
    }

    /// The word of the modifier.
    fn word(self) -> &'static str {
        match self {
            MacModifier::Control => "Control",
            MacModifier::Option => "Option",
            MacModifier::Shift => "Shift",
            MacModifier::Command => "Cmd",
        }
    }
}

/// The stored modifier words that can start a key inside a sentence.
const STORED_MODIFIERS: [&str; 4] = ["Control+", "Ctrl+", "Shift+", "Alt+"];

/// The label of a stored key (`Ctrl+Shift+W`, or several joined by ` / `) in `style`.
pub(crate) fn key_label(stored: &str, style: KeyStyle) -> String {
    match style {
        KeyStyle::Plain => stored.to_owned(),
        KeyStyle::MacSymbols | KeyStyle::MacWords => {
            stored.split(" / ").map(|chord| mac_chord(chord, style)).collect::<Vec<_>>().join(" / ")
        }
    }
}

/// One stored chord in a Mac style.
fn mac_chord(chord: &str, style: KeyStyle) -> String {
    let mut words: Vec<&str> = chord.split('+').collect();
    let key = words.pop().unwrap_or_default();
    let mut modifiers = BTreeSet::new();
    let mut out = String::new();
    for word in words {
        if let Some(modifier) = MacModifier::of_stored(word) {
            modifiers.insert(modifier);
        } else {
            out.push_str(word);
            out.push('+');
        }
    }
    for modifier in modifiers {
        if style == KeyStyle::MacSymbols {
            out.push(modifier.symbol());
        } else {
            out.push_str(modifier.word());
            out.push('+');
        }
    }
    out.push_str(key);
    out
}

/// The keys inside a sentence written in `style`: "Copy (Ctrl+C)" is "Copy (Cmd+C)" on a Mac. A key is one or more
/// of `Control+`, `Ctrl+`, `Shift+`, `Alt+` at the start of a word and then a key name (`C`, `Enter`, `F5`); the
/// word "Ctrl" alone ("Ctrl combinations") is a word about the key and stays, and so does "C++".
pub(crate) fn keys_in_text(text: &str, style: KeyStyle) -> String {
    if style == KeyStyle::Plain || !text.contains('+') {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut previous: Option<char> = None;
    while let Some(c) = rest.chars().next() {
        let at_word_start = previous.is_none_or(|p| !p.is_alphanumeric());
        let key = if at_word_start { key_length(rest) } else { None };
        if let Some(length) = key {
            let (stored, after) = rest.split_at(length);
            out.push_str(&key_label(stored, style));
            previous = stored.chars().next_back();
            rest = after;
        } else {
            out.push(c);
            previous = Some(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

/// The length in bytes of a stored key at the start of `text`, if one stands there.
fn key_length(text: &str) -> Option<usize> {
    let mut used = 0;
    while let Some(modifier) = STORED_MODIFIERS.iter().find(|m| text.get(used..).is_some_and(|t| t.starts_with(**m))) {
        used += modifier.len();
    }
    if used == 0 {
        return None;
    }
    let name: usize = text.get(used..)?.chars().take_while(char::is_ascii_alphanumeric).map(char::len_utf8).sum();
    (name > 0).then_some(used + name)
}
