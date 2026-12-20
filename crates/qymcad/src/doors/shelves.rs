//! THE PERSON'S SHELF OF RESOURCES a workbench reads: the [`ShelfDoor`] the program implements over the shelves it
//! loads from the home at the start - the controllers a setup writes its programs for, the machines it is cut on, the
//! libraries of cutters, of materials and of templates of operations - the built-in ones and the person's own from
//! their folder (no template is built in: each is the person's own). The one job owned here: each resource read by
//! its kind's own reader when the shelf is loaded and kept with its name and its bytes, a file that does not read said
//! and left off, one whose id was met before left off; and a change a workbench asks of the person's folder, after
//! which its kind is read again, as it is when its folder changes on the disk under the program. What the reader read
//! is kept with the bytes ([`ShelfRead`]), so a workbench that asks in every frame reads nothing again; the shelf knows
//! no kind's shape.

use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;
use std::path::PathBuf;

use qymcad_cam::TemplateLibrary;
use qymcad_home::{
    BuiltIn, Conflict, Home, Limits, Refusal, Rejected, Resource, ResourceBytes, ResourceId, ResourceKind,
    ResourceName, ResourceShelf, Source, Wake, Watcher,
};
use qymcad_phrase::{Arg, DisplayName, Key, Notice, Phrase, Tone, key};
use qymcad_post::{Controller, Machine};
use qymcad_tool::{ShelfDoor, ShelfFile, ShelfFrom, ShelfItem, ShelfRead, ShelfRef};
use qymcad_tooling::{HolderLibrary, Library, MaterialLibrary, Shelvable, ToolLibrary};

/// The kinds the shelf holds: the controllers, the profiles of machines, the libraries of cutters, of holders, of
/// materials and of templates of operations.
const KINDS: [ResourceKind; 6] = [
    ResourceKind::Controller,
    ResourceKind::Machine,
    ResourceKind::ToolLibrary,
    ResourceKind::HolderLibrary,
    ResourceKind::MaterialLibrary,
    ResourceKind::OpTemplate,
];

/// The shelves of the person's resources a workbench reads.
pub(crate) struct ResourceShelves {
    /// The resources of each kind of [`KINDS`]: the built-in ones, then the person's.
    items: BTreeMap<ResourceKind, Vec<ShelfItem>>,
    /// The files of the person's that did not read, each said with its file and why.
    told: Vec<Notice>,
    /// The watcher of the folders of [`KINDS`]: a file put in, edited or taken out by hand is read in a frame, with
    /// no restart.
    watcher: Watcher,
}

impl ResourceShelves {
    /// The shelves of `home`, read now, watched from now on; `wake` wakes the window after a change on the disk.
    pub(crate) fn of(home: &Home, wake: Box<Wake>) -> ResourceShelves {
        // the watcher's first look is taken before the folders are read: a file changed between the two is read again
        let watcher = Watcher::start_waking(home, &KINDS, wake);
        let mut told = Vec::new();
        let items = KINDS.into_iter().map(|kind| (kind, loaded_of(home, kind, &mut told))).collect();
        ResourceShelves { items, told, watcher }
    }

    /// THE KINDS WHOSE FOLDER CHANGED ON THE DISK SINCE THE LAST LOOK read again - a file a person put in, edited or
    /// took out by hand - and the words of every file that stopped reading since it was last said; `None` when no
    /// folder changed, or the change was the program's own write, which left the shelf as it is now.
    pub(crate) fn reread(&mut self, home: &Home) -> Option<Vec<Notice>> {
        let changed: BTreeSet<ResourceKind> = self.watcher.drain().into_iter().map(|event| event.kind).collect();
        if changed.is_empty() {
            return None;
        }
        let mut unread = Vec::new();
        let mut differs = false;
        for kind in changed {
            let now = loaded_of(home, kind, &mut unread);
            // a look that found the program's own write finds the shelf as the write left it: no change to tell
            differs |= !self.items.get(&kind).is_some_and(|held| Lists { held, now: &now }.same());
            self.items.insert(kind, now);
        }
        unread.retain(|notice| !self.told.contains(notice));
        self.told.extend(unread.iter().cloned());
        (differs || !unread.is_empty()).then_some(unread)
    }

