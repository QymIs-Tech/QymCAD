//! The one walk of a resource folder on disk: which entries are resources of a kind, and their content read within the
//! kind's limits. The shelf loads with it and the watcher surveys with it, so they agree on what a resource is.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use qymcad_phrase::{Arg, Phrase, key};

use crate::refusal::with_path;
use crate::resource::{byte_count, name_of, without_extension};
use crate::{Depth, EntryRule, Limits, Refusal, ResourceBytes, ResourceKind, ResourceName};

/// The deepest a category tree or a folder resource is walked. A link that points back up its own tree would
/// otherwise be walked without end; links to folders are not followed at all, and real libraries nest three or four
/// levels.
const MAX_DEPTH: usize = 16;

/// Whether an entry found is a file or a folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    /// One file.
    File,
    /// A folder, read whole.
    Folder,
    /// A file whose extension the kind names as a mistake for `wanted`: refused unread.
    Mistaken {
        /// The extension the kind's files end in, without the dot.
        wanted: &'static str,
    },
}

/// An entry of a resource folder that is a resource of the kind walked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Found {
    /// The file or folder (for a named file such as `category.ron`, that file).
    pub(crate) path: PathBuf,
    /// Its place in the kind's folder.
    pub(crate) name: ResourceName,
    /// File or folder.
    pub(crate) shape: Shape,
}

/// Every resource of `kind` under `folder`, sorted by path. A missing folder holds nothing; an unreadable sub-folder
/// is skipped, since the shelf cannot name a resource in it.
pub(crate) fn scan(folder: &Path, kind: ResourceKind) -> Vec<Found> {
    let mut walk = Walk { root: folder, kind, found: Vec::new(), folders: Vec::new() };
    walk.dir(folder, 0);
    let mut found = walk.found;
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found
}

/// THE FOLDERS OF A NESTED KIND IN `home`: every sub-folder its walk enters, by its place in the kind's folder, sorted,
/// an empty one too, so a person's new empty category is a place to save into, as released. A kind that does not nest
/// has none.
#[must_use]
pub fn folders_of(home: &crate::Home, kind: ResourceKind) -> Vec<ResourceName> {
    let folder = home.folder(crate::Folder::Resource(kind));
    let mut walk = Walk { root: &folder, kind, found: Vec::new(), folders: Vec::new() };
    walk.dir(&folder, 0);
    let mut folders = walk.folders;
    folders.sort();
    folders
}

/// One walk of a kind's folder.
struct Walk<'a> {
    /// The kind's folder: names are relative to it.
    root: &'a Path,
    /// The kind walked.
    kind: ResourceKind,
    /// What was found so far.
    found: Vec<Found>,
    /// The sub-folders entered so far.
    folders: Vec<ResourceName>,
}

impl Walk<'_> {
    /// Walk one folder at `depth` below the kind's folder.
    fn dir(&mut self, dir: &Path, depth: usize) {
        let Ok(entries) = fs::read_dir(dir) else { return };
        let rule = self.kind.entries();
        for entry in entries.flatten() {
            let path = entry.path();
            let file_name = entry.file_name().to_string_lossy().into_owned();
            if file_name.starts_with('.') {
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(&path) else { continue };
            let is_dir = meta.is_dir();
            let is_file = meta.is_file() || (meta.file_type().is_symlink() && path.is_file());
            let Some(relative) = path.strip_prefix(self.root).ok().and_then(name_of) else { continue };
            if is_file && rule.takes_file(&file_name) {
                let name = match rule {
                    EntryRule::Named { .. } => relative.rsplit_once('/').map(|(parent, _)| parent.to_owned()),
                    EntryRule::Files { .. } | EntryRule::FilesOrFolders { .. } | EntryRule::Folders => {
                        Some(without_extension(&relative))
                    }
                };
                if let Some(name) = name.as_deref().and_then(ResourceName::new) {
                    self.found.push(Found { path, name, shape: Shape::File });
                }
            } else if is_file && rule.mistakes_file(&file_name) {
                let wanted = rule.save_extension().unwrap_or_default();
                if let Some(name) = ResourceName::new(&without_extension(&relative)) {
                    self.found.push(Found { path, name, shape: Shape::Mistaken { wanted } });
                }
            } else if is_dir && rule.takes_folder() {
                if let Some(name) = ResourceName::new(&relative) {
                    self.found.push(Found { path, name, shape: Shape::Folder });
                }
            } else if is_dir && self.kind.depth() == Depth::Nested && depth < MAX_DEPTH {
                self.folders.extend(ResourceName::new(&relative));
                self.dir(&path, depth + 1);
            }
        }
    }
}

