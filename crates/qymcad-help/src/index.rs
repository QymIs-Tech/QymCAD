//! The index of the help: every article of every language and every picture, with one fallback rule for the text,
//! the title, the contents and the search. The one job owned here is finding an article; parsing it is
//! [`crate::parse`].
//!
//! One source, two shop windows: the same files `docs/help/<language>/**.md` go into the program and onto the site, so
//! the address of an article on the site is derived from its id and kept nowhere. An article a language lacks is
//! taken from English and marked so, everywhere alike: what F1 reaches is also in the contents and the search.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::Path;

use include_dir::{Dir, include_dir};
use qymcad_phrase::{LanguageCode, MessageKey};

use crate::{ArticleId, Block, ImagePath, SectionId, WorkbenchHelp, parse};

/// The help of the repository, read from the source tree at build time: the folder the authors edit, not a copy.
static EMBEDDED: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/../../docs/help");

/// The reference language of the help: every article exists in it, and every other language falls back to it.
const ENGLISH: &str = "en";

/// Where the help lives on the site; an article is at `<SITE>/<language>/<article id>`.
const SITE: &str = "https://cad.qymis.tech/help";

/// The file of a language folder that makes it a language of the help. A folder without it (`img`) is not one.
const LANGUAGE_MARK: &str = "index";

/// One file of the help folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelpFile {
    /// The path inside the help folder, parts joined by `/` (`en/part/08-hole.md`, `img/part-hole.png`).
    pub path: String,
    /// The bytes.
    pub bytes: Cow<'static, [u8]>,
}

/// A language the help is written in, as the index chose it: always one the index holds, English at least.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HelpLanguage {
    code: LanguageCode,
}

impl HelpLanguage {
    /// The folder name of the language (`en`, `ru`).
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.code.as_str()
    }

    /// The code of the language.
    #[must_use]
    pub fn code(&self) -> &LanguageCode {
        &self.code
    }
}

/// Whether an article is written in the language it is shown for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    /// Written in that language.
    Own,
    /// Missing in that language and shown in English; the window marks it so.
    FromEnglish,
}

/// An article as the contents and the search list it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArticleEntry {
    /// The article.
    pub id: ArticleId,
    /// Its title: the first `# ` line of the text shown; the id when it has none, so a row is never silently empty.
    pub title: String,
    /// The language it is shown in.
    pub presence: Presence,
}

/// An article to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Article<'a> {
    /// What it is.
    pub entry: ArticleEntry,
    /// Its text.
    pub markdown: &'a str,
}

impl Article<'_> {
    /// The blocks of the text.
    #[must_use]
    pub fn blocks(&self) -> Vec<Block> {
        parse(self.markdown)
    }
}

/// A section of the contents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelpSection {
    /// The section.
    pub id: SectionId,
    /// The key of its title, as its workbench registered it.
    pub title: MessageKey,
    /// Its articles: the overview first, then by name (names carry their order: `01-...`).
    pub articles: Vec<ArticleEntry>,
}

/// The contents of the help in one language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelpContents {
    /// The articles at the root of the language, the overview first.
    pub root: Vec<ArticleEntry>,
    /// The registered sections that have articles, in their registered order.
    pub sections: Vec<HelpSection>,
}

/// A picture to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Image<'a> {
    /// One picture.
    Still {
        /// The bytes of the file.
        bytes: &'a [u8],
    },
    /// An animation: the frames of a folder (`00.png`, `01.png`, ...) in the order of their names, shown one after
    /// another by the window.
    Frames {
        /// The bytes of each frame.
        frames: Vec<&'a [u8]>,
    },
}

/// The forms of a title or a text a search looks at: as shown, and in English when the shown one is not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchForms<'a> {
    /// As shown.
    pub shown: &'a str,
    /// In English; none when the shown form is English or the article has no English text.
    pub english: Option<&'a str>,
}

/// The address of an article on the site.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteUrl {
    url: String,
}

impl SiteUrl {
    /// The address text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.url
    }
}

/// Where an article file stands: its language folder and its id.
struct Placed {
    language: String,
    id: ArticleId,
}

/// An article found for a language: its text and whether it is the language's own.
struct Found<'a> {
    markdown: &'a str,
    presence: Presence,
}

/// Every article and every picture of the help.
pub struct HelpIndex {
    articles: BTreeMap<String, BTreeMap<ArticleId, Cow<'static, str>>>,
    pictures: BTreeMap<String, Cow<'static, [u8]>>,
    unread: Vec<String>,
}

impl HelpIndex {
    /// The help baked into the binary.
    #[must_use]
    pub fn embedded() -> HelpIndex {
        let mut files = Vec::new();
        collect(&EMBEDDED, &mut files);
        HelpIndex::from_files(files)
    }

