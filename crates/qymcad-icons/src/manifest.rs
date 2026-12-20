//! The manifest of an icon theme: its id, name, version, author, licence, description and their translations.
//!
//! A manifest is validated when it is made, read or packaged, by one function: the id cannot escape a folder or carry
//! upper case, a name is one line, no field carries control characters or stacked combining marks (text that
//! distorts the layout of every list it is shown in), and every field has a length limit.

use std::collections::BTreeMap;

use qymcad_home::{ResourceId, RonPlaced, RonWrong, ron_text};
use qymcad_phrase::{Arg, Key, Phrase, Said, Tone, key};
use serde::{Deserialize, Serialize};
use unic_langid::LanguageIdentifier;

/// The longest id.
pub const MAX_ID_CHARS: usize = 64;
/// The longest name.
pub const MAX_NAME_CHARS: usize = 64;
/// The longest version.
pub const MAX_VERSION_CHARS: usize = 32;
/// The longest author.
pub const MAX_AUTHOR_CHARS: usize = 64;
/// The longest licence.
pub const MAX_LICENSE_CHARS: usize = 64;
/// The longest description.
pub const MAX_DESCRIPTION_CHARS: usize = 512;
/// The most translations.
pub const MAX_TRANSLATIONS: usize = 32;
/// The longest language tag of a translation.
pub const MAX_LOCALE_CHARS: usize = 16;
/// The most combining marks in a row: a third is stacked text, not a script.
const MAX_MARKS_IN_A_ROW: usize = 2;

/// A theme's name and description in one language.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeText {
    /// The name.
    #[serde(default)]
    pub name: String,
    /// The description.
    #[serde(default)]
    pub description: String,
}

/// The fields of a manifest before they are checked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ManifestFields {
    /// The id: lower-case ASCII letters, digits, `-` and `_`, starting and ending with a letter or digit.
    pub id: String,
    /// The name.
    pub name: String,
    /// The version.
    pub version: String,
    /// The author.
    pub author: String,
    /// The licence.
    pub license: String,
    /// The description.
    pub description: String,
    /// Names and descriptions by language tag.
    pub translations: BTreeMap<String, ThemeText>,
}

/// The kind of package, written in every manifest so a future package kind is told apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum PackageType {
    #[default]
    IconTheme,
}

/// The file shape of a manifest.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ManifestFile {
    #[serde(default)]
    package_type: PackageType,
    id: String,
    name: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    license: String,
    #[serde(default)]
    description: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    translations: BTreeMap<String, ThemeText>,
}

/// A checked manifest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconManifest {
    fields: ManifestFields,
    /// The id, as the resource shelf knows the theme; made from `fields.id` once it passed the id rule.
    resource: ResourceId,
}

/// A field of a manifest, as a problem names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ManifestField {
    /// The id.
    Id,
    /// The name.
    Name,
    /// The version.
    Version,
    /// The author.
    Author,
    /// The licence.
    License,
    /// The description.
    Description,
}

impl ManifestField {
    /// The catalogue key of the field's caption.
    #[must_use]
    pub const fn key(self) -> Key {
        match self {
            ManifestField::Id => key!("icontheme-packager-field-id"),
            ManifestField::Name => key!("icontheme-packager-field-name"),
            ManifestField::Version => key!("icontheme-packager-field-version"),
            ManifestField::Author => key!("icontheme-packager-field-author"),
            ManifestField::License => key!("icontheme-packager-field-license"),
            ManifestField::Description => key!("icontheme-packager-field-desc"),
        }
    }
}

/// Why a manifest is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ManifestProblem {
    /// The text is not a manifest in RON.
    NotRon {
        /// The line, from 1.
        line: usize,
        /// The column, from 1.
        column: usize,
        /// What is wrong there.
        wrong: RonWrong,
    },
    /// A required field is empty.
    Empty {
        /// Which.
        field: ManifestField,
    },
    /// A field is longer than its limit.
    TooLong {
        /// Which.
        field: ManifestField,
        /// The translation it is in, or none for the manifest's own.
        locale: Option<String>,
        /// The limit in characters.
        limit: usize,
    },
    /// The id has a character outside its rule.
    IdCharacters,
    /// A field carries a line break or a control character.
    ControlCharacters {
        /// Which.
        field: ManifestField,
        /// The translation it is in.
        locale: Option<String>,
    },
    /// A field carries stacked combining marks.
    StackedMarks {
        /// Which.
        field: ManifestField,
        /// The translation it is in.
        locale: Option<String>,
    },
    /// More translations than allowed.
    TooManyTranslations {
        /// The limit.
        limit: usize,
    },
    /// A translation's tag is not a language tag.
    BadLocale {
        /// The tag as written.
        tag: String,
    },
    /// The manifest could not be written as text.
    NotWritten,
}

