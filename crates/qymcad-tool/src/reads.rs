//! What a tool reads besides the document that the program keeps outside it - the faces a text can be written with, the
//! person's shelf of resources, the words the person reads a phrase as - and the file a tool asks the person to choose.
//! The one job owned here: a tool reads the fonts, the shelf and the words through one door each and asks for a file
//! through one effect, so no tool scans folders, holds a catalogue or opens a dialog itself.

use std::any::Any;
use std::path::Path;
use std::sync::Arc;

use qymcad_fonts::{FontFace, FontRefusal, FontShelf, FontSource, LABEL_FONT};

use crate::{Code, FieldKey};

/// The faces a text can be written with, as the program keeps them: the shelf scanned off the machine, the faces of a
/// file the person chose, and the bytes of a face. Implemented by the program over its scanned shelf and its bounded
/// cache of bytes; a tool reads it as [`crate::ToolRead::fonts`].
pub trait FontDoor {
    /// Every face of the machine.
    fn shelf(&self) -> &FontShelf;

    /// The faces of a font file the person chose.
    ///
    /// # Errors
    ///
    /// [`FontRefusal`] when the file cannot be read, is too big or holds no face.
    fn faces_of_file(&self, path: &Path) -> Result<Vec<FontFace>, FontRefusal>;

    /// The bytes of a face, to trace its outlines.
    ///
    /// # Errors
    ///
    /// [`FontRefusal`] when the face's file cannot be read.
    fn bytes(&self, face: &FontFace) -> Result<Arc<[u8]>, FontRefusal>;

    /// Whether the window's fonts draw `letter`: a note is drawn in the face of the window, not traced, so a letter it
    /// has no glyph for would stand as a box on the sheet. A door with no window to ask draws every letter.
    fn window_draws(&self, _letter: char) -> bool {
        true
    }
}

/// A resource of the person's shelf as a workbench reads it: its id, the name it shows, where it came from, its bytes,
/// and what its kind's reader read of them when the shelf was loaded - so a workbench that asks in every frame reads
/// nothing again, and the shelf needs to know no kind's shape.
#[derive(Clone, Debug)]
pub struct ShelfItem {
    /// Its stable id: what a record keeps to name it.
    pub id: qymcad_home::ResourceId,
    /// The name it shows in a list: as its author wrote it, or a name of the catalogue of a built-in one.
    pub name: qymcad_phrase::DisplayName,
    /// Where it came from.
    pub from: ShelfFrom,
    /// Its bytes, as its file holds them.
    pub bytes: qymcad_home::ResourceBytes,
    /// What its kind's reader read of the bytes.
    pub read: ShelfRead,
}

/// WHAT THE READER OF A KIND READ OF THE BYTES OF A RESOURCE of the shelf, kept with them: a workbench takes it as the
/// type of its kind ([`ShelfRead::of`]). It follows the bytes it was read from.
#[derive(Clone)]
pub struct ShelfRead {
    read: Arc<dyn Any + Send + Sync>,
}

impl ShelfRead {
    /// `read` kept.
    #[must_use]
    pub fn new<T: Any + Send + Sync>(read: T) -> ShelfRead {
        ShelfRead { read: Arc::new(read) }
    }

    /// What was read, as `T`; `None` where it was read as another type.
    #[must_use]
    pub fn of<T: Any>(&self) -> Option<&T> {
        self.read.downcast_ref::<T>()
    }

    /// What was read, as `T`, shared with the shelf: for whoever keeps it past the frame. `None` where it was read as
    /// another type.
    #[must_use]
    pub fn shared<T: Any + Send + Sync>(&self) -> Option<Arc<T>> {
        Arc::clone(&self.read).downcast::<T>().ok()
    }
}

impl std::fmt::Debug for ShelfRead {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ShelfRead")
    }
}

/// Where a resource of a shelf came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShelfFrom {
    /// Built into the program.
    BuiltIn,
    /// The person's folder of resources.
    Own,
}

/// THE PERSON'S SHELF OF RESOURCES as a workbench reads it: the resources of a kind - the built-in ones first, then the
/// person's own from their folder - each read by its kind's reader when the shelf was loaded, a file that did not read
/// or whose id another took left out. Implemented by the program; a tool reads it as [`crate::ToolRead::shelves`], a
/// workbench as [`crate::BenchView::shelves`].
pub trait ShelfDoor {
    /// The resources of `kind`, in the order of the shelf.
    fn items(&self, kind: qymcad_home::ResourceKind) -> &[ShelfItem];
}

/// The font door of a program that keeps no shelf (a check, a machine whose fonts were not scanned yet): no face but
/// the bundled one, no file read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NoFonts {
    shelf: FontShelf,
}

impl NoFonts {
    /// The door.
    #[must_use]
    pub fn new() -> NoFonts {
        NoFonts::default()
    }
}

impl FontDoor for NoFonts {
    fn shelf(&self) -> &FontShelf {
        &self.shelf
    }

    fn faces_of_file(&self, path: &Path) -> Result<Vec<FontFace>, FontRefusal> {
        Err(FontRefusal::Unreadable { path: path.to_owned() })
    }

    fn bytes(&self, face: &FontFace) -> Result<Arc<[u8]>, FontRefusal> {
        match &face.source {
            FontSource::Bundled => Ok(Arc::from(LABEL_FONT)),
            FontSource::File { path } => Err(FontRefusal::Unreadable { path: path.clone() }),
        }
    }
}

/// A file a tool asks the person to choose: the frame opens the chooser ([`crate::HostEffect::ChooseFile`]) and hands
/// the file chosen back as [`crate::ToolEvent::FileChosen`]; the host puts its path into the field of words named
/// here, where the tool's hooks read it. A chooser closed with no file chosen hands nothing back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileWanted {
    /// The field of words the path of the file chosen goes into.
    pub into: FieldKey,
    /// The kinds of file offered.
    pub kinds: FileKinds,
}

/// The kinds of file a chooser offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileKinds {
    /// Font files (`.ttf`, `.otf`, `.ttc`, `.otc`), as the font crate reads them.
    Fonts,
    /// The formats of the format table with these codes.
    Formats(Vec<Code>),
}

pub use qymcad_phrase::{NoWords, ShownWords};