    /// The help of the given files: `<language>/<article id>.md` for an article, anything else for a picture.
    /// A language is a folder with an `index.md`.
    #[must_use]
    pub fn from_files(files: Vec<HelpFile>) -> HelpIndex {
        let mut articles: BTreeMap<String, BTreeMap<ArticleId, Cow<'static, str>>> = BTreeMap::new();
        let mut pictures = BTreeMap::new();
        let mut unread = Vec::new();
        for file in files {
            let Some(stem) = file.path.strip_suffix(".md") else {
                pictures.insert(file.path, file.bytes);
                continue;
            };
            let place = stem
                .split_once('/')
                .and_then(|(language, id)| Some(Placed { language: language.to_owned(), id: ArticleId::new(id)? }));
            let text = text_of(file.bytes);
            if let Some(place) = place
                && let Some(text) = text
            {
                articles.entry(place.language).or_default().insert(place.id, text);
            } else {
                unread.push(file.path);
            }
        }
        let mark = ArticleId::new(LANGUAGE_MARK);
        articles.retain(|_, ids| mark.as_ref().is_some_and(|mark| ids.contains_key(mark)));
        HelpIndex { articles, pictures, unread }
    }

    /// The paths of the `.md` files that are not articles: not UTF-8, or named outside the [`ArticleId`] rule. The
    /// contract test asks for none.
    #[must_use]
    pub fn unread(&self) -> &[String] {
        &self.unread
    }

    /// The languages of the help.
    #[must_use]
    pub fn languages(&self) -> Vec<HelpLanguage> {
        self.articles
            .keys()
            .filter_map(|folder| LanguageCode::parse(folder))
            .map(|code| HelpLanguage { code })
            .collect()
    }

    /// The language to show the help in: the first wish (the one picked for the help, then the interface language)
    /// the help is written in, by exact code or by its base language; English otherwise. An incomplete translation of
    /// the help is the norm for a contribution and leaves nobody without text.
    #[must_use]
    pub fn language(&self, wishes: &[LanguageCode]) -> HelpLanguage {
        let code = wishes
            .iter()
            .find_map(|wish| {
                [wish.clone(), wish.base()].into_iter().find(|code| self.articles.contains_key(code.as_str()))
            })
            .unwrap_or_else(LanguageCode::english);
        HelpLanguage { code }
    }

    /// The contents in `language`: the root articles and the registered sections. A folder no workbench registered
    /// is absent, whatever its files.
    #[must_use]
    pub fn contents(&self, language: &HelpLanguage, sections: &[WorkbenchHelp]) -> HelpContents {
        let all = self.every_article(language);
        let mut root: Vec<ArticleEntry> = all.iter().filter(|entry| entry.id.section().is_none()).cloned().collect();
        overview_first(&mut root);
        let mut registered: Vec<&WorkbenchHelp> = sections.iter().collect();
        registered.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.section.cmp(&b.section)));
        let sections = registered
            .into_iter()
            .filter_map(|help| {
                let mut articles: Vec<ArticleEntry> =
                    all.iter().filter(|entry| entry.id.section().as_ref() == Some(&help.section)).cloned().collect();
                overview_first(&mut articles);
                (!articles.is_empty()).then(|| HelpSection {
                    id: help.section.clone(),
                    title: help.title.clone(),
                    articles,
                })
            })
            .collect();
        HelpContents { root, sections }
    }

    /// An article in `language`, from English when the language lacks it; none when it does not exist or its
    /// section is not registered.
    #[must_use]
    pub fn article(&self, language: &HelpLanguage, id: &ArticleId, sections: &[WorkbenchHelp]) -> Option<Article<'_>> {
        if !shown(id, sections) {
            return None;
        }
        let found = self.find(language, id)?;
        Some(Article { entry: entry(id, &found), markdown: found.markdown })
    }

    /// Every article in `language`, English ones it lacks included, whatever the sections: for the checks that every
    /// command's article exists.
    #[must_use]
    pub fn every_article(&self, language: &HelpLanguage) -> Vec<ArticleEntry> {
        let own = self.articles.get(language.as_str());
        let english = self.articles.get(ENGLISH);
        let mut ids: Vec<&ArticleId> = own.into_iter().chain(english).flat_map(BTreeMap::keys).collect();
        ids.sort();
        ids.dedup();
        ids.into_iter().filter_map(|id| self.find(language, id).map(|found| entry(id, &found))).collect()
    }

    /// The articles of the registered sections where `hit` finds the query: those whose title holds it first, then
    /// those whose text does. Each is asked in `language` and in English, so the rule of every search box (the shown
    /// language, then English) is the caller's one function.
    #[must_use]
    pub fn search(
        &self,
        language: &HelpLanguage,
        sections: &[WorkbenchHelp],
        hit: &dyn Fn(&SearchForms<'_>) -> bool,
    ) -> Vec<ArticleEntry> {
        let contents = self.contents(language, sections);
        let listed = contents.root.into_iter().chain(contents.sections.into_iter().flat_map(|s| s.articles));
        let mut by_title = Vec::new();
        let mut by_text = Vec::new();
        for entry in listed {
            let Some(found) = self.find(language, &entry.id) else { continue };
            let english = if language.as_str() == ENGLISH { None } else { self.text(ENGLISH, &entry.id) };
            let english_title = english.and_then(title_of);
            if hit(&SearchForms { shown: &entry.title, english: english_title }) {
                by_title.push(entry);
            } else if hit(&SearchForms { shown: found.markdown, english }) {
                by_text.push(entry);
            }
        }
        by_title.extend(by_text);
        by_title
    }

    /// A picture or an animation; none when the path names neither.
    #[must_use]
    pub fn image(&self, path: &ImagePath) -> Option<Image<'_>> {
        if let Some(bytes) = self.pictures.get(path.as_str()) {
            return Some(Image::Still { bytes });
        }
        let folder = format!("{}/", path.as_str());
        let frames: Vec<&[u8]> = self
            .pictures
            .range(folder.clone()..)
            .take_while(|(name, _)| name.starts_with(&folder))
            .filter(|(name, _)| {
                name.get(folder.len()..).is_some_and(|rest| {
                    !rest.contains('/')
                        && Path::new(rest).extension().is_some_and(|extension| extension.eq_ignore_ascii_case("png"))
                })
            })
            .map(|(_, bytes)| bytes.as_ref())
            .collect();
        (!frames.is_empty()).then_some(Image::Frames { frames })
    }

    /// Every picture an article can name: a file directly in a picture folder (`img/part-hole.png`) is a still, a
    /// folder of frames one level down (`img/part-fillet`) is an animation. For the check that every picture is used.
    #[must_use]
    pub fn images(&self) -> Vec<ImagePath> {
        let mut out: Vec<ImagePath> = self
            .pictures
            .keys()
            .filter_map(|name| {
                let parts: Vec<&str> = name.split('/').collect();
                match parts.len() {
                    0..=2 => ImagePath::new(name),
                    _ => ImagePath::new(&parts.get(..2)?.join("/")),
                }
            })
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// The address of the article on the site, in `language` when the language has it, in English otherwise: the
    /// site holds the same files.
    #[must_use]
    pub fn site_url(&self, language: &HelpLanguage, id: &ArticleId) -> SiteUrl {
        let own = self.articles.get(language.as_str()).is_some_and(|ids| ids.contains_key(id));
        let code = if own { language.as_str() } else { ENGLISH };
        SiteUrl { url: format!("{SITE}/{code}/{}", id.as_str()) }
    }

    /// The text of an article in `language`, else in English.
    fn find(&self, language: &HelpLanguage, id: &ArticleId) -> Option<Found<'_>> {
        if let Some(markdown) = self.text(language.as_str(), id) {
            return Some(Found { markdown, presence: Presence::Own });
        }
        self.text(ENGLISH, id).map(|markdown| Found { markdown, presence: Presence::FromEnglish })
    }

    /// The text of an article in the language folder `code` only.
    fn text(&self, code: &str, id: &ArticleId) -> Option<&str> {
        self.articles.get(code).and_then(|ids| ids.get(id)).map(Cow::as_ref)
    }
}

