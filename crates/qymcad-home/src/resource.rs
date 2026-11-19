//! What a resource kind declares, and the records a shelf holds.
//!
//! A kind implements [`Resource`]: its [`ResourceKind`], its size [`Limits`] and ONE reader from bytes. The same
//! reader runs for a built-in, for a person's file, before a save and in the checks, so a file the program writes is a
//! file it reads, and a built-in that does not read is refused the same way a person's file is.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use include_dir::{Dir, DirEntry};
use qymcad_phrase::Phrase;
use serde::{Deserialize, Serialize};

use crate::{Depth, EntryRule, Refusal, ResourceKind};

/// The stable id of a resource: what a setting stores to name it (`dark`, `flat`, `boards/Type-C charger`). Not
/// empty, no control character, no leading or trailing space.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ResourceId(String);

impl ResourceId {
    /// An id from text; none when the text is empty, holds a control character or starts or ends with a space.
    #[must_use]
    pub fn new(text: &str) -> Option<ResourceId> {
        let fit = !text.is_empty() && !text.chars().any(char::is_control) && text.trim() == text;
        fit.then(|| ResourceId(text.to_owned()))
    }

    /// The id of a resource the program itself declares by a literal (`dark`, `default`). Not checked here, so it can
    /// be a factory value; every such literal is a plain lower-case word, and the checks of each resource crate read
    /// every built-in id back through [`ResourceId::new`].
    #[must_use]
    pub fn declared(literal: &'static str) -> ResourceId {
        ResourceId(literal.to_owned())
    }

    /// The id as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ResourceId {
    type Error = NotAnId;

    fn try_from(text: String) -> Result<ResourceId, NotAnId> {
        ResourceId::new(&text).ok_or(NotAnId)
    }
}

impl From<ResourceId> for String {
    fn from(id: ResourceId) -> String {
        id.0
    }
}

/// Text that is not a [`ResourceId`]: empty, with a control character, or with spaces at its ends. Met only by the
/// reader of a stored record, whose own refusal is what reaches the person; its text is for the reader's error chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotAnId;

impl std::fmt::Display for NotAnId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("not a resource id")
    }
}

/// Where a resource lies inside its kind's folder: the `/`-separated path without extension (`boards/Type-C
/// charger`), or the category folder a `category.ron` describes (`motors/geared`). A kind whose id is its file name
/// reads it from here; most kinds read their id from their content and ignore it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ResourceName(String);

impl ResourceName {
    /// A name from a `/`-separated relative path; none when a part is empty, `.` or `..`, or holds a `\`.
    #[must_use]
    pub fn new(relative: &str) -> Option<ResourceName> {
        let fit =
            relative.split('/').all(|part| !part.is_empty() && part != "." && part != ".." && !part.contains('\\'));
        fit.then(|| ResourceName(relative.to_owned()))
    }

    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The last part: the file stem or the folder name.
    #[must_use]
    pub fn last(&self) -> &str {
        self.0.rsplit('/').next().unwrap_or(&self.0)
    }

    /// Every part but the last: the category path, empty at the top of the folder.
    #[must_use]
    pub fn parent(&self) -> &str {
        self.0.rsplit_once('/').map_or("", |(parent, _)| parent)
    }
}

/// The most a resource may weigh before it is read. A file past these is refused unread, so a stray archive in a
/// resource folder cannot take the program's memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// The most bytes, all files of a folder resource together.
    pub max_bytes: u64,
    /// The most files a folder resource holds.
    pub max_entries: u32,
}

/// The content of a resource as read from its file or folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResourceBytes {
    /// A resource that is one file.
    File(Vec<u8>),
    /// A resource that is a folder: every file inside by its `/`-separated relative name.
    Folder(BTreeMap<String, Vec<u8>>),
}

impl ResourceBytes {
    /// The bytes of every file together.
    #[must_use]
    pub fn total(&self) -> u64 {
        match self {
            ResourceBytes::File(bytes) => byte_count(bytes),
            ResourceBytes::Folder(files) => files.values().map(|bytes| byte_count(bytes.as_slice())).sum(),
        }
    }

    /// How many files the content is.
    #[must_use]
    pub fn entries(&self) -> usize {
        match self {
            ResourceBytes::File(_) => 1,
            ResourceBytes::Folder(files) => files.len(),
        }
    }
}

/// The length of a byte slice as `u64`, saturating on a platform whose `usize` is wider.
pub(crate) fn byte_count(bytes: &[u8]) -> u64 {
    u64::try_from(bytes.len()).unwrap_or(u64::MAX)
}

/// A kind of resource: what it is, how much it may weigh, and the one reader that makes it from bytes.
pub trait Resource: Sized {
    /// The kind, which names its folder and which entries of the folder are its resources.
    const KIND: ResourceKind;
    /// The most a resource of this kind may weigh before it is read.
    const LIMITS: Limits;

    /// The resource from its bytes: the one validator of the kind, used for built-ins, for a person's files, before a
    /// save and by the checks.
    ///
    /// # Errors
    ///
    /// A refusal that says why the bytes are not a resource of this kind.
    fn read(bytes: ResourceBytes) -> Result<Self, Refusal>;

    /// The resource from its bytes and its place in the folder. A kind whose id or title is its file name (a
    /// template, a library part) reads it here; every other kind keeps this default, which ignores the name.
    ///
    /// # Errors
    ///
    /// The refusal of [`Resource::read`].
    fn read_named(_name: &ResourceName, bytes: ResourceBytes) -> Result<Self, Refusal> {
        Self::read(bytes)
    }

