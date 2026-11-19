//! The source tree: every `.rs` file under `crates/`, parsed once, with the place it holds in its crate, and every
//! crate's manifest.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::Breach;
use crate::manifest::Manifest;
use crate::syntax;

/// What a source file is to its crate. The rules that free test code read this, never the file name alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Product code: under `src/`, outside a test module.
    Product,
    /// Test code: under `tests/`, `benches/` or `examples/`, or a module of `src/` declared under `#[cfg(test)]`.
    Test,
    /// A build script, `build.rs`.
    Build,
}

/// One parsed source file.
pub struct SourceFile {
    pub(crate) path: PathBuf,
    pub(crate) krate: String,
    pub(crate) place: Place,
    pub(crate) text: String,
    pub(crate) syntax: Option<syn::File>,
}

impl SourceFile {
    /// The file, relative to the workspace root.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The crate directory the file lies in.
    #[must_use]
    pub fn crate_name(&self) -> &str {
        &self.krate
    }

    /// What the file is to its crate.
    #[must_use]
    pub fn place(&self) -> Place {
        self.place
    }

    /// The file's text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The file's syntax tree, or `None` when it did not parse.
    #[must_use]
    pub fn syntax(&self) -> Option<&syn::File> {
        self.syntax.as_ref()
    }
}

/// A file or folder of the tree could not be read.
#[derive(Debug)]
pub enum LoadError {
    /// A folder could not be listed.
    List {
        /// The folder.
        path: PathBuf,
        /// What the system said.
        source: io::Error,
    },
    /// A file could not be read.
    Read {
        /// The file.
        path: PathBuf,
        /// What the system said.
        source: io::Error,
    },
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::List { path, source } => write!(f, "cannot list {}: {source}", path.display()),
            LoadError::Read { path, source } => write!(f, "cannot read {}: {source}", path.display()),
        }
    }
}

impl std::error::Error for LoadError {}

/// Every source file and manifest of the workspace's `crates/` folder.
pub struct SourceTree {
    root: PathBuf,
    files: Vec<SourceFile>,
    manifests: Vec<Manifest>,
    parse_faults: Vec<Breach>,
}

/// Folders never walked: build output and hidden folders.
const SKIPPED_FOLDERS: [&str; 1] = ["target"];

impl SourceTree {
    /// Reads and parses every `.rs` file and every `Cargo.toml` of `<root>/crates/*`. A file that does not parse is
    /// kept without a syntax tree and reported by every rule that reads syntax.
    ///
    /// # Errors
    ///
    /// [`LoadError`] when a folder cannot be listed or a file cannot be read.
    pub fn load(root: &Path) -> Result<SourceTree, LoadError> {
        let mut tree =
            SourceTree { root: root.to_path_buf(), files: Vec::new(), manifests: Vec::new(), parse_faults: Vec::new() };
        let crates = root.join("crates");
        for crate_dir in sorted_entries(&crates)? {
            if !crate_dir.is_dir() {
                continue;
            }
            let krate = crate_dir.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            let manifest_path = crate_dir.join("Cargo.toml");
            if manifest_path.is_file() {
                let text = read(&manifest_path)?;
                tree.manifests.push(Manifest::parse(&krate, &relative_to(root)(&manifest_path), &text));
            }
            let mut found = Vec::new();
            walk_rs(&crate_dir, &mut found)?;
            for path in found {
                let text = read(&path)?;
                let rel = relative_to(root)(&path);
                let syntax = match syn::parse_file(&text) {
                    Ok(file) => Some(file),
                    Err(error) => {
                        let line = error.span().start().line;
                        tree.parse_faults.push(Breach::new(&rel, line, format!("the file does not parse: {error}")));
                        None
                    }
                };
                let place = first_place(path.strip_prefix(&crate_dir).unwrap_or(&path));
                tree.files.push(SourceFile { path: rel, krate: krate.clone(), place, text, syntax });
            }
        }
        tree.mark_test_modules();
        Ok(tree)
    }

