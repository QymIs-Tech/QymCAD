//! The name of a language: a validated code and the person's choice of one.
//!
//! The words, the help and the settings all name languages, so the type lives below all three. Which languages have
//! words is the catalogue's to say; this module only decides what a language code is and spells it one way.

use serde::de::{Error as _, Unexpected};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The tag of the reference language: every language is measured against it and a missing word falls back to it.
const ENGLISH: &str = "en";

/// The tag that names no language ("undetermined"): a machine that reports it has no language to follow.
const UNDETERMINED: &str = "und";

/// The code of a language: a BCP-47 tag (`en`, `ru`, `zh-CN`, `sr-Latn-RS`) in its canonical spelling, which is also
/// the name of the language's folder in the catalogue and in the help.
///
/// Built only by [`LanguageCode::parse`], so a code that names no language cannot exist; stored in settings as the
/// tag text.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LanguageCode {
    tag: String,
}

impl LanguageCode {
    /// The code of a tag in canonical spelling: `ru_RU`, `ru-ru` and `ru_RU.UTF-8` all give `ru-RU`. None for text
    /// that is not a language tag (an empty string, `C`, `und`, a subtag of the wrong shape).
    ///
    /// The spelling follows BCP-47: the language in lower case, a script in title case, a region in upper case,
    /// variants in lower case. A POSIX locale's encoding and modifier (`.UTF-8`, `@euro`) name no language and are
    /// dropped.
    #[must_use]
    pub fn parse(tag: &str) -> Option<LanguageCode> {
        let text = tag.trim();
        let text = text.split(['.', '@']).next().unwrap_or(text);
        let mut parts = text.split(['-', '_']);
        let language = parts.next().filter(|part| is_language(part))?.to_ascii_lowercase();
        if language == UNDETERMINED {
            return None;
        }
        let mut spelled = vec![language];
        let mut stage = Stage::Script;
        for part in parts {
            let found = subtag(part, stage)?;
            stage = found.next;
            spelled.push(found.written);
        }
        Some(LanguageCode { tag: spelled.join("-") })
    }

    /// English, the reference language.
    #[must_use]
    pub fn english() -> LanguageCode {
        LanguageCode { tag: ENGLISH.to_owned() }
    }

    /// The tag text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.tag
    }

    /// Whether this is English.
    #[must_use]
    pub fn is_english(&self) -> bool {
        self.tag == ENGLISH
    }

    /// The language without its script, region or variants: `ru` for `ru-RU`. A machine says `ru-RU` while the folder
    /// is `ru`; asking for the exact tag only would give a Russian machine an English interface.
    #[must_use]
    pub fn base(&self) -> LanguageCode {
        let base = self.tag.split('-').next().unwrap_or(&self.tag);
        LanguageCode { tag: base.to_owned() }
    }
}

/// Which subtag may come next: they stand in the order language, script, region, variants, and each may be absent.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    /// A script, a region or a variant.
    Script,
    /// A region or a variant.
    Region,
    /// Only variants.
    Variant,
}

/// A subtag after the language as it is written, and the stage that follows it.
struct Subtag {
    /// What may come after it.
    next: Stage,
    /// Its canonical spelling.
    written: String,
}

/// A language subtag: two, three or five to eight letters.
fn is_language(part: &str) -> bool {
    matches!(part.len(), 2 | 3 | 5..=8) && part.bytes().all(|byte| byte.is_ascii_alphabetic())
}

/// A subtag after the language, in its canonical spelling, and the stage that follows it; none for a subtag that
/// fits nowhere at this stage.
fn subtag(part: &str, stage: Stage) -> Option<Subtag> {
    let letters = part.bytes().all(|byte| byte.is_ascii_alphabetic());
    let digits = part.bytes().all(|byte| byte.is_ascii_digit());
    let alphanumeric = part.bytes().all(|byte| byte.is_ascii_alphanumeric());
    if stage == Stage::Script && part.len() == 4 && letters {
        let mut chars = part.chars();
        let first = chars.next()?.to_ascii_uppercase();
        let rest = chars.as_str().to_ascii_lowercase();
        return Some(Subtag { next: Stage::Region, written: format!("{first}{rest}") });
    }
    if stage <= Stage::Region && ((part.len() == 2 && letters) || (part.len() == 3 && digits)) {
        return Some(Subtag { next: Stage::Variant, written: part.to_ascii_uppercase() });
    }
    let variant = (5..=8).contains(&part.len()) || (part.len() == 4 && part.starts_with(|c: char| c.is_ascii_digit()));
    (variant && alphanumeric).then(|| Subtag { next: Stage::Variant, written: part.to_ascii_lowercase() })
}

impl Serialize for LanguageCode {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.tag)
    }
}

impl<'de> Deserialize<'de> for LanguageCode {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<LanguageCode, D::Error> {
        let tag = String::deserialize(deserializer)?;
        LanguageCode::parse(&tag).ok_or_else(|| D::Error::invalid_value(Unexpected::Str(&tag), &"a language tag"))
    }
}

/// The language a person chose for the interface or the help.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LanguageChoice {
    /// The language of the machine, when there are words in it; English otherwise.
    #[default]
    FollowSystem,
    /// This language. A code without words (a setting from another build) speaks English rather than leaving the
    /// interface without words.
    Chosen(LanguageCode),
}
