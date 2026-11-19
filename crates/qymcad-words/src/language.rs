//! The locale of the machine and the languages of the catalogue as a menu lists them. What a language code is lives in
//! `qymcad-phrase` ([`LanguageCode`]); choosing one among those the catalogue holds is
//! [`crate::Catalogue::resolve`].

use qymcad_phrase::LanguageCode;

/// The locale the machine reports, read once at start; a headless run stands in a locale of its own so the words a
/// check looks for do not change with the machine it runs on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemLocale {
    tag: Option<String>,
}

impl SystemLocale {
    /// The locale this machine reports; none when it reports nothing.
    #[must_use]
    pub fn of_this_machine() -> SystemLocale {
        SystemLocale { tag: sys_locale::get_locale() }
    }

    /// A machine set to `tag` (`ru-RU`, `en`), for runs that must not depend on the machine they run on.
    #[must_use]
    pub fn stand_in(tag: &str) -> SystemLocale {
        SystemLocale { tag: Some(tag.to_owned()) }
    }

    /// The language the locale names, if it names one.
    #[must_use]
    pub fn language(&self) -> Option<LanguageCode> {
        self.tag.as_deref().and_then(LanguageCode::parse)
    }
}

/// A language of the catalogue as a menu lists it: the code and the language's own name ("Deutsch", not "German"),
/// taken from the key `language-name` in that very language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanguageEntry {
    /// The code.
    pub code: LanguageCode,
    /// The name of the language in itself; the code when the language lacks the key.
    pub self_name: String,
}