    /// THE FILES OF THE PERSON'S THAT DID NOT READ, each said with its file and why, as the start says a scheme not
    /// read: the file is left off the shelf.
    pub(crate) fn told(&self) -> Vec<Notice> {
        self.told.clone()
    }

    /// THE CHANGE `ask` OF THE PERSON'S FOLDER in `home` carried out by the one engine of resources
    /// ([`ResourceShelf::save`], [`ResourceShelf::remove`]), and the shelf of its kind as the folder stands after it:
    /// what is asked of the shelf next reads the change, with no restart. The words of what was done, after those of
    /// every file that stopped reading since it was last said.
    ///
    /// # Errors
    ///
    /// The bytes do not read as their kind, a built-in one is named, the disk refuses, or the kind is none this shelf
    /// holds; nothing is changed.
    pub(crate) fn change(&mut self, home: &Home, ask: ShelfDo) -> Result<Vec<Notice>, Refusal> {
        let kind = match &ask {
            ShelfDo::Save(file) => file.kind,
            ShelfDo::Remove(gone) => gone.kind,
            ShelfDo::Import(import) => import.kind,
        };
        let mut unread = Vec::new();
        let change = Change { home, ask, unread: &mut unread, items: &mut self.items };
        let changed =
            by_kind(kind, change).unwrap_or_else(|| Err(Refusal::new(Phrase::new(key!("shelf-kind-not-changed")))));
        let done = Notice { tone: Tone::Done, phrase: changed? };
        unread.retain(|notice| !self.told.contains(notice));
        self.told.extend(unread.iter().cloned());
        unread.push(done);
        Ok(unread)
    }
}

/// The list of a kind the shelf held and the one read now.
struct Lists<'a> {
    /// As the shelf held it.
    held: &'a [ShelfItem],
    /// As the folder reads now.
    now: &'a [ShelfItem],
}

impl Lists<'_> {
    /// Whether they hold the same files: their ids, whose they are and their bytes, in order.
    fn same(&self) -> bool {
        let same = |one: &ShelfItem, other: &ShelfItem| {
            one.id == other.id && one.from == other.from && one.bytes == other.bytes
        };
        self.held.len() == self.now.len() && (0..self.held.len()).all(|at| same(&self.held[at], &self.now[at]))
    }
}

/// WHAT IS DONE WITH A KIND THE SHELF HOLDS, by the type its reader reads and its built-in resources: the one place a
/// kind is told its reader ([`by_kind`]).
trait OnKind {
    /// What it gives.
    type Out;

    /// It done with the kind of `T`, whose built-in resources are `built_in`.
    fn on<T: Shown>(self, built_in: &[BuiltIn]) -> Self::Out;
}

/// `visit` DONE WITH `kind` by its reader and its built-in resources; `None` for a kind this shelf does not hold.
fn by_kind<V: OnKind>(kind: ResourceKind, visit: V) -> Option<V::Out> {
    match kind {
        ResourceKind::Controller => Some(visit.on::<Controller>(&qymcad_post::built_in_controllers())),
        ResourceKind::Machine => Some(visit.on::<Machine>(&qymcad_post::built_in_machines())),
        ResourceKind::ToolLibrary => Some(visit.on::<ToolLibrary>(&qymcad_tooling::built_in_tool_libraries())),
        ResourceKind::HolderLibrary => Some(visit.on::<HolderLibrary>(&qymcad_tooling::built_in_holder_libraries())),
        ResourceKind::MaterialLibrary => {
            Some(visit.on::<MaterialLibrary>(&qymcad_tooling::built_in_material_libraries()))
        }
        ResourceKind::OpTemplate => Some(visit.on::<TemplateLibrary>(&[])),
        ResourceKind::Scheme
        | ResourceKind::IconTheme
        | ResourceKind::Template
        | ResourceKind::LibraryPart
        | ResourceKind::LibraryCategory
        | ResourceKind::Font
        | ResourceKind::SettingsProfile
        | ResourceKind::Dictionary => None,
    }
}

