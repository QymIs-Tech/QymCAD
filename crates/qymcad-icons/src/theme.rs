//! An icon theme: a manifest, the icons it draws, its pack icon, documents and preview, read from a folder or a
//! sealed package by one validator.
//!
//! [`IconTheme::from_files`] is the validator the shelf, the packager and the checks of the built-in themes share: a
//! theme is never accepted by one path and refused by another. What a theme carries and the program cannot use is
//! not dropped in silence; it is listed in the theme's [`ThemeReport`] for the icon manager to show.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use qymcad_home::{Limits, Refusal, Resource, ResourceBytes, ResourceId, ResourceKind};
use qymcad_phrase::{Arg, Key, Phrase, Said, Tone, key};

use crate::archive::{ArchiveProblem, MAX_ENTRIES, MAX_ENTRY_BYTES, MAX_PACKAGE_BYTES, pack, unpack};
use crate::id::{ICONS_FOLDER, IconId};
use crate::manifest::{DocStem, IconManifest, ManifestProblem, language_fallbacks, localised_tag};
use crate::svg::{SvgProblem, SvgUse, check_svg};

/// The manifest file of a theme.
pub const MANIFEST_FILE: &str = "manifest.ron";
/// The pack icon of a theme.
pub const PACK_ICON_FILE: &str = "icon.svg";
/// The largest manifest: a manifest of every field at its limit and 32 translations is under 40 KiB.
const MAX_MANIFEST_BYTES: usize = 64 * 1024;
/// The largest document (README, description, licence).
const MAX_TEXT_BYTES: usize = 512 * 1024;

/// The format of a preview image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewFormat {
    /// SVG, checked as artwork.
    Svg,
    /// PNG.
    Png,
    /// WebP.
    Webp,
}

/// The preview image of a theme.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preview {
    /// The image bytes.
    pub bytes: Arc<[u8]>,
    /// Its format.
    pub format: PreviewFormat,
}

/// Why one file of a theme was not taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileFault {
    /// An SVG the policy refuses.
    Svg(SvgProblem),
    /// Larger than such a file may be.
    TooBig,
    /// A document that is not UTF-8 text.
    NotText,
}

/// A file of a theme that was not taken, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RejectedFile {
    /// The path inside the theme.
    pub path: String,
    /// Why.
    pub fault: FileFault,
}

impl Said for FileFault {
    fn phrase(&self) -> Phrase {
        match self {
            FileFault::Svg(problem) => problem.phrase(),
            FileFault::TooBig => Phrase::new(key!("icon-file-too-big")),
            FileFault::NotText => Phrase::new(key!("icon-file-not-text")),
        }
    }

    fn tone(&self) -> Tone {
        Tone::Refusal
    }
}

/// What a theme holds against what the program draws.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThemeReport {
    /// The icons taken.
    pub included: Vec<IconId>,
    /// The icons of the program the theme has no file of; lower themes in the cascade supply them. An icon whose
    /// file was refused is in `rejected`, not here.
    pub missing: Vec<IconId>,
    /// Files refused, with the reason.
    pub rejected: Vec<RejectedFile>,
    /// Files that are no icon of the program and no theme document (`icons/sketch/circle_3pt.svg`, `notes.txt`).
    pub extraneous: Vec<String>,
}

/// How many icons of the program a theme draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Coverage {
    /// Drawn by the theme.
    pub present: usize,
    /// Icons of the program.
    pub total: usize,
}

/// The README of a theme in a language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Readme {
    /// A file of the theme, Markdown.
    File(String),
    /// The theme has no README in any fallback language: the UI shows its manifest instead.
    FromManifest,
}

/// Why a theme was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThemeProblem {
    /// The package was refused.
    Archive(ArchiveProblem),
    /// No `manifest.ron`.
    NoManifest,
    /// The manifest is larger than any manifest.
    ManifestTooBig,
    /// The manifest is not UTF-8 text.
    ManifestNotText,
    /// The manifest was refused.
    Manifest(ManifestProblem),
    /// A folder packed with not one icon of the program that passed. A theme read with none is taken, every icon
    /// drawn by the themes below it; only a package of nothing is refused.
    NoIcons,
    /// A folder could not be read.
    FolderNotRead,
}