/// The content of a found entry, refused unread past `limits`.
pub(crate) fn read_found(found: &Found, limits: Limits) -> Result<ResourceBytes, Refusal> {
    match found.shape {
        Shape::File => read_file(&found.path, limits).map(ResourceBytes::File),
        Shape::Folder => {
            let mut read = FolderRead { root: &found.path, limits, files: BTreeMap::new(), total: 0 };
            read.dir(&found.path, 0)?;
            Ok(ResourceBytes::Folder(read.files))
        }
        Shape::Mistaken { wanted } => Err(Refusal::at(
            with_path(key!("home-wrong-extension"), &found.path).with("wanted", Arg::Text(format!(".{wanted}"))),
            &found.path,
        )),
    }
}

/// The bytes of the file `path`, refused unread past `limits`.
pub(crate) fn read_file(path: &Path, limits: Limits) -> Result<Vec<u8>, Refusal> {
    let size = fs::metadata(path).map_err(|error| Refusal::read_failed(path, &error))?.len();
    if size > limits.max_bytes {
        return Err(too_big(path, limits));
    }
    fs::read(path).map_err(|error| Refusal::read_failed(path, &error))
}

/// One read of a folder resource, within its limits.
struct FolderRead<'a> {
    /// The resource's folder: names are relative to it.
    root: &'a Path,
    /// The most it may hold.
    limits: Limits,
    /// The files read, by relative name.
    files: BTreeMap<String, Vec<u8>>,
    /// Their bytes together.
    total: u64,
}

impl FolderRead<'_> {
    /// Read every file under `dir`, refusing past the limits.
    fn dir(&mut self, dir: &Path, depth: usize) -> Result<(), Refusal> {
        let entries = fs::read_dir(dir).map_err(|error| Refusal::read_failed(dir, &error))?;
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else { continue };
            if meta.is_dir() {
                if depth < MAX_DEPTH {
                    self.dir(&path, depth + 1)?;
                }
                continue;
            }
            if !meta.is_file() {
                continue;
            }
            let Some(name) = path.strip_prefix(self.root).ok().and_then(name_of) else { continue };
            let entries_now = qymcad_value::count32(self.files.len());
            if entries_now >= self.limits.max_entries {
                let phrase = with_path(key!("home-too-many-files"), self.root)
                    .with("limit", Arg::count(self.limits.max_entries));
                return Err(Refusal::at(phrase, self.root));
            }
            if self.total.saturating_add(meta.len()) > self.limits.max_bytes {
                return Err(too_big(self.root, self.limits));
            }
            let bytes = fs::read(&path).map_err(|error| Refusal::read_failed(&path, &error))?;
            self.total = self.total.saturating_add(byte_count(&bytes));
            self.files.insert(name, bytes);
        }
        Ok(())
    }
}

/// The refusal of a resource past its size limit, the limit said in whole kilobytes.
pub(crate) fn too_big(path: &Path, limits: Limits) -> Refusal {
    let phrase: Phrase = with_path(key!("home-too-big"), path).with("kilobytes", Arg::count(limits.max_bytes / 1024));
    Refusal::at(phrase, path)
}
