//! What the site answers and what it means: the record of the newest release, read tolerantly, and the comparison of
//! release tags by the date they carry.
//!
//! The record is filled in by hand on the site, not by the release run: a release nobody has announced does not exist
//! here, because when to tell people about a version is a person's decision, not a build's.

use serde_json::Value;

/// A release tag (`v0.2.0-dev.20260920`), or the version of a build that is not a release (`0.2.0`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ReleaseTag(String);

impl ReleaseTag {
    /// A tag as written.
    #[must_use]
    pub fn new(text: &str) -> ReleaseTag {
        ReleaseTag(text.trim().to_owned())
    }

    /// The tag text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The date inside the tag (`20260920`): the last run of exactly eight digits, so `0.1.0` alone gives none.
    ///
    /// Tags are ours to name and carry the day; the number rises whatever the channel is called (`dev` today, `alpha`
    /// later), so comparing versions is comparing one integer, with no reading of semantic-version rules.
    #[must_use]
    pub fn date(&self) -> Option<u32> {
        self.0
            .split(|c: char| !c.is_ascii_digit())
            .rfind(|run| run.len() == DATE_DIGITS)
            .and_then(|run| run.parse::<u32>().ok())
    }

    /// Whether this tag is newer than `ours`. Unreadable on either side is not newer: a build from a checkout has no
    /// date to compare, and a tag of a shape not seen before is never announced as an update.
    #[must_use]
    pub fn is_newer_than(&self, ours: &ReleaseTag) -> bool {
        let Some(theirs) = self.date() else { return false };
        let Some(mine) = ours.date() else { return false };
        theirs > mine
    }
}

/// The digits of a date inside a tag: `YYYYMMDD`.
const DATE_DIGITS: usize = 8;

/// Whether the person's version is one the site declared unfit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fitness {
    /// Nothing is declared against it, or what is declared cannot be read.
    Fit,
    /// It is below the version the site declared the first fit one.
    Unfit,
}

/// The record of the newest release. Every field but the tag and the page may be missing, and missing is the normal
/// case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Latest {
    /// The release tag.
    pub latest: ReleaseTag,
    /// The page a person is sent to.
    pub url: String,
    /// `YYYY-MM-DD`, shown beside the version.
    pub published: Option<String>,
    /// The first lines of what changed.
    pub notes: Option<String>,
    /// A free line for the day something has to be said besides a version number.
    pub notice: Option<String>,
    /// Every version below this tag is unfit: for the day a release turns out bad.
    pub broken_below: Option<ReleaseTag>,
}

impl Latest {
    /// Whether `ours` is declared unfit. An empty or unreadable mark is not unfit: what is not understood is not acted
    /// upon.
    #[must_use]
    pub fn fitness_of(&self, ours: &ReleaseTag) -> Fitness {
        let Some(first_fit) = self.broken_below.as_ref().and_then(ReleaseTag::date) else { return Fitness::Fit };
        let Some(mine) = ours.date() else { return Fitness::Fit };
        if mine < first_fit { Fitness::Unfit } else { Fitness::Fit }
    }
}

/// Why an answer of the site is not the record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnswerFault {
    /// Not JSON, or JSON that is not an object (an error page of HTML, an array).
    NotJson,
    /// No release tag.
    NoTag,
    /// No page to open.
    NoPage,
}

/// The record from the body of the answer.
///
/// The site is an ordinary web application and answers an error with a page of HTML; that is no reason to disturb
/// anybody, and it is refused here as not the record. An absent field, `null` and an empty or blank string are one
/// case: a field left empty in the form must not reach the window as a blank line.
///
/// # Errors
/// The [`AnswerFault`] of a body that is not the record.
pub fn parse(body: &str) -> Result<Latest, AnswerFault> {
    let value: Value = serde_json::from_str(body).map_err(|_| AnswerFault::NotJson)?;
    if !value.is_object() {
        return Err(AnswerFault::NotJson);
    }
    let text = |name: &str| -> Option<String> {
        let trimmed = value.get(name)?.as_str()?.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_owned())
    };
    let latest = text("latest").ok_or(AnswerFault::NoTag)?;
    let url = text("url").ok_or(AnswerFault::NoPage)?;
    Ok(Latest {
        latest: ReleaseTag::new(&latest),
        url,
        published: text("published"),
        notes: text("notes"),
        notice: text("notice"),
        broken_below: text("broken_below").map(|tag| ReleaseTag::new(&tag)),
    })
}