/// The shelf of a kind loaded from the disk.
struct Load<'a> {
    /// The folder of the person.
    home: &'a Home,
    /// What is said of the files of the folder that do not read.
    told: &'a mut Vec<Notice>,
}

impl OnKind for Load<'_> {
    type Out = Vec<ShelfItem>;

    fn on<T: Shown>(self, built_in: &[BuiltIn]) -> Vec<ShelfItem> {
        loaded::<T>(self.home, built_in, self.told)
    }
}

/// THE SHELF OF `kind` loaded from `home` with its built-in resources, every file that did not read said in `told`;
/// empty for a kind this shelf does not hold.
fn loaded_of(home: &Home, kind: ResourceKind, told: &mut Vec<Notice>) -> Vec<ShelfItem> {
    by_kind(kind, Load { home, told }).unwrap_or_default()
}

/// A CHANGE OF THE PERSON'S FOLDER the program carries out: what a workbench asked (`qymcad_tool::ShelfAsk`), an import with
/// the file the person chose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ShelfDo {
    /// Write a file of the person's.
    Save(ShelfFile),
    /// Remove a file of the person's.
    Remove(ShelfRef),
    /// Bring a file into the person's folder.
    Import(ShelfImport),
}

/// A file the person chose to bring into their folder of a kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ShelfImport {
    /// The kind.
    pub(crate) kind: ResourceKind,
    /// The file.
    pub(crate) path: PathBuf,
}

/// A change of the person's folder to carry out.
struct Change<'a> {
    /// The folder of the person.
    home: &'a Home,
    /// The change.
    ask: ShelfDo,
    /// What is said of the files of the folder that do not read.
    unread: &'a mut Vec<Notice>,
    /// The shelves, the one of the kind changed made what it holds after the change.
    items: &'a mut BTreeMap<ResourceKind, Vec<ShelfItem>>,
}

impl OnKind for Change<'_> {
    type Out = Result<Phrase, Refusal>;

    /// The change carried out on the shelf of the kind of `T`, read from the disk as it stands now, and its list made
    /// what the shelf holds after it.
    fn on<T: Shown>(self, built_in: &[BuiltIn]) -> Result<Phrase, Refusal> {
        let mut before = ResourceShelf::<KeptFile<T>>::load(self.home, built_in);
        let said = match self.ask {
            ShelfDo::Save(file) => {
                let bytes = ResourceBytes::File(file.bytes);
                let id = before.save(self.home, KeptFile::<T>::read(bytes.clone())?, bytes)?;
                let path = before.get(&id).and_then(|shelved| shelved.source.path()).map(|path| path.display());
                let path = path.map_or_else(String::new, |path| path.to_string());
                Phrase::new(key!("resource-written")).with("path", Arg::Text(path))
            }
            ShelfDo::Import(import) => {
                let id = before.import(self.home, &import.path)?;
                let name = before.get(&id).map(|shelved| shelved.item.name.clone());
                let name = name.map_or_else(|| Arg::Text(id.as_str().to_owned()), Arg::from);
                Phrase::new(key!("resource-imported")).with("name", name)
            }
            ShelfDo::Remove(gone) => {
                let name = before.get(&gone.id).map(|shelved| shelved.item.name.clone());
                before.remove(self.home, &gone.id)?;
                let name = name.map_or_else(|| Arg::Text(gone.id.as_str().to_owned()), Arg::from);
                Phrase::new(key!("resource-deleted")).with("name", name)
            }
        };
        // the folder read again as a fresh look reads it, in its order: the look of the watcher that finds this write
        // finds the shelf as it is
        self.items.insert(T::KIND, loaded::<T>(self.home, built_in, self.unread));
        Ok(said)
    }
}

/// The shelf of the kind of `T` loaded from `home` and `built_in`, every file that did not read said in `told`.
fn loaded<T: Shown>(home: &Home, built_in: &[BuiltIn], told: &mut Vec<Notice>) -> Vec<ShelfItem> {
    let shelf = ResourceShelf::<KeptFile<T>>::load(home, built_in);
    told.extend(unread_said(&shelf));
    shown(shelf)
}

