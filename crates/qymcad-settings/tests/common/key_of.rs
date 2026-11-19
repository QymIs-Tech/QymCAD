//! The catalogue key a note of the settings is said with.

use qymcad_phrase::{Key, MessageKey, Phrase};

/// The key of `phrase`, a key of the program's own catalogue.
pub(crate) fn key_of(phrase: &Phrase) -> Key {
    let MessageKey::Builtin(key) = phrase.key else { panic!("a plugin key") };
    key
}