impl ManifestProblem {
    /// The catalogue key of the problem.
    #[must_use]
    pub const fn key(&self) -> Key {
        match self {
            ManifestProblem::NotRon { .. } => key!("icon-manifest-not-ron"),
            ManifestProblem::Empty { .. } => key!("icon-manifest-empty"),
            ManifestProblem::TooLong { .. } => key!("icon-manifest-too-long"),
            ManifestProblem::IdCharacters => key!("icon-manifest-id-characters"),
            ManifestProblem::ControlCharacters { .. } => key!("icon-manifest-control-characters"),
            ManifestProblem::StackedMarks { .. } => key!("icon-manifest-stacked-marks"),
            ManifestProblem::TooManyTranslations { .. } => key!("icon-manifest-too-many-translations"),
            ManifestProblem::BadLocale { .. } => key!("icon-manifest-bad-locale"),
            ManifestProblem::NotWritten => key!("icon-manifest-not-written"),
        }
    }
}

/// The phrase of a field caption.
fn field(field: ManifestField) -> Arg {
    Arg::Phrase(Box::new(Phrase::new(field.key())))
}

/// The phrase with the translation's tag, when the problem is in one.
fn in_locale(phrase: Phrase, locale: Option<&String>) -> Phrase {
    phrase.with("locale", Arg::Text(locale.cloned().unwrap_or_default()))
}

impl Said for ManifestProblem {
    fn phrase(&self) -> Phrase {
        let phrase = Phrase::new(self.key());
        match self {
            ManifestProblem::NotRon { line, column, wrong } => {
                phrase.with("line", Arg::count(*line)).with("column", Arg::count(*column)).with("wrong", wrong.said())
            }
            ManifestProblem::Empty { field: which } => phrase.with("field", field(*which)),
            ManifestProblem::TooLong { field: which, locale, limit } => {
                in_locale(phrase.with("field", field(*which)).with("limit", Arg::count(*limit)), locale.as_ref())
            }
            ManifestProblem::ControlCharacters { field: which, locale }
            | ManifestProblem::StackedMarks { field: which, locale } => {
                in_locale(phrase.with("field", field(*which)), locale.as_ref())
            }
            ManifestProblem::TooManyTranslations { limit } => phrase.with("limit", Arg::count(*limit)),
            ManifestProblem::BadLocale { tag } => phrase.with("tag", Arg::Text(tag.clone())),
            ManifestProblem::IdCharacters | ManifestProblem::NotWritten => phrase,
        }
    }

    fn tone(&self) -> Tone {
        match self {
            ManifestProblem::NotWritten => Tone::Error,
            ManifestProblem::NotRon { .. }
            | ManifestProblem::Empty { .. }
            | ManifestProblem::TooLong { .. }
            | ManifestProblem::IdCharacters
            | ManifestProblem::ControlCharacters { .. }
            | ManifestProblem::StackedMarks { .. }
            | ManifestProblem::TooManyTranslations { .. }
            | ManifestProblem::BadLocale { .. } => Tone::Refusal,
        }
    }
}

/// Whether a character is a combining diacritical or enclosing mark.
fn is_mark(c: char) -> bool {
    matches!(
        c,
        '\u{0300}'..='\u{036F}'
            | '\u{0483}'..='\u{0489}'
            | '\u{0591}'..='\u{05BD}'
            | '\u{05BF}'
            | '\u{05C1}'..='\u{05C2}'
            | '\u{05C4}'..='\u{05C5}'
            | '\u{05C7}'
            | '\u{0610}'..='\u{061A}'
            | '\u{064B}'..='\u{065F}'
            | '\u{0670}'
            | '\u{06D6}'..='\u{06DC}'
            | '\u{06DF}'..='\u{06E4}'
            | '\u{06E7}'..='\u{06E8}'
            | '\u{06EA}'..='\u{06ED}'
            | '\u{0711}'
            | '\u{0730}'..='\u{074A}'
            | '\u{07A6}'..='\u{07B0}'
            | '\u{07EB}'..='\u{07F3}'
            | '\u{0816}'..='\u{0819}'
            | '\u{081B}'..='\u{0823}'
            | '\u{0825}'..='\u{0827}'
            | '\u{0829}'..='\u{082D}'
            | '\u{0859}'..='\u{085B}'
            | '\u{08D3}'..='\u{08E1}'
            | '\u{08E3}'..='\u{0903}'
            | '\u{093A}'..='\u{094F}'
            | '\u{0951}'..='\u{0957}'
            | '\u{0962}'..='\u{0963}'
            | '\u{1AB0}'..='\u{1AFF}'
            | '\u{1DC0}'..='\u{1DFF}'
            | '\u{20D0}'..='\u{20FF}'
            | '\u{FE20}'..='\u{FE2F}'
    )
}

