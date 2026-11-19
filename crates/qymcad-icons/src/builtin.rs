//! The built-in themes, compiled in from the `themes/` folder of this crate and read by the same validator as a theme
//! a person brings.
//!
//! They are embedded as folders and not as pre-built packages: the validator of [`IconTheme::from_files`] is what
//! admits them, and a check reads every one of them through it, so a broken built-in theme fails the checks instead of
//! vanishing at run time.

use std::collections::BTreeMap;

use include_dir::{Dir, include_dir};
use qymcad_home::ResourceBytes;

use crate::theme::{IconTheme, ThemeProblem};

/// The built-in theme folders.
static THEMES: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/themes");

/// One built-in theme: its folder name and its files.
pub struct BuiltinTheme {
    /// The folder in `themes/` (`default`, `flat`).
    pub folder: &'static str,
    /// Its files, by path inside the theme.
    pub bytes: ResourceBytes,
}

/// Every file under a folder, by path relative to `root`.
fn collect(dir: &Dir<'static>, root: &str, files: &mut BTreeMap<String, Vec<u8>>) {
    for file in dir.files() {
        let path = file.path().to_string_lossy().replace('\\', "/");
        if let Some(inside) = path.strip_prefix(root).and_then(|rest| rest.strip_prefix('/')) {
            files.insert(inside.to_owned(), file.contents().to_vec());
        }
    }
    for sub in dir.dirs() {
        collect(sub, root, files);
    }
}

/// The built-in themes as the shelf takes them, the default first.
#[must_use]
pub fn builtin_sources() -> Vec<BuiltinTheme> {
    let mut themes: Vec<BuiltinTheme> = THEMES
        .dirs()
        .filter_map(|dir| {
            let folder = dir.path().to_str()?;
            let mut files = BTreeMap::new();
            collect(dir, folder, &mut files);
            Some(BuiltinTheme { folder, bytes: ResourceBytes::Folder(files) })
        })
        .collect();
    let default_first = |theme: &BuiltinTheme| theme.folder != crate::cascade::DEFAULT_THEME;
    themes.sort_by(|a, b| default_first(a).cmp(&default_first(b)).then(a.folder.cmp(b.folder)));
    themes
}

/// The built-in themes read, the default first.
///
/// # Errors
/// The first [`ThemeProblem`] of a built-in theme; the checks hold that there is none.
pub fn builtin_themes() -> Result<Vec<IconTheme>, ThemeProblem> {
    builtin_sources()
        .into_iter()
        .map(|theme| match theme.bytes {
            ResourceBytes::Folder(files) => IconTheme::from_files(&files),
            ResourceBytes::File(_) => Err(ThemeProblem::FolderNotRead),
        })
        .collect()
}

/// The format description of icon themes (`themes/README.md`): cascade, manifest, tokens, SVG hygiene, packages.
#[must_use]
pub fn format_readme() -> &'static str {
    THEMES.get_file("README.md").and_then(|file| file.contents_utf8()).unwrap_or_default()
}