/// True when the article is shown with these sections registered: a root article always, a section's article when
/// its section is registered.
fn shown(id: &ArticleId, sections: &[WorkbenchHelp]) -> bool {
    id.section().is_none_or(|section| sections.iter().any(|help| help.section == section))
}

/// The entry of a found article.
fn entry(id: &ArticleId, found: &Found<'_>) -> ArticleEntry {
    ArticleEntry {
        id: id.clone(),
        title: title_of(found.markdown).map_or_else(|| id.as_str().to_owned(), str::to_owned),
        presence: found.presence,
    }
}

/// The title of an article: its first `# ` line. Taken from the article itself, so no list of names is kept apart
/// from the files to drift from them.
fn title_of(markdown: &str) -> Option<&str> {
    markdown.lines().find_map(|line| line.trim().strip_prefix("# ")).map(str::trim)
}

/// The overview first, the rest in the order of their ids.
fn overview_first(entries: &mut [ArticleEntry]) {
    entries.sort_by(|a, b| b.id.is_overview().cmp(&a.id.is_overview()).then_with(|| a.id.cmp(&b.id)));
}

/// The text of an article file; none when it is not UTF-8.
fn text_of(bytes: Cow<'static, [u8]>) -> Option<Cow<'static, str>> {
    match bytes {
        Cow::Borrowed(bytes) => std::str::from_utf8(bytes).ok().map(Cow::Borrowed),
        Cow::Owned(bytes) => String::from_utf8(bytes).ok().map(Cow::Owned),
    }
}

/// Every file under `dir`, with paths joined by `/` whatever the system the binary was built on.
fn collect(dir: &'static Dir<'static>, out: &mut Vec<HelpFile>) {
    for file in dir.files() {
        out.push(HelpFile { path: slash_path(file.path()), bytes: Cow::Borrowed(file.contents()) });
    }
    for sub in dir.dirs() {
        collect(sub, out);
    }
}

/// A relative path with its parts joined by `/`.
fn slash_path(path: &Path) -> String {
    path.components().filter_map(|part| part.as_os_str().to_str()).collect::<Vec<_>>().join("/")
}
