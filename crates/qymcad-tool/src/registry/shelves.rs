//! The program's own shelves a registry checks names against: the articles of the help it ships and the words of its
//! catalogue. One door for the program, which adds the plugins' beside them, and for the checks of every
//! workbench crate, which register against the real help and words.

use qymcad_help::HelpIndex;
use qymcad_phrase::{Key, LanguageCode, MessageKey};

use super::{ArticleRef, ArticleShelf, WordShelf};

/// THE HELP THE PROGRAM SHIPS, in English, as a shelf of articles; a plugin's article is not on it.
#[derive(Clone, Copy)]
pub struct BuiltinHelp<'a> {
    /// The help.
    pub help: &'a HelpIndex,
}

impl ArticleShelf for BuiltinHelp<'_> {
    fn has(&self, article: &ArticleRef) -> bool {
        match article {
            ArticleRef::Builtin(id) => {
                let english = self.help.language(&[LanguageCode::english()]);
                self.help.every_article(&english).iter().any(|entry| entry.id == *id)
            }
            ArticleRef::Plugin(_) => false,
        }
    }
}

/// THE WORDS OF THE PROGRAM as a shelf: a key of the program's own is asked of `holds` (the English catalogue,
/// `qymcad_words::Catalogue::holds_english`); a plugin's words are its own catalogue, registered with it and merged
/// after the registry is built, so its keys are taken as it gives them.
#[derive(Clone, Copy)]
pub struct WordsOf<'a> {
    /// Whether the program's catalogue holds a key.
    pub holds: &'a dyn Fn(&Key) -> bool,
}

impl WordShelf for WordsOf<'_> {
    fn has(&self, key: &MessageKey) -> bool {
        match key {
            MessageKey::Builtin(key) => (self.holds)(key),
            MessageKey::Plugin(_) => true,
        }
    }
}