    /// The workspace root the tree was read from.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Every source file, sorted by path within each crate.
    #[must_use]
    pub fn files(&self) -> &[SourceFile] {
        &self.files
    }

    /// Every crate manifest.
    #[must_use]
    pub fn manifests(&self) -> &[Manifest] {
        &self.manifests
    }

    /// One breach per file that did not parse.
    #[must_use]
    pub fn parse_faults(&self) -> &[Breach] {
        &self.parse_faults
    }

    /// Marks as test code every file of `src/` that a `#[cfg(test)] mod name;` declaration brings in, and every file
    /// under that module's folder.
    fn mark_test_modules(&mut self) {
        let mut test_modules: Vec<TestModule> = Vec::new();
        for file in &self.files {
            let Some(syntax) = &file.syntax else { continue };
            for name in syntax::cfg_test_module_names(syntax) {
                test_modules.extend(module_files(&file.path, &name).into_iter().map(|file| TestModule { file }));
            }
        }
        for file in &mut self.files {
            if file.place == Place::Product && test_modules.iter().any(|test| test.covers(&file.path)) {
                file.place = Place::Test;
            }
        }
    }
}

/// A file a `#[cfg(test)] mod name;` declaration may load.
struct TestModule {
    file: PathBuf,
}

impl TestModule {
    /// Whether a file is the test module's file or lies in its folder.
    fn covers(&self, path: &Path) -> bool {
        if path == self.file {
            return true;
        }
        let folder = if self.file.file_name().is_some_and(|name| name == "mod.rs") {
            self.file.parent().map(Path::to_path_buf)
        } else {
            Some(self.file.with_extension(""))
        };
        folder.is_some_and(|folder| path.starts_with(folder))
    }
}

/// The files a `mod name;` declaration in a file may load: `<dir>/name.rs` and `<dir>/name/mod.rs`, where `<dir>` is
/// the declaring file's folder for `lib.rs`, `main.rs` and `mod.rs`, and the folder named after it otherwise.
fn module_files(declaring: &Path, name: &str) -> Vec<PathBuf> {
    let parent = declaring.parent().map(Path::to_path_buf).unwrap_or_default();
    let stem = declaring.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    let dir = if matches!(stem.as_str(), "lib" | "main" | "mod") { parent } else { parent.join(stem) };
    vec![dir.join(format!("{name}.rs")), dir.join(name).join("mod.rs")]
}

/// The place of a file from its path inside its crate alone; test modules of `src/` are marked after parsing.
fn first_place(inner: &Path) -> Place {
    let first = inner.components().next().map(|part| part.as_os_str().to_string_lossy().into_owned());
    match first.as_deref() {
        Some("src") => Place::Product,
        Some("build.rs") => Place::Build,
        _ => Place::Test,
    }
}

/// The path of a file relative to the workspace root.
fn relative_to(root: &Path) -> impl Fn(&Path) -> PathBuf + '_ {
    move |path| path.strip_prefix(root).unwrap_or(path).to_path_buf()
}

fn read(path: &Path) -> Result<String, LoadError> {
    fs::read_to_string(path).map_err(|source| LoadError::Read { path: path.to_path_buf(), source })
}

fn sorted_entries(dir: &Path) -> Result<Vec<PathBuf>, LoadError> {
    let listing = fs::read_dir(dir).map_err(|source| LoadError::List { path: dir.to_path_buf(), source })?;
    let mut entries = Vec::new();
    for entry in listing {
        let entry = entry.map_err(|source| LoadError::List { path: dir.to_path_buf(), source })?;
        entries.push(entry.path());
    }
    entries.sort();
    Ok(entries)
}

fn walk_rs(dir: &Path, found: &mut Vec<PathBuf>) -> Result<(), LoadError> {
    for path in sorted_entries(dir)? {
        let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        if path.is_dir() {
            if !name.starts_with('.') && !SKIPPED_FOLDERS.contains(&name.as_str()) {
                walk_rs(&path, found)?;
            }
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
    Ok(())
}