/// What is said of the files of `shelf` that did not read.
fn unread_said<T: Shown>(shelf: &ResourceShelf<KeptFile<T>>) -> impl Iterator<Item = Notice> + '_ {
    shelf.rejected.iter().map(|rejected| rejected_said(rejected, T::UNREAD))
}

/// What a workbench reads of `shelf`: every resource whose id no earlier one took.
fn shown<T: Shown>(shelf: ResourceShelf<KeptFile<T>>) -> Vec<ShelfItem> {
    shelf
        .items
        .into_iter()
        .filter(|shelved| shelved.conflict == Conflict::None)
        .map(|shelved| ShelfItem {
            id: shelved.item.id,
            name: shelved.item.name,
            from: match shelved.source {
                Source::BuiltIn => ShelfFrom::BuiltIn,
                Source::User { .. } | Source::Portable { .. } => ShelfFrom::Own,
            },
            bytes: shelved.item.bytes,
            read: shelved.item.read,
        })
        .collect()
}

/// THE WORDS OF A FILE THAT DID NOT READ: `failed` with its file and why - the one way the start says a resource of the
/// person's not read, a scheme as a controller or a library.
pub(crate) fn rejected_said(rejected: &Rejected, failed: Key) -> Notice {
    let file = rejected.path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let error = Arg::List(vec![Arg::Text(file), Arg::Phrase(Box::new(rejected.why.clone()))]);
    Notice { tone: Tone::Error, phrase: Phrase::new(failed).with("error", error) }
}

impl ShelfDoor for ResourceShelves {
    fn items(&self, kind: ResourceKind) -> &[ShelfItem] {
        self.items.get(&kind).map_or(&[], Vec::as_slice)
    }
}

/// A resource the shelf keeps: the name it shows.
trait Shown: Resource + Send + Sync + 'static {
    /// The words a file of the kind that does not read is said by.
    const UNREAD: Key;

    /// The name shown in a list.
    fn shown(&self) -> DisplayName;
}

impl Shown for Controller {
    const UNREAD: Key = key!("controller-load-failed");

    fn shown(&self) -> DisplayName {
        DisplayName::Given(self.name().to_owned())
    }
}

impl Shown for Machine {
    const UNREAD: Key = key!("machine-load-failed");

    fn shown(&self) -> DisplayName {
        Machine::shown(self)
    }
}

impl<R: Shelvable> Shown for Library<R> {
    const UNREAD: Key = key!("tooling-load-failed");

    fn shown(&self) -> DisplayName {
        Library::shown(self)
    }
}

/// A resource as the shelf keeps it: read by the kind's own reader, kept with its name and the bytes it was read from.
struct KeptFile<T> {
    /// Its id.
    id: ResourceId,
    /// Its name.
    name: DisplayName,
    /// Its bytes.
    bytes: ResourceBytes,
    /// What was read of them: the resource as its kind's reader made it.
    read: ShelfRead,
    /// The kind it was read as.
    kind: PhantomData<T>,
}

impl<T: Shown> KeptFile<T> {
    /// The file of `item`, read from `bytes`.
    fn of(item: T, bytes: ResourceBytes) -> KeptFile<T> {
        KeptFile { id: item.id(), name: item.shown(), bytes, read: ShelfRead::new(item), kind: PhantomData }
    }
}

impl<T: Shown> Resource for KeptFile<T> {
    const KIND: ResourceKind = T::KIND;
    const LIMITS: Limits = T::LIMITS;

    fn read(bytes: ResourceBytes) -> Result<KeptFile<T>, Refusal> {
        let item = T::read(bytes.clone())?;
        Ok(KeptFile::of(item, bytes))
    }

    fn read_named(name: &ResourceName, bytes: ResourceBytes) -> Result<KeptFile<T>, Refusal> {
        let item = T::read_named(name, bytes.clone())?;
        Ok(KeptFile::of(item, bytes))
    }

    fn id(&self) -> ResourceId {
        self.id.clone()
    }
}
