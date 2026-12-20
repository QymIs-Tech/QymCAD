//! The one engine every resource kind is read, saved and removed by.
//!
//! A shelf holds the built-in resources first, then the person's (or the portable folder's) in the order of their
//! paths. The first resource met with an id is the one used; every later one with the same id stays on the shelf with
//! its [`Conflict`], so the person sees both and why one is not used. Every file that did not read is a [`Rejected`]
//! with its words. Reported behaviour: two scheme files with the same id both loaded and the one used depended on the
//! order the folder was listed in; a built-in icon theme that failed to load was dropped without a word.

use std::fs;
use std::path::{Path, PathBuf};

use qymcad_phrase::{Arg, Key, Phrase, key};

use crate::refusal::with_path;
use crate::scan::{read_file, read_found, scan, too_big};
use crate::{
    BuiltIn, Conflict, Depth, EntryRule, Folder, Home, Refusal, Rejected, Resource, ResourceBytes, ResourceId,
    ResourceName, Shelved, Source, safe_file_stem, write_atomically, write_folder_atomically,
};

/// The most numbered names tried for a new file whose name is taken (`name-2` .. `name-999`). Past that the save is
/// refused rather than a file overwritten.
const MAX_NUMBERED: u32 = 999;

/// The resources of one kind: what was read, and what was not.
#[derive(Clone, Debug)]
pub struct ResourceShelf<T: Resource> {
    /// Every resource read, built-ins first, then the person's by path.
    pub items: Vec<Shelved<T>>,
    /// Every file or built-in that did not read, with why.
    pub rejected: Vec<Rejected>,
}

impl<T: Resource> ResourceShelf<T> {
    /// Read the built-ins and the kind's folder of `home` (the portable one when the kind travels with the program).
    /// Nothing is refused as a whole: every entry that does not read is listed in [`ResourceShelf::rejected`].
    #[must_use]
    pub fn load(home: &Home, built_in: &[BuiltIn]) -> ResourceShelf<T> {
        let mut shelf = ResourceShelf { items: Vec::new(), rejected: Vec::new() };
        for resource in built_in {
            match T::read_named(&resource.name, resource.bytes.clone()) {
                Ok(item) => shelf.items.push(Shelved { item, source: Source::BuiltIn, conflict: Conflict::None }),
                Err(refusal) => {
                    shelf.rejected.push(Rejected { path: PathBuf::from(resource.name.as_str()), why: refusal.phrase });
                }
            }
        }
        let folder = home.folder(Folder::Resource(T::KIND));
        let portable = home.is_portable_for(T::KIND);
        for found in scan(&folder, T::KIND) {
            let read = read_found(&found, T::LIMITS).and_then(|bytes| T::read_named(&found.name, bytes));
            match read {
                Ok(item) => {
                    let source = if portable {
                        Source::Portable { path: found.path }
                    } else {
                        Source::User { path: found.path }
                    };
                    shelf.items.push(Shelved { item, source, conflict: Conflict::None });
                }
                Err(refusal) => shelf.rejected.push(Rejected { path: found.path, why: refusal.phrase }),
            }
        }
        shelf.mark_conflicts();
        shelf
    }

    /// The resource used for `id`: the first met with it.
    #[must_use]
    pub fn get(&self, id: &ResourceId) -> Option<&Shelved<T>> {
        self.items.iter().find(|shelved| shelved.conflict == Conflict::None && &shelved.item.id() == id)
    }

    /// THE FILE `path` OF THE PERSON'S BROUGHT INTO THEIR FOLDER of the kind: read within the kind's limits, read as
    /// the item, and written as a new file ([`ResourceShelf::save`]). An import never writes over a file of theirs: one
    /// of the same id is refused, named, for the person to rename or delete first.
    ///
    /// # Errors
    ///
    /// A refusal when the file cannot be read, is past the kind's limits, does not read as the item, holds the id of a
    /// file of the person's or of a built-in one, or the write fails.
    pub fn import(&mut self, home: &Home, path: &Path) -> Result<ResourceId, Refusal> {
        // a refusal that names no file names the one brought in
        let named = |refusal: Refusal| Refusal { path: refusal.path.or_else(|| Some(path.to_path_buf())), ..refusal };
        let bytes = ResourceBytes::File(read_file(path, T::LIMITS)?);
        // read as a file of the folder of that name is read: a kind may take its id from the name
        let name = path.file_stem().and_then(|stem| stem.to_str()).and_then(ResourceName::new);
        let read = match &name {
            Some(name) => T::read_named(name, bytes.clone()),
            None => T::read(bytes.clone()),
        };
        let item = read.map_err(named)?;
        let id = item.id();
        if self.own_entry(&id).is_some() {
            return Err(Refusal::at(said_id(key!("home-import-id-held"), &id), path));
        }
        self.save(home, item, bytes).map_err(named)
    }