impl ThemeProblem {
    /// The catalogue key of the problem.
    #[must_use]
    pub const fn key(&self) -> Key {
        match self {
            ThemeProblem::Archive(ArchiveProblem::TooBig) => key!("icon-theme-too-big"),
            ThemeProblem::Archive(ArchiveProblem::NotSealed) => key!("icontheme-mgr-invalid-package"),
            ThemeProblem::Archive(ArchiveProblem::NotZip) => key!("icon-theme-not-zip"),
            ThemeProblem::Archive(ArchiveProblem::TooManyEntries) => key!("icon-theme-too-many-files"),
            ThemeProblem::Archive(ArchiveProblem::UnsafePath { .. }) => key!("icon-theme-unsafe-path"),
            ThemeProblem::Archive(ArchiveProblem::EntryTooBig { .. }) => key!("icon-theme-file-too-big"),
            ThemeProblem::Archive(ArchiveProblem::Bomb { .. }) => key!("icon-theme-bomb"),
            ThemeProblem::Archive(ArchiveProblem::UnpackedTooBig) => key!("icon-theme-unpacked-too-big"),
            ThemeProblem::Archive(ArchiveProblem::NotWritten) => key!("icon-theme-not-written"),
            ThemeProblem::NoManifest => key!("icon-theme-no-manifest"),
            ThemeProblem::ManifestTooBig => key!("icon-theme-manifest-too-big"),
            ThemeProblem::ManifestNotText => key!("icon-theme-manifest-not-text"),
            ThemeProblem::Manifest(problem) => problem.key(),
            ThemeProblem::NoIcons => key!("icontheme-packager-no-icons"),
            ThemeProblem::FolderNotRead => key!("icon-theme-folder-not-read"),
        }
    }
}

impl Said for ThemeProblem {
    fn phrase(&self) -> Phrase {
        match self {
            ThemeProblem::Manifest(problem) => problem.phrase(),
            ThemeProblem::Archive(
                ArchiveProblem::UnsafePath { path }
                | ArchiveProblem::EntryTooBig { path }
                | ArchiveProblem::Bomb { path },
            ) => Phrase::new(self.key()).with("path", Arg::Text(path.clone())),
            ThemeProblem::Archive(
                ArchiveProblem::TooBig
                | ArchiveProblem::NotSealed
                | ArchiveProblem::NotZip
                | ArchiveProblem::TooManyEntries
                | ArchiveProblem::UnpackedTooBig
                | ArchiveProblem::NotWritten,
            )
            | ThemeProblem::NoManifest
            | ThemeProblem::ManifestTooBig
            | ThemeProblem::ManifestNotText
            | ThemeProblem::NoIcons
            | ThemeProblem::FolderNotRead => Phrase::new(self.key()),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            ThemeProblem::Archive(ArchiveProblem::NotWritten) | ThemeProblem::FolderNotRead => Tone::Error,
            ThemeProblem::Manifest(problem) => problem.tone(),
            ThemeProblem::Archive(
                ArchiveProblem::TooBig
                | ArchiveProblem::NotSealed
                | ArchiveProblem::NotZip
                | ArchiveProblem::TooManyEntries
                | ArchiveProblem::UnsafePath { .. }
                | ArchiveProblem::EntryTooBig { .. }
                | ArchiveProblem::Bomb { .. }
                | ArchiveProblem::UnpackedTooBig,
            )
            | ThemeProblem::NoManifest
            | ThemeProblem::ManifestTooBig
            | ThemeProblem::ManifestNotText
            | ThemeProblem::NoIcons => Tone::Refusal,
        }
    }
}

/// An icon theme.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconTheme {
    manifest: IconManifest,
    icons: BTreeMap<IconId, Arc<[u8]>>,
    pack_icon: Option<Arc<[u8]>>,
    documents: BTreeMap<String, String>,
    preview: Option<Preview>,
    report: ThemeReport,
}

/// What a root file of a theme is.
enum RootFile {
    Document,
    Preview(PreviewFormat),
    Other,
}

/// The kind of a root file by its name.
fn root_file(name: &str) -> RootFile {
    let lower = name.to_ascii_lowercase();
    let document = matches!(lower.as_str(), "readme.md" | "readme.txt" | "description.md" | "description.txt")
        || lower.starts_with("license")
        || localised_tag(name, DocStem::Readme).is_some()
        || localised_tag(name, DocStem::Description).is_some();
    if document {
        return RootFile::Document;
    }
    match lower.as_str() {
        "preview.svg" => RootFile::Preview(PreviewFormat::Svg),
        "preview.png" => RootFile::Preview(PreviewFormat::Png),
        "preview.webp" => RootFile::Preview(PreviewFormat::Webp),
        _ => RootFile::Other,
    }
}

