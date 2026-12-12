//! What a tool reads besides the document that the program keeps outside it - the faces a text can be written with,
//! the words the person reads a phrase as - and the file a tool asks the person to choose. The one job owned here: a
//! tool reads the fonts and the words through one door each and asks for a file through one effect, so no tool scans
//! folders, holds a catalogue or opens a dialog itself.

use std::path::Path;
use std::sync::Arc;

use qymcad_fonts::{FontFace, FontRefusal, FontShelf, FontSource, LABEL_FONT};
use qymcad_phrase::{DisplayName, Phrase};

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

/// The words the person reads a phrase as, in the language chosen: what a tool compares a name it offers with the names
/// the tree shows ([`crate::usual::name_apart`]). Implemented by the program over its catalogue; a tool reads it as
/// [`crate::ToolRead::words`].
pub trait ShownWords {
    /// The words of `phrase`.
    fn say(&self, phrase: &Phrase) -> String;

    /// The words of the shown name `name`: a name typed as it is, a name the program made as [`ShownWords::say`] says
    /// its phrase - what a name a tool offers or searches for is compared with.
    fn name(&self, name: &DisplayName) -> String {
        name.said(&|phrase| self.say(phrase))
    }
}

/// The words of a program that holds no catalogue (a check): a phrase is read as its key and arguments written out, so
/// two phrases read alike exactly when they are equal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoWords;

impl ShownWords for NoWords {
    fn say(&self, phrase: &Phrase) -> String {
        format!("{phrase:?}")
    }
}
