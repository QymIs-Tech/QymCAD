//! The one search rule of every search box: the query is looked for in the name as it is shown, and, when the
//! interface is not English, in the English name besides. People remember words like `fillet` from other manuals and
//! type them into any interface; one way only: English typed into a Russian interface finds, Russian typed into an
//! English one does not. Commands, hotkeys, settings rows, parameters, the library, the tree, fonts, icons and the
//! help all ask [`crate::Words::matches`] or [`crate::Words::matches_text`].

/// What a person typed into a search box, as the search compares it: trimmed and in lower case. Never empty: an
/// empty box is "show everything", which the caller decides without asking for a match.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Query {
    text: String,
}

impl Query {
    /// The query of the typed text; none when only spaces were typed.
    #[must_use]
    pub fn new(typed: &str) -> Option<Query> {
        let text = typed.trim().to_lowercase();
        if text.is_empty() { None } else { Some(Query { text }) }
    }

    /// The query text, trimmed and in lower case.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }
}

/// In which form of the name the query was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// In the name as it is shown.
    InShownLanguage,
    /// In the English name; the shown one does not hold the query.
    InEnglish,
}

/// Where the query stands in a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Match {
    /// The byte offset of the query in the lower-cased form it was found in.
    pub start: usize,
    /// The form it was found in.
    pub found: Found,
}

/// The forms of a name a search looks at, for names that are not phrases (a help title read from its article).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Forms<'a> {
    /// The name as it is shown.
    pub shown: &'a str,
    /// The English name; none when there is none or the shown one is English.
    pub english: Option<&'a str>,
}

/// The rule: the shown form first, then the English one.
pub(crate) fn find(query: &Query, forms: &Forms<'_>) -> Option<Match> {
    if let Some(start) = forms.shown.to_lowercase().find(query.as_str()) {
        return Some(Match { start, found: Found::InShownLanguage });
    }
    let start = forms.english?.to_lowercase().find(query.as_str())?;
    Some(Match { start, found: Found::InEnglish })
}