/// The icon a path inside `icons/` names, by a case-blind `.svg` ending and the exact stem.
fn icon_of(inner: &str) -> Option<IconId> {
    let cut = inner.len().checked_sub(4)?;
    let stem = inner.get(..cut)?;
    inner.get(cut..).filter(|ending| ending.eq_ignore_ascii_case(".svg")).and_then(|_| IconId::from_path(stem))
}

impl IconTheme {
    /// A theme from its files, by path inside the theme (`manifest.ron`, `icons/sketch/line.svg`).
    ///
    /// # Errors
    /// The [`ThemeProblem`] that refuses the theme as a whole; a single bad file is listed in the report instead.
    pub fn from_files(files: &BTreeMap<String, Vec<u8>>) -> Result<IconTheme, ThemeProblem> {
        let manifest_bytes = files.get(MANIFEST_FILE).ok_or(ThemeProblem::NoManifest)?;
        if manifest_bytes.len() > MAX_MANIFEST_BYTES {
            return Err(ThemeProblem::ManifestTooBig);
        }
        let manifest_text = std::str::from_utf8(manifest_bytes).map_err(|_| ThemeProblem::ManifestNotText)?;
        let manifest = IconManifest::parse(manifest_text).map_err(ThemeProblem::Manifest)?;
        let mut theme = IconTheme {
            manifest,
            icons: BTreeMap::new(),
            pack_icon: None,
            documents: BTreeMap::new(),
            preview: None,
            report: ThemeReport::default(),
        };
        for (path, data) in files {
            theme.take(path, data);
        }
        theme.report.included = theme.icons.keys().copied().collect();
        let refused: BTreeSet<IconId> = theme
            .report
            .rejected
            .iter()
            .filter_map(|rejected| rejected.path.strip_prefix(ICONS_FOLDER)?.strip_prefix('/').and_then(icon_of))
            .collect();
        theme.report.missing =
            IconId::ALL.iter().copied().filter(|id| !theme.icons.contains_key(id) && !refused.contains(id)).collect();
        Ok(theme)
    }

    /// Take one file into the theme or its report.
    fn take(&mut self, path: &str, data: &[u8]) {
        let reject = |fault| RejectedFile { path: path.to_owned(), fault };
        if path == MANIFEST_FILE {
            return;
        }
        if let Some(inner) = path.strip_prefix(ICONS_FOLDER).and_then(|rest| rest.strip_prefix('/')) {
            match icon_of(inner) {
                Some(id) => match check_svg(data, SvgUse::Icon) {
                    Ok(()) => {
                        self.icons.insert(id, Arc::from(data));
                    }
                    Err(problem) => self.report.rejected.push(reject(FileFault::Svg(problem))),
                },
                None => self.report.extraneous.push(path.to_owned()),
            }
            return;
        }
        if path == PACK_ICON_FILE {
            match check_svg(data, SvgUse::Icon) {
                Ok(()) => self.pack_icon = Some(Arc::from(data)),
                Err(problem) => self.report.rejected.push(reject(FileFault::Svg(problem))),
            }
            return;
        }
        match root_file(path) {
            RootFile::Document if data.len() > MAX_TEXT_BYTES => self.report.rejected.push(reject(FileFault::TooBig)),
            RootFile::Document => match std::str::from_utf8(data) {
                Ok(text) => {
                    self.documents.insert(path.to_owned(), text.to_owned());
                }
                Err(_) => self.report.rejected.push(reject(FileFault::NotText)),
            },
            RootFile::Preview(format) => self.take_preview(path, data, format),
            RootFile::Other => self.report.extraneous.push(path.to_owned()),
        }
    }

    /// Take a preview image, the first format of SVG, PNG, WebP winning.
    fn take_preview(&mut self, path: &str, data: &[u8], format: PreviewFormat) {
        if u64::try_from(data.len()).unwrap_or(u64::MAX) > MAX_ENTRY_BYTES || data.is_empty() {
            self.report.rejected.push(RejectedFile { path: path.to_owned(), fault: FileFault::TooBig });
            return;
        }
        if format == PreviewFormat::Svg
            && let Err(problem) = check_svg(data, SvgUse::Artwork)
        {
            self.report.rejected.push(RejectedFile { path: path.to_owned(), fault: FileFault::Svg(problem) });
            return;
        }
        let better = self.preview.as_ref().is_none_or(|kept| rank(format) < rank(kept.format));
        if better {
            self.preview = Some(Preview { bytes: Arc::from(data), format });
        }
    }

