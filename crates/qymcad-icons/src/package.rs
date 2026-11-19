//! A theme folder made into a sealed package, and the folder's icons cleaned in place.
//!
//! The packager reads the folder, puts the manifest the person typed in, and admits the theme through the same
//! validator as reading a package; only what that validator takes is packaged, and the package is read back before it
//! is handed out. Writing the package to disk is the caller's, through the one atomic write.

use std::collections::BTreeMap;
use std::path::Path;

use qymcad_home::{Refusal, write_atomically};
use qymcad_phrase::{Arg, Phrase, Said, key};

use crate::archive::{MAX_ENTRIES, MAX_PACKAGE_BYTES};
use crate::id::ICONS_FOLDER;
use crate::manifest::IconManifest;
use crate::svg::{SvgProblem, SvgUse, check_svg, clean_svg};
use crate::theme::{IconTheme, MANIFEST_FILE, PACK_ICON_FILE, ThemeProblem, ThemeReport, refusal};

/// A sealed package and what went into it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packaged {
    /// The package bytes, trailer included.
    pub bytes: Vec<u8>,
    /// What the theme held: the included icons, the missing, the rejected and the extraneous files.
    pub report: ThemeReport,
}

/// Whether a file name is an editor's leftover rather than a file of the theme: hidden files, swap and backup files,
/// and the temporary files of an atomic write.
fn leftover(name: &str) -> bool {
    name.starts_with('.')
        || name.starts_with('~')
        || name.ends_with('~')
        || Path::new(name)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("tmp") || extension.eq_ignore_ascii_case("bak"))
}

/// The files of a theme folder, by path inside it, within the limits of a package. A single file past the size a
/// theme carries is read like the rest and refused by the theme in its report, as a preview past its size costs only
/// itself on the shelf; only the whole folder past the size of a package is refused.
///
/// # Errors
/// [`ThemeProblem::FolderNotRead`] when the folder cannot be walked, or an archive limit the folder passes.
pub fn read_folder(folder: &Path) -> Result<BTreeMap<String, Vec<u8>>, ThemeProblem> {
    let mut read = FolderRead { files: BTreeMap::new(), total: 0 };
    read.walk(folder, "")?;
    Ok(read.files)
}

/// One read of a theme folder: the files so far and their bytes together.
struct FolderRead {
    /// The files by path inside the theme.
    files: BTreeMap<String, Vec<u8>>,
    /// Their bytes together.
    total: u64,
}

impl FolderRead {
    /// Add the files under `folder`, their paths prefixed by `prefix`.
    fn walk(&mut self, folder: &Path, prefix: &str) -> Result<(), ThemeProblem> {
        let entries = std::fs::read_dir(folder).map_err(|_| ThemeProblem::FolderNotRead)?;
        for entry in entries {
            let entry = entry.map_err(|_| ThemeProblem::FolderNotRead)?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if leftover(&name) {
                continue;
            }
            let kind = entry.file_type().map_err(|_| ThemeProblem::FolderNotRead)?;
            let path = format!("{prefix}{name}");
            if kind.is_dir() {
                self.walk(&entry.path(), &format!("{path}/"))?;
            } else if kind.is_file() {
                let size = entry.metadata().map_err(|_| ThemeProblem::FolderNotRead)?.len();
                self.total = self.total.saturating_add(size);
                if self.total > MAX_PACKAGE_BYTES {
                    return Err(ThemeProblem::Archive(crate::archive::ArchiveProblem::TooBig));
                }
                if qymcad_value::count32(self.files.len()) >= MAX_ENTRIES {
                    return Err(ThemeProblem::Archive(crate::archive::ArchiveProblem::TooManyEntries));
                }
                let data = std::fs::read(entry.path()).map_err(|_| ThemeProblem::FolderNotRead)?;
                self.files.insert(path, data);
            }
        }
        Ok(())
    }
}

/// A theme folder as a sealed package, under the manifest the person gave.
///
/// # Errors
/// A refusal of the folder, of the manifest, or of a theme with no icon of the program.
pub fn package(folder: &Path, manifest: &IconManifest) -> Result<Packaged, Refusal> {
    let with_path = |problem: ThemeProblem| Refusal { path: Some(folder.to_path_buf()), ..refusal(&problem) };
    let mut files = read_folder(folder).map_err(with_path)?;
    let text = manifest.to_ron().map_err(|problem| with_path(ThemeProblem::Manifest(problem)))?;
    files.insert(MANIFEST_FILE.to_owned(), text.into_bytes());
    let theme = IconTheme::from_files(&files).map_err(with_path)?;
    if theme.report().included.is_empty() {
        return Err(with_path(ThemeProblem::NoIcons));
    }
    let bytes = theme.package().map_err(with_path)?;
    Ok(Packaged { bytes, report: theme.report().clone() })
}

/// A file the cleaner could not make pass, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CleanFailure {
    /// The path inside the theme.
    pub path: String,
    /// What is still wrong.
    pub problem: SvgProblem,
}

/// What cleaning a folder did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CleanReport {
    /// The files rewritten.
    pub cleaned: Vec<String>,
    /// The files that need repair by hand.
    pub failed: Vec<CleanFailure>,
}

/// Clean every icon and the pack icon of a theme folder in place: a file that passes is left alone, a file the
/// cleaner fixes is rewritten atomically, a file it cannot fix is listed.
///
/// # Errors
/// A refusal when the folder cannot be read or a cleaned file cannot be written.
pub fn clean_folder(folder: &Path) -> Result<CleanReport, Refusal> {
    let files =
        read_folder(folder).map_err(|problem| Refusal { path: Some(folder.to_path_buf()), ..refusal(&problem) })?;
    let mut report = CleanReport::default();
    let icons = format!("{ICONS_FOLDER}/");
    for (path, data) in &files {
        let svg = path.to_ascii_lowercase().ends_with(".svg") && (path.starts_with(&icons) || path == PACK_ICON_FILE);
        if !svg || check_svg(data, SvgUse::Icon).is_ok() {
            continue;
        }
        match clean_svg(data) {
            Ok(cleaned) => {
                write_atomically(&folder.join(path), &cleaned)?;
                report.cleaned.push(path.clone());
            }
            Err(problem) => report.failed.push(CleanFailure { path: path.clone(), problem }),
        }
    }
    Ok(report)
}

/// The phrase of a clean that failed for one file, for a list in the manager.
#[must_use]
pub fn clean_failure_phrase(failure: &CleanFailure) -> Phrase {
    Phrase::new(key!("icontheme-mgr-clean-failed")).with("reason", Arg::Phrase(Box::new(failure.problem.phrase())))
}