/// Whether a text stacks combining marks: one first, more than two in a row, or marks over a third of four or more
/// characters.
fn stacks_marks(text: &str) -> bool {
    let mut in_a_row = 0usize;
    let mut marks = 0usize;
    let mut total = 0usize;
    for (index, c) in text.chars().enumerate() {
        total += 1;
        if is_mark(c) {
            if index == 0 {
                return true;
            }
            in_a_row += 1;
            marks += 1;
            if in_a_row > MAX_MARKS_IN_A_ROW {
                return true;
            }
        } else {
            in_a_row = 0;
        }
    }
    total >= 4 && marks * 3 > total
}

/// The line rule of a field: whether line breaks are allowed in it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lines {
    One,
    Many,
}

/// The checks every free-text field shares.
fn text_rules(text: &str, rule: TextRule<'_>) -> Result<(), ManifestProblem> {
    let locale = rule.locale.map(str::to_owned);
    if text.chars().count() > rule.limit {
        return Err(ManifestProblem::TooLong { field: rule.field, locale, limit: rule.limit });
    }
    let bad = |c: char| match rule.lines {
        Lines::One => c.is_control(),
        Lines::Many => c.is_control() && !matches!(c, '\n' | '\r' | '\t'),
    };
    if text.chars().any(bad) {
        return Err(ManifestProblem::ControlCharacters { field: rule.field, locale });
    }
    if stacks_marks(text) {
        return Err(ManifestProblem::StackedMarks { field: rule.field, locale });
    }
    Ok(())
}

/// What a free-text field is checked against.
#[derive(Clone, Copy)]
struct TextRule<'a> {
    field: ManifestField,
    limit: usize,
    lines: Lines,
    locale: Option<&'a str>,
}

/// The language tags to look a text up by, most specific first: `pt-BR`, then `pt`.
fn fallbacks(language: &str) -> Vec<String> {
    let Ok(tag) = language.parse::<LanguageIdentifier>() else { return Vec::new() };
    let exact = tag.to_string();
    let primary = tag.language.to_string();
    if exact == primary { vec![exact] } else { vec![exact, primary] }
}

/// The id of a manifest checked: not empty, not too long, lower-case letters and digits with `-` and `_` inside.
fn checked_id(id: &str) -> Result<ResourceId, ManifestProblem> {
    if id.is_empty() {
        return Err(ManifestProblem::Empty { field: ManifestField::Id });
    }
    if id.chars().count() > MAX_ID_CHARS {
        return Err(ManifestProblem::TooLong { field: ManifestField::Id, locale: None, limit: MAX_ID_CHARS });
    }
    let edge = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    let inner = |c: char| edge(c) || c == '-' || c == '_';
    if !id.starts_with(edge) || !id.ends_with(edge) || !id.chars().all(inner) {
        return Err(ManifestProblem::IdCharacters);
    }
    ResourceId::new(id).ok_or(ManifestProblem::IdCharacters)
}

/// The rule of a text of one line of `field`, at most `limit` characters.
fn one_line(field: ManifestField, limit: usize) -> TextRule<'static> {
    TextRule { field, limit, lines: Lines::One, locale: None }
}

/// The rule of the description: many lines, at most [`MAX_DESCRIPTION_CHARS`].
fn description_rule() -> TextRule<'static> {
    TextRule { lines: Lines::Many, ..one_line(ManifestField::Description, MAX_DESCRIPTION_CHARS) }
}

/// The texts of the manifest checked: a name, then each text within its rule.
fn texts_checked(fields: &ManifestFields) -> Result<(), ManifestProblem> {
    if fields.name.trim().is_empty() {
        return Err(ManifestProblem::Empty { field: ManifestField::Name });
    }
    text_rules(&fields.name, one_line(ManifestField::Name, MAX_NAME_CHARS))?;
    text_rules(&fields.version, one_line(ManifestField::Version, MAX_VERSION_CHARS))?;
    text_rules(&fields.author, one_line(ManifestField::Author, MAX_AUTHOR_CHARS))?;
    text_rules(&fields.license, one_line(ManifestField::License, MAX_LICENSE_CHARS))?;
    text_rules(&fields.description, description_rule())
}