    /// The stable id of the resource.
    fn id(&self) -> ResourceId;
}

/// Where a shelved resource came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// Built into the program.
    BuiltIn,
    /// The person's folder of the program.
    User {
        /// The file or folder.
        path: PathBuf,
    },
    /// The portable folder beside the program.
    Portable {
        /// The file or folder.
        path: PathBuf,
    },
}

impl Source {
    /// The file or folder of a person's resource; none for a built-in.
    #[must_use]
    pub fn path(&self) -> Option<&Path> {
        match self {
            Source::BuiltIn => None,
            Source::User { path } | Source::Portable { path } => Some(path),
        }
    }
}

/// Whether a resource's id is met more than once on its shelf. The first one met is the one used; every later one is
/// listed with this mark, so the person sees it and why it is not used, rather than one of the two vanishing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Conflict {
    /// The id is met only here, or here first.
    None,
    /// A built-in resource has this id; the built-in is the one used.
    SameIdAsBuiltIn,
    /// Another file of the person has this id and was met first.
    SameIdAsUser {
        /// That file.
        other: PathBuf,
    },
}

/// A resource on its shelf, with where it came from and whether its id is used by another.
#[derive(Clone, Debug)]
pub struct Shelved<T> {
    /// The resource.
    pub item: T,
    /// Where it came from.
    pub source: Source,
    /// Whether its id is taken by one met before it.
    pub conflict: Conflict,
}

/// A file or folder of a resource folder that did not read, with the words for why.
#[derive(Clone, Debug, PartialEq)]
pub struct Rejected {
    /// The file or folder, or the name of a built-in.
    pub path: PathBuf,
    /// Why it was not taken.
    pub why: Phrase,
}

/// A resource built into the program: its place in its folder and its bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuiltIn {
    /// The place, as it would lie in a person's folder of the kind.
    pub name: ResourceName,
    /// The content.
    pub bytes: ResourceBytes,
}

impl BuiltIn {
    /// Every resource of `kind` in an embedded folder, found by the same rules as in a person's folder: the kind's
    /// entries, at the top or (for a nested kind) at any depth below. Hidden entries (starting with `.`) are skipped.
    #[must_use]
    pub fn all_in(dir: &Dir<'_>, kind: ResourceKind) -> Vec<BuiltIn> {
        let mut found = Vec::new();
        collect(dir, dir.path(), kind, &mut found);
        found.sort_by(|a, b| a.name.cmp(&b.name));
        found
    }
}

/// Walk one embedded folder, collecting the entries of `kind`.
fn collect(dir: &Dir<'_>, root: &Path, kind: ResourceKind, found: &mut Vec<BuiltIn>) {
    let rule = kind.entries();
    for entry in dir.entries() {
        let path = entry.path();
        let Some(relative) = path.strip_prefix(root).ok().and_then(name_of) else { continue };
        let hidden = path.file_name().is_some_and(|name| name.to_string_lossy().starts_with('.'));
        if hidden {
            continue;
        }
        match entry {
            DirEntry::File(file) => {
                let file_name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
                if !rule.takes_file(&file_name) {
                    continue;
                }
                let name = match rule {
                    EntryRule::Named { .. } => relative.rsplit_once('/').map(|(parent, _)| parent.to_owned()),
                    EntryRule::Files { .. } | EntryRule::FilesOrFolders { .. } | EntryRule::Folders => {
                        Some(without_extension(&relative))
                    }
                };
                if let Some(name) = name.as_deref().and_then(ResourceName::new) {
                    found.push(BuiltIn { name, bytes: ResourceBytes::File(file.contents().to_vec()) });
                }
            }
            DirEntry::Dir(sub) => {
                if rule.takes_folder() {
                    if let Some(name) = ResourceName::new(&relative) {
                        let mut files = BTreeMap::new();
                        folder_files(sub, sub.path(), &mut files);
                        found.push(BuiltIn { name, bytes: ResourceBytes::Folder(files) });
                    }
                } else if kind.depth() == Depth::Nested {
                    collect(sub, root, kind, found);
                }
            }
        }
    }
}

/// Every file under an embedded folder by its name relative to `root`.
fn folder_files(dir: &Dir<'_>, root: &Path, files: &mut BTreeMap<String, Vec<u8>>) {
    for entry in dir.entries() {
        match entry {
            DirEntry::File(file) => {
                if let Some(name) = file.path().strip_prefix(root).ok().and_then(name_of) {
                    files.insert(name, file.contents().to_vec());
                }
            }
            DirEntry::Dir(sub) => folder_files(sub, root, files),
        }
    }
}

/// The `/`-separated name of a path already made relative to its folder; none for an empty path or one with a part
/// that is not a plain name.
pub(crate) fn name_of(relative: &Path) -> Option<String> {
    let parts: Option<Vec<String>> = relative
        .components()
        .map(|part| match part {
            Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
            Component::Prefix(_) | Component::RootDir | Component::CurDir | Component::ParentDir => None,
        })
        .collect();
    let parts = parts?;
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// A relative name without the extension of its last part.
pub(crate) fn without_extension(relative: &str) -> String {
    let last_start = relative.rfind('/').map_or(0, |slash| slash + 1);
    match relative[last_start..].rfind('.') {
        Some(dot) if dot > 0 => relative[..last_start + dot].to_owned(),
        Some(_) | None => relative.to_owned(),
    }
}
