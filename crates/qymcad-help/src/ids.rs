//! The names of the help: an article, a section, a picture, and a section as a workbench registers it. The one job
//! owned here is checking a name once, so the index, the parser and the command registry never hold a path that
//! could leave the help folder or name nothing.

use qymcad_phrase::MessageKey;

/// The name of an article: its path inside a language folder without `.md` (`index`, `part/08-hole`). The same path
/// names the article on the site.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ArticleId {
    path: String,
}

impl ArticleId {
    /// The id of a path; none unless every `/`-separated part is lower-case ASCII letters, digits and `-` and starts
    /// with a letter or a digit. Article files are named so, and a link to anything else is not a link to an article.
    #[must_use]
    pub fn new(path: &str) -> Option<ArticleId> {
        let fits = |part: &str| {
            part.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
                && part.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        };
        path.split('/').all(fits).then(|| ArticleId { path: path.to_owned() })
    }

    /// The path text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.path
    }

    /// The section the article belongs to: its folder; none for an article at the root of a language (`index`).
    #[must_use]
    pub fn section(&self) -> Option<SectionId> {
        let (folder, _) = self.path.split_once('/')?;
        SectionId::new(folder)
    }

    /// True for the overview of a section or of the whole help (`index`, `part/index`): it comes first in its list.
    #[must_use]
    pub fn is_overview(&self) -> bool {
        self.path.rsplit('/').next() == Some("index")
    }
}

/// The name of a section: a folder of every language (`sketch`, `part`).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SectionId {
    name: String,
}

impl SectionId {
    /// The id of a folder name; none unless it is one part of an [`ArticleId`] (no `/`).
    #[must_use]
    pub fn new(name: &str) -> Option<SectionId> {
        let one_part = !name.contains('/') && ArticleId::new(name).is_some();
        one_part.then(|| SectionId { name: name.to_owned() })
    }

    /// The folder name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.name
    }
}

/// A section as a workbench registers it: the folder, the catalogue key of its title, and its place in the contents.
///
/// The contents, the search and the article lookup show only registered sections, so an add-on switched off leaves
/// no trace in the help, and the help names no workbench itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkbenchHelp {
    /// The folder of the section.
    pub section: SectionId,
    /// The title of the section: a key of the program's catalogue (`help-section-part`) or of the plugin that
    /// registered it.
    pub title: MessageKey,
    /// The place in the contents, lower first: the reading order (lessons, the groundwork, sketch, part, assembly),
    /// not the alphabet of the folder names.
    pub order: u16,
}

/// The path of a picture inside the help folder, as an article writes it (`img/part-hole.png`), or of an animation
/// (`img/part-fillet/`, a folder of frames `00.png`, `01.png`, ...). Pictures are shared by every language.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ImagePath {
    path: String,
}

impl ImagePath {
    /// The path of `text` without a trailing `/`; none for a path that is empty, absolute, holds `.` or `..` parts,
    /// a backslash or a drive colon, so no article can reach outside the help folder.
    #[must_use]
    pub fn new(text: &str) -> Option<ImagePath> {
        let path = text.trim().trim_end_matches('/');
        let fits = |part: &str| !part.is_empty() && part != "." && part != ".." && !part.contains(['\\', ':']);
        (!path.is_empty() && path.split('/').all(fits)).then(|| ImagePath { path: path.to_owned() })
    }

    /// The path text, without a trailing `/`.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.path
    }
}
