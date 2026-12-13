//! THE PERSON'S SHELF OF RESOURCES a workbench reads: the [`ShelfDoor`] the program implements over the shelves it
//! loads from the home at the start - the controllers a setup writes its programs for, the machines it is cut on, the
//! libraries of cutters and of materials - the built-in ones and the person's own from their folder. The one job owned
//! here: each resource read by its kind's own reader when the shelf is loaded and kept with its name and its bytes, a
//! file that does not read said and left off, one whose id was met before left off. A workbench reads the bytes again
//! by its own reader of the kind: the shelf knows no kind's shape.

use std::marker::PhantomData;

use qymcad_home::{
    BuiltIn, Conflict, Home, Limits, Refusal, Rejected, Resource, ResourceBytes, ResourceId, ResourceKind,
    ResourceName, ResourceShelf, Source,
};
use qymcad_phrase::{Arg, DisplayName, Key, Notice, Phrase, Tone, key};
use qymcad_post::{Controller, Machine};
use qymcad_tool::{ShelfDoor, ShelfFrom, ShelfItem};
use qymcad_tooling::{MaterialLibrary, ToolLibrary};

/// The shelves of the person's resources a workbench reads.
pub(crate) struct ResourceShelves {
    /// The controllers: the built-in ones, then the person's.
    controllers: Vec<ShelfItem>,
    /// The profiles of machines.
    machines: Vec<ShelfItem>,
    /// The libraries of cutters.
    tools: Vec<ShelfItem>,
    /// The libraries of materials.
    materials: Vec<ShelfItem>,
    /// The files of the person's that did not read, each said with its file and why.
    told: Vec<Notice>,
}

impl ResourceShelves {
    /// The shelves of `home`, read now.
    pub(crate) fn of(home: &Home) -> ResourceShelves {
        let mut told = Vec::new();
        let controllers =
            loaded::<Controller>(home, &qymcad_post::built_in_controllers(), key!("controller-load-failed"), &mut told);
        let machines =
            loaded::<Machine>(home, &qymcad_post::built_in_machines(), key!("machine-load-failed"), &mut told);
        let tools = loaded::<ToolLibrary>(
            home,
            &qymcad_tooling::built_in_tool_libraries(),
            key!("tooling-load-failed"),
            &mut told,
        );
        let materials = loaded::<MaterialLibrary>(
            home,
            &qymcad_tooling::built_in_material_libraries(),
            key!("tooling-load-failed"),
            &mut told,
        );
        ResourceShelves { controllers, machines, tools, materials, told }
    }

    /// THE FILES OF THE PERSON'S THAT DID NOT READ, each said with its file and why, as the start says a scheme not
    /// read: the file is left off the shelf.
    pub(crate) fn told(&self) -> Vec<Notice> {
        self.told.clone()
    }
}

/// The shelf of the kind of `T` loaded from `home` and `built_in`, every file that did not read said by `failed`.
fn loaded<T: Shown>(home: &Home, built_in: &[BuiltIn], failed: Key, told: &mut Vec<Notice>) -> Vec<ShelfItem> {
    let shelf = ResourceShelf::<KeptFile<T>>::load(home, built_in);
    told.extend(shelf.rejected.iter().map(|rejected| rejected_said(rejected, failed)));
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
            ResourceKind::MaterialLibrary => &self.materials,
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
trait Shown: Resource {
    /// The name shown in a list.
    fn shown(&self) -> DisplayName;
}

impl Shown for Controller {
    fn shown(&self) -> DisplayName {
        DisplayName::Given(self.name().to_owned())
    }
}

impl Shown for Machine {
    fn shown(&self) -> DisplayName {
        Machine::shown(self)
    }
}

impl Shown for ToolLibrary {
    fn shown(&self) -> DisplayName {
        ToolLibrary::shown(self)
    }
}

impl Shown for MaterialLibrary {
    fn shown(&self) -> DisplayName {
        MaterialLibrary::shown(self)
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
    /// The kind it was read as.
    kind: PhantomData<T>,
}

impl<T: Shown> KeptFile<T> {
    /// The file of `item`, read from `bytes`.
    fn of(item: &T, bytes: ResourceBytes) -> KeptFile<T> {
        KeptFile { id: item.id(), name: item.shown(), bytes, kind: PhantomData }
    }
}

impl<T: Shown> Resource for KeptFile<T> {
    const KIND: ResourceKind = T::KIND;
    const LIMITS: Limits = T::LIMITS;

    fn read(bytes: ResourceBytes) -> Result<KeptFile<T>, Refusal> {
        let item = T::read(bytes.clone())?;
        Ok(KeptFile::of(&item, bytes))
    }

    fn read_named(name: &ResourceName, bytes: ResourceBytes) -> Result<KeptFile<T>, Refusal> {
        let item = T::read_named(name, bytes.clone())?;
        Ok(KeptFile::of(&item, bytes))
    }

    fn id(&self) -> ResourceId {
        self.id.clone()
    }
}
