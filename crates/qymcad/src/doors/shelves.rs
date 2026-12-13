//! THE PERSON'S SHELF OF RESOURCES a workbench reads: the [`ShelfDoor`] the program implements over the shelves it
//! loads from the home at the start - the controllers a setup writes its programs for, the built-in ones and the
//! person's own from their folder. The one job owned here: each resource read by its kind's own reader when the shelf
//! is loaded and kept with its bytes, a file that does not read said and left off, one whose id was met before left
//! off. A workbench reads the bytes again by its own reader of the kind: the shelf knows no kind's shape.

use qymcad_home::{
    Conflict, Home, Limits, Refusal, Rejected, Resource, ResourceBytes, ResourceId, ResourceKind, ResourceName,
    ResourceShelf, Source,
};
use qymcad_phrase::{Arg, Notice, Phrase, Tone, key};
use qymcad_post::Controller;
use qymcad_tool::{ShelfDoor, ShelfFrom, ShelfItem};

/// The shelves of the person's resources a workbench reads.
pub(crate) struct ResourceShelves {
    /// The controllers: the built-in ones, then the person's.
    controllers: Vec<ShelfItem>,
    /// The files of the person's that did not read, each said with its file and why.
    told: Vec<Notice>,
}

impl ResourceShelves {
    /// The shelves of `home`, read now.
    pub(crate) fn of(home: &Home) -> ResourceShelves {
        let shelf = ResourceShelf::<ControllerFile>::load(home, &qymcad_post::built_in_controllers());
        let told = shelf.rejected.iter().map(rejected_said).collect();
        let controllers = shelf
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
            .collect();
        ResourceShelves { controllers, told }
    }
}

impl ResourceShelves {
    /// THE FILES OF THE PERSON'S THAT DID NOT READ, each said with its file and why, as the start says a scheme not
    /// read: the file is left off the shelf.
    pub(crate) fn told(&self) -> Vec<Notice> {
        self.told.clone()
    }
}

/// The words of a file of a controller that did not read: its file and why.
fn rejected_said(rejected: &Rejected) -> Notice {
    let file = rejected.path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let error = Arg::List(vec![Arg::Text(file), Arg::Phrase(Box::new(rejected.why.clone()))]);
    Notice { tone: Tone::Error, phrase: Phrase::new(key!("controller-load-failed")).with("error", error) }
}

impl ShelfDoor for ResourceShelves {
    fn items(&self, kind: ResourceKind) -> &[ShelfItem] {
        match kind {
            ResourceKind::Controller => &self.controllers,
            ResourceKind::Scheme
            | ResourceKind::IconTheme
            | ResourceKind::Template
            | ResourceKind::LibraryPart
            | ResourceKind::LibraryCategory
            | ResourceKind::Font
            | ResourceKind::SettingsProfile
            | ResourceKind::Dictionary
            | ResourceKind::Machine => &[],
        }
    }
}

/// A controller as the shelf keeps it: read by the controller's own reader, kept with the bytes it was read from.
struct ControllerFile {
    /// Its id.
    id: ResourceId,
    /// Its name.
    name: String,
    /// Its bytes.
    bytes: ResourceBytes,
}

impl ControllerFile {
    /// The file of `controller`, read from `bytes`.
    fn of(controller: &Controller, bytes: ResourceBytes) -> ControllerFile {
        ControllerFile { id: controller.id().clone(), name: controller.name().to_owned(), bytes }
    }
}

impl Resource for ControllerFile {
    const KIND: ResourceKind = <Controller as Resource>::KIND;
    const LIMITS: Limits = <Controller as Resource>::LIMITS;

    fn read(bytes: ResourceBytes) -> Result<ControllerFile, Refusal> {
        let controller = <Controller as Resource>::read(bytes.clone())?;
        Ok(ControllerFile::of(&controller, bytes))
    }

    fn read_named(name: &ResourceName, bytes: ResourceBytes) -> Result<ControllerFile, Refusal> {
        let controller = <Controller as Resource>::read_named(name, bytes.clone())?;
        Ok(ControllerFile::of(&controller, bytes))
    }

    fn id(&self) -> ResourceId {
        self.id.clone()
    }
}
