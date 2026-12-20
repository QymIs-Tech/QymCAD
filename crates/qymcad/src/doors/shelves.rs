//! THE PERSON'S SHELF OF RESOURCES a workbench reads: the [`ShelfDoor`] the program implements over the shelves it
//! loads from the home at the start - the controllers a setup writes its programs for, the machines it is cut on, the
//! libraries of cutters, of materials and of templates of operations - the built-in ones and the person's own from
//! their folder (no template is built in: each is the person's own). The one job owned here: each resource read by
//! its kind's own reader when the shelf is loaded and kept with its name and its bytes, a file that does not read said
//! and left off, one whose id was met before left off; and a change a workbench asks of the person's folder, after
//! which its kind is read again. What the reader read is kept with the bytes ([`ShelfRead`]), so a workbench that asks
//! in every frame reads nothing again; the shelf knows no kind's shape.

use std::marker::PhantomData;

use qymcad_cam::TemplateLibrary;
use qymcad_home::{
    BuiltIn, Conflict, Home, Limits, Refusal, Rejected, Resource, ResourceBytes, ResourceId, ResourceKind,
    ResourceName, ResourceShelf, Source,
};
use qymcad_phrase::{Arg, DisplayName, Key, Notice, Phrase, Tone, key};
use qymcad_post::{Controller, Machine};
use qymcad_tool::{ShelfAsk, ShelfDoor, ShelfFrom, ShelfItem, ShelfRead};
use qymcad_tooling::{HolderLibrary, Library, MaterialLibrary, Shelvable, ToolLibrary};

/// The shelves of the person's resources a workbench reads.
pub(crate) struct ResourceShelves {
    /// The controllers: the built-in ones, then the person's.
    controllers: Vec<ShelfItem>,
    /// The profiles of machines.
    machines: Vec<ShelfItem>,
    /// The libraries of cutters.
    tools: Vec<ShelfItem>,
    /// The libraries of holders.
    holders: Vec<ShelfItem>,
    /// The libraries of materials.
    materials: Vec<ShelfItem>,
    /// The libraries of templates of operations.
    templates: Vec<ShelfItem>,
    /// The files of the person's that did not read, each said with its file and why.
    told: Vec<Notice>,
}

impl ResourceShelves {
    /// The shelves of `home`, read now.
    pub(crate) fn of(home: &Home) -> ResourceShelves {
        let mut told = Vec::new();
        let controllers = loaded::<Controller>(home, &qymcad_post::built_in_controllers(), &mut told);
        let machines = loaded::<Machine>(home, &qymcad_post::built_in_machines(), &mut told);
        let tools = loaded::<ToolLibrary>(home, &qymcad_tooling::built_in_tool_libraries(), &mut told);
        let holders = loaded::<HolderLibrary>(home, &qymcad_tooling::built_in_holder_libraries(), &mut told);
        let materials = loaded::<MaterialLibrary>(home, &qymcad_tooling::built_in_material_libraries(), &mut told);
        let templates = loaded::<TemplateLibrary>(home, &[], &mut told);
        ResourceShelves { controllers, machines, tools, holders, materials, templates, told }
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
    pub(crate) fn change(&mut self, home: &Home, ask: ShelfAsk) -> Result<Vec<Notice>, Refusal> {
        let kind = match &ask {
            ShelfAsk::Save(file) => file.kind,
            ShelfAsk::Remove(gone) => gone.kind,
        };
        let mut unread = Vec::new();
        let change = Change { home, ask, unread: &mut unread };
        let changed = match kind {
            ResourceKind::Controller => {
                change.made::<Controller>(&qymcad_post::built_in_controllers(), &mut self.controllers)
            }
            ResourceKind::Machine => change.made::<Machine>(&qymcad_post::built_in_machines(), &mut self.machines),
            ResourceKind::ToolLibrary => {
                change.made::<ToolLibrary>(&qymcad_tooling::built_in_tool_libraries(), &mut self.tools)
            }
            ResourceKind::HolderLibrary => {
                change.made::<HolderLibrary>(&qymcad_tooling::built_in_holder_libraries(), &mut self.holders)
            }
            ResourceKind::MaterialLibrary => {
                change.made::<MaterialLibrary>(&qymcad_tooling::built_in_material_libraries(), &mut self.materials)
            }
            ResourceKind::OpTemplate => change.made::<TemplateLibrary>(&[], &mut self.templates),
            ResourceKind::Scheme
            | ResourceKind::IconTheme
            | ResourceKind::Template
            | ResourceKind::LibraryPart
            | ResourceKind::LibraryCategory
            | ResourceKind::Font
            | ResourceKind::SettingsProfile
            | ResourceKind::Dictionary => Err(Refusal::new(Phrase::new(key!("shelf-kind-not-changed")))),
        };
        let done = Notice { tone: Tone::Done, phrase: changed? };
        unread.retain(|notice| !self.told.contains(notice));
        self.told.extend(unread.iter().cloned());
        unread.push(done);
        Ok(unread)
    }
}

/// A change of the person's folder to carry out.
struct Change<'a> {
    /// The folder of the person.
    home: &'a Home,
    /// The change.
    ask: ShelfAsk,
    /// What is said of the files of the folder that do not read.
    unread: &'a mut Vec<Notice>,
}

impl Change<'_> {
    /// The change carried out on the shelf of the kind of `T`, read from the disk as it stands now, and `list` made
    /// what the shelf holds after it.
    fn made<T: Shown>(self, built_in: &[BuiltIn], list: &mut Vec<ShelfItem>) -> Result<Phrase, Refusal> {
        let mut loaded = ResourceShelf::<KeptFile<T>>::load(self.home, built_in);
        let said = match self.ask {
            ShelfAsk::Save(file) => {
                let bytes = ResourceBytes::File(file.bytes);
                let id = loaded.save(self.home, KeptFile::<T>::read(bytes.clone())?, bytes)?;
                let path = loaded.get(&id).and_then(|shelved| shelved.source.path()).map(|path| path.display());
                let path = path.map_or_else(String::new, |path| path.to_string());
                Phrase::new(key!("resource-written")).with("path", Arg::Text(path))
            }
            ShelfAsk::Remove(gone) => {
                let name = loaded.get(&gone.id).map(|shelved| shelved.item.name.clone());
                loaded.remove(self.home, &gone.id)?;
                let name = name.map_or_else(|| Arg::Text(gone.id.as_str().to_owned()), Arg::from);
                Phrase::new(key!("resource-deleted")).with("name", name)
            }
        };
        self.unread.extend(unread_said(&loaded));
        *list = shown(loaded);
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
        match kind {
            ResourceKind::Controller => &self.controllers,
            ResourceKind::Machine => &self.machines,
            ResourceKind::ToolLibrary => &self.tools,
            ResourceKind::HolderLibrary => &self.holders,
            ResourceKind::MaterialLibrary => &self.materials,
            ResourceKind::OpTemplate => &self.templates,
            ResourceKind::Scheme
            | ResourceKind::IconTheme
            | ResourceKind::Template
            | ResourceKind::LibraryPart
            | ResourceKind::LibraryCategory
            | ResourceKind::Font
            | ResourceKind::SettingsProfile
            | ResourceKind::Dictionary => &[],
        }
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