    /// The manifest.
    #[must_use]
    pub fn manifest(&self) -> &IconManifest {
        &self.manifest
    }

    /// The SVG of an icon the theme draws, as written (tokens not painted).
    #[must_use]
    pub fn svg(&self, id: IconId) -> Option<Arc<[u8]>> {
        self.icons.get(&id).cloned()
    }

    /// The pack icon, if the theme has a valid one.
    #[must_use]
    pub fn pack_icon(&self) -> Option<Arc<[u8]>> {
        self.pack_icon.clone()
    }

    /// The preview image, if any.
    #[must_use]
    pub fn preview(&self) -> Option<&Preview> {
        self.preview.as_ref()
    }

    /// What the theme holds against what the program draws.
    #[must_use]
    pub fn report(&self) -> &ThemeReport {
        &self.report
    }

    /// How many icons of the program the theme draws.
    #[must_use]
    pub fn coverage(&self) -> Coverage {
        Coverage { present: self.icons.len(), total: IconId::ALL.len() }
    }

    /// The README in a language: `README.<tag>.md` or `description.<tag>.md` by the language's fallback chain, then
    /// the plain README or description, else [`Readme::FromManifest`].
    #[must_use]
    pub fn readme_in(&self, language: &str) -> Readme {
        let localised = language_fallbacks(language)
            .into_iter()
            .flat_map(|tag| [format!("README.{tag}.md"), format!("description.{tag}.md")]);
        let plain = ["README.md", "readme.md", "README.txt", "description.md", "description.txt"].map(str::to_owned);
        localised
            .chain(plain)
            .find_map(|name| self.documents.get(&name).filter(|text| !text.trim().is_empty()).cloned())
            .map_or(Readme::FromManifest, Readme::File)
    }

    /// The files of the theme as it was taken, for packaging: the manifest, the icons, the pack icon, the documents
    /// and the preview; nothing rejected or extraneous.
    ///
    /// # Errors
    /// [`ThemeProblem::Manifest`] when the manifest cannot be written.
    pub fn files(&self) -> Result<BTreeMap<String, Vec<u8>>, ThemeProblem> {
        let mut files = BTreeMap::new();
        files.insert(MANIFEST_FILE.to_owned(), self.manifest.to_ron().map_err(ThemeProblem::Manifest)?.into_bytes());
        for (id, svg) in &self.icons {
            files.insert(id.file(), svg.to_vec());
        }
        if let Some(icon) = &self.pack_icon {
            files.insert(PACK_ICON_FILE.to_owned(), icon.to_vec());
        }
        for (name, text) in &self.documents {
            files.insert(name.clone(), text.clone().into_bytes());
        }
        if let Some(preview) = &self.preview {
            let name = match preview.format {
                PreviewFormat::Svg => "preview.svg",
                PreviewFormat::Png => "preview.png",
                PreviewFormat::Webp => "preview.webp",
            };
            files.insert(name.to_owned(), preview.bytes.to_vec());
        }
        Ok(files)
    }

    /// The theme as a sealed package.
    ///
    /// # Errors
    /// The [`ThemeProblem`] of writing or of re-reading the package.
    pub fn package(&self) -> Result<Vec<u8>, ThemeProblem> {
        pack(&self.files()?).map_err(ThemeProblem::Archive)
    }
}

/// The order of preview formats, preferred first.
const fn rank(format: PreviewFormat) -> u8 {
    match format {
        PreviewFormat::Svg => 0,
        PreviewFormat::Png => 1,
        PreviewFormat::Webp => 2,
    }
}

/// A theme problem as the resource layer carries it.
pub(crate) fn refusal(problem: &ThemeProblem) -> Refusal {
    Refusal::new(problem.phrase())
}

impl Resource for IconTheme {
    const KIND: ResourceKind = ResourceKind::IconTheme;
    const LIMITS: Limits = Limits { max_bytes: MAX_PACKAGE_BYTES, max_entries: MAX_ENTRIES };

    fn read(bytes: ResourceBytes) -> Result<IconTheme, Refusal> {
        let files = match bytes {
            ResourceBytes::File(package) => {
                unpack(&package).map_err(|problem| refusal(&ThemeProblem::Archive(problem)))?
            }
            ResourceBytes::Folder(files) => files,
        };
        IconTheme::from_files(&files).map_err(|problem| refusal(&problem))
    }

    fn id(&self) -> ResourceId {
        self.manifest.resource_id().clone()
    }
}