    /// Save a resource into the person's folder of its kind and put it on the shelf. `bytes` are what is written;
    /// they must read back as a resource with the item's id, so a file the program writes is one it reads.
    ///
    /// The file is the item's own when it already has one; a new one is named by [`safe_file_stem`] of the id, with
    /// a number added when that name is taken by another file, never overwriting it.
    ///
    /// # Errors
    ///
    /// A refusal when the bytes do not read as the item, are past the kind's limits, are of the wrong shape for the
    /// kind, when a built-in has the id, when no free name is left, or when the write fails.
    pub fn save(&mut self, home: &Home, item: T, bytes: ResourceBytes) -> Result<ResourceId, Refusal> {
        let id = item.id();
        let folder = home.folder(Folder::Resource(T::KIND));
        if bytes.total() > T::LIMITS.max_bytes {
            return Err(too_big(&folder, T::LIMITS));
        }
        let name = name_for(&id).ok_or_else(|| Refusal::new(said_id(key!("home-id-not-a-name"), &id)))?;
        let reread = T::read_named(&name, bytes.clone())?;
        if reread.id() != id {
            return Err(Refusal::new(said_id(key!("home-bytes-not-the-item"), &id)));
        }
        if self.items.iter().any(|shelved| shelved.source == Source::BuiltIn && shelved.item.id() == id) {
            return Err(Refusal::new(said_id(key!("home-built-in-kept"), &id)));
        }
        let own = self.own_entry(&id);
        let path = match own.and_then(|index| self.items.get(index)).and_then(|shelved| shelved.source.path()) {
            Some(path) => path.to_path_buf(),
            None => free_path::<T>(&folder, &id, &bytes)?,
        };
        match bytes {
            ResourceBytes::File(content) => write_atomically(&path, &content)?,
            ResourceBytes::Folder(files) => write_folder_atomically(&path, &files)?,
        }
        let source = if home.is_portable_for(T::KIND) { Source::Portable { path } } else { Source::User { path } };
        let shelved = Shelved { item, source, conflict: Conflict::None };
        match own.and_then(|index| self.items.get_mut(index)) {
            Some(slot) => *slot = shelved,
            None => self.items.push(shelved),
        }
        self.mark_conflicts();
        Ok(id)
    }

    /// Remove the person's resource with `id` from the disk and the shelf: the first of theirs with that id, so a
    /// file in conflict with a built-in can be removed.
    ///
    /// # Errors
    ///
    /// A refusal when only a built-in has the id, when nothing has it, when its file is outside the kind's folder,
    /// or when the removal fails.
    pub fn remove(&mut self, home: &Home, id: &ResourceId) -> Result<(), Refusal> {
        let Some(index) = self.own_entry(id) else {
            let built_in =
                self.items.iter().any(|shelved| shelved.source == Source::BuiltIn && &shelved.item.id() == id);
            let key = if built_in { key!("home-built-in-kept") } else { key!("home-no-such-resource") };
            return Err(Refusal::new(said_id(key, id)));
        };
        let folder = home.folder(Folder::Resource(T::KIND));
        let Some(path) = self.items.get(index).and_then(|shelved| shelved.source.path()).map(Path::to_path_buf) else {
            return Err(Refusal::new(said_id(key!("home-built-in-kept"), id)));
        };
        if !path.starts_with(&folder) {
            return Err(Refusal::at(with_path(key!("home-outside-folder"), &path), &path));
        }
        let removed = if path.is_dir() { fs::remove_dir_all(&path) } else { fs::remove_file(&path) };
        removed.map_err(|error| Refusal::remove_failed(&path, &error))?;
        self.items.remove(index);
        self.mark_conflicts();
        Ok(())
    }