/// The translations checked: not too many, each of a language tag, its name and description within their rules.
fn translations_checked(fields: &ManifestFields) -> Result<(), ManifestProblem> {
    if fields.translations.len() > MAX_TRANSLATIONS {
        return Err(ManifestProblem::TooManyTranslations { limit: MAX_TRANSLATIONS });
    }
    for (tag, text) in &fields.translations {
        if tag.chars().count() > MAX_LOCALE_CHARS || tag.parse::<LanguageIdentifier>().is_err() {
            return Err(ManifestProblem::BadLocale { tag: tag.clone() });
        }
        let locale = Some(tag.as_str());
        text_rules(&text.name, TextRule { locale, ..one_line(ManifestField::Name, MAX_NAME_CHARS) })?;
        text_rules(&text.description, TextRule { locale, ..description_rule() })?;
    }
    Ok(())
}

impl IconManifest {
    /// A manifest from its fields, checked.
    ///
    /// # Errors
    /// The first [`ManifestProblem`] of the fields.
    pub fn new(fields: ManifestFields) -> Result<IconManifest, ManifestProblem> {
        let resource = checked_id(&fields.id)?;
        texts_checked(&fields)?;
        translations_checked(&fields)?;
        Ok(IconManifest { fields, resource })
    }

    /// A manifest from the text of `manifest.ron`, checked.
    ///
    /// # Errors
    /// [`ManifestProblem::NotRon`] for text that is not a manifest, or the first problem of its fields.
    pub fn parse(text: &str) -> Result<IconManifest, ManifestProblem> {
        let file: ManifestFile = ron_text(text)
            .map_err(|RonPlaced { line, column, wrong }| ManifestProblem::NotRon { line, column, wrong })?;
        IconManifest::new(ManifestFields {
            id: file.id,
            name: file.name,
            version: file.version,
            author: file.author,
            license: file.license,
            description: file.description,
            translations: file.translations,
        })
    }

    /// The text of `manifest.ron`.
    ///
    /// # Errors
    /// [`ManifestProblem::NotWritten`] when the fields cannot be written as RON.
    pub fn to_ron(&self) -> Result<String, ManifestProblem> {
        let fields = self.fields.clone();
        let file = ManifestFile {
            package_type: PackageType::IconTheme,
            id: fields.id,
            name: fields.name,
            version: fields.version,
            author: fields.author,
            license: fields.license,
            description: fields.description,
            translations: fields.translations,
        };
        ron::ser::to_string_pretty(&file, ron::ser::PrettyConfig::default()).map_err(|_| ManifestProblem::NotWritten)
    }

    /// The checked fields.
    #[must_use]
    pub fn fields(&self) -> &ManifestFields {
        &self.fields
    }

    /// The id.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.fields.id
    }

    /// The id as the resource shelf and the settings hold it.
    #[must_use]
    pub fn resource_id(&self) -> &ResourceId {
        &self.resource
    }

    /// The name in a language (`ru`, `pt-BR`): the exact tag, then its primary language, then the manifest's own.
    #[must_use]
    pub fn name_in(&self, language: &str) -> &str {
        self.translated(language, |text| &text.name).unwrap_or(&self.fields.name)
    }

    /// The description in a language, by the same fallback as [`IconManifest::name_in`].
    #[must_use]
    pub fn description_in(&self, language: &str) -> &str {
        self.translated(language, |text| &text.description).unwrap_or(&self.fields.description)
    }

    /// A non-blank translated field, by the fallback chain of the language.
    fn translated(&self, language: &str, pick: impl Fn(&ThemeText) -> &String) -> Option<&str> {
        fallbacks(language).iter().find_map(|tag| {
            self.fields.translations.get(tag).map(&pick).filter(|text| !text.trim().is_empty()).map(String::as_str)
        })
    }
}

/// A localised document of a theme, by the stem of its file name.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DocStem {
    /// `README.<tag>.md`.
    Readme,
    /// `description.<tag>.md`.
    Description,
}

/// The language tag of a file name `<stem>.<tag>.md` (`README.ru.md`), or none.
pub(crate) fn localised_tag(name: &str, stem: DocStem) -> Option<&str> {
    let stem = match stem {
        DocStem::Readme => "README",
        DocStem::Description => "description",
    };
    let tag = name.strip_prefix(stem)?.strip_prefix('.')?.strip_suffix(".md")?;
    tag.parse::<LanguageIdentifier>().ok().map(|_| tag)
}

/// The tags to look a localised file up by, most specific first.
pub(crate) fn language_fallbacks(language: &str) -> Vec<String> {
    fallbacks(language)
}