    /// The index of the first resource with `id` that is the person's, not a built-in.
    fn own_entry(&self, id: &ResourceId) -> Option<usize> {
        self.items.iter().position(|shelved| shelved.source != Source::BuiltIn && &shelved.item.id() == id)
    }

    /// Mark every resource whose id was met before it.
    fn mark_conflicts(&mut self) {
        let mut first: Vec<FirstSeen> = Vec::new();
        for shelved in &mut self.items {
            let id = shelved.item.id();
            let earlier = first.iter().find(|seen| seen.id == id).map(|seen| match seen.source.path() {
                None => Conflict::SameIdAsBuiltIn,
                Some(other) => Conflict::SameIdAsUser { other: other.to_path_buf() },
            });
            shelved.conflict = if let Some(conflict) = earlier {
                conflict
            } else {
                first.push(FirstSeen { id, source: shelved.source.clone() });
                Conflict::None
            };
        }
    }
}

/// The first resource met with an id.
struct FirstSeen {
    /// The id.
    id: ResourceId,
    /// Where that resource came from.
    source: Source,
}

/// A phrase with the id as the person's text.
fn said_id(key: Key, id: &ResourceId) -> Phrase {
    Phrase::new(key).with("id", Arg::Text(id.as_str().to_owned()))
}

/// The place an id is saved at: its `/`-separated parts each made a safe stem for a nested kind, the whole id one
/// stem for a flat kind.
fn name_for(id: &ResourceId) -> Option<ResourceName> {
    ResourceName::new(id.as_str()).or_else(|| ResourceName::new(safe_file_stem(id.as_str()).as_str()))
}

/// A path for a new file or folder of `id` that no file holds yet.
fn free_path<T: Resource>(folder: &Path, id: &ResourceId, bytes: &ResourceBytes) -> Result<PathBuf, Refusal> {
    let rule = T::KIND.entries();
    let parts: Vec<String> = match T::KIND.depth() {
        Depth::Nested => id.as_str().split('/').map(|part| safe_file_stem(part).as_str().to_owned()).collect(),
        Depth::Flat => vec![safe_file_stem(id.as_str()).as_str().to_owned()],
    };
    let Some((last, parents)) = parts.split_last() else {
        return Err(Refusal::new(said_id(key!("home-id-not-a-name"), id)));
    };
    let base = parents.iter().fold(folder.to_path_buf(), |path, part| path.join(part));
    let suffix = match (rule, bytes) {
        (EntryRule::Named { name }, ResourceBytes::File(_)) => Suffix::Inside(name),
        (EntryRule::Files { .. } | EntryRule::FilesOrFolders { .. }, ResourceBytes::File(_)) => {
            Suffix::Extension(rule.save_extension().unwrap_or_default())
        }
        (EntryRule::FilesOrFolders { .. } | EntryRule::Folders, ResourceBytes::Folder(_)) => Suffix::Folder,
        (EntryRule::Files { .. } | EntryRule::Named { .. }, ResourceBytes::Folder(_))
        | (EntryRule::Folders, ResourceBytes::File(_)) => {
            return Err(Refusal::new(said_id(key!("home-wrong-shape"), id)));
        }
    };
    for number in 1..=MAX_NUMBERED {
        let stem = if number == 1 { last.clone() } else { format!("{last}-{number}") };
        let path = match suffix {
            Suffix::Extension(extension) => base.join(format!("{stem}.{extension}")),
            Suffix::Folder => base.join(&stem),
            Suffix::Inside(name) => base.join(&stem).join(name),
        };
        if !path.exists() {
            return Ok(path);
        }
    }
    Err(Refusal::at(Phrase::new(key!("home-no-free-name")), &base))
}

/// What follows the stem of a saved resource.
#[derive(Clone, Copy)]
enum Suffix {
    /// A file with this extension.
    Extension(&'static str),
    /// A folder.
    Folder,
    /// A file of this name inside a folder of the stem.
    Inside(&'static str),
}
