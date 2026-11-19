//! Why a font file was not taken, and the one read of a font file that every door of the crate goes through.

use std::fs;
use std::path::{Path, PathBuf};

use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

/// One mebibyte.
const MIB: u64 = 1024 * 1024;

/// The largest font file read, in bytes. The largest file of a common Linux desktop, the Noto Sans CJK collection
/// (`NotoSansCJK-Regular.ttc`), measures 19 484 784 bytes; a limit of three times that keeps every real font and
/// refuses a file chosen by mistake before it is read whole.
pub const LARGEST_FONT_FILE: u64 = 64 * MIB;

/// Why a font file was not taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FontRefusal {
    /// The file could not be read: it is gone, or the program may not read it.
    Unreadable {
        /// The file.
        path: PathBuf,
    },
    /// The file is larger than [`LARGEST_FONT_FILE`].
    TooBig {
        /// The file.
        path: PathBuf,
        /// Its size, in whole mebibytes.
        megabytes: u64,
    },
    /// The file holds no face a font parser can read.
    NotAFont {
        /// The file.
        path: PathBuf,
    },
}

impl Said for FontRefusal {
    fn phrase(&self) -> Phrase {
        match self {
            FontRefusal::Unreadable { path } => Phrase::new(key!("font-unreadable")).with("path", Arg::path(path)),
            FontRefusal::TooBig { path, megabytes } => Phrase::new(key!("font-too-big"))
                .with("path", Arg::path(path))
                .with("megabytes", Arg::count(*megabytes))
                .with("limit", Arg::count(LARGEST_FONT_FILE / MIB)),
            FontRefusal::NotAFont { path } => Phrase::new(key!("font-not-a-font")).with("path", Arg::path(path)),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            FontRefusal::Unreadable { .. } => Tone::Error,
            FontRefusal::TooBig { .. } | FontRefusal::NotAFont { .. } => Tone::Refusal,
        }
    }
}

/// The bytes of a font file, refused past [`LARGEST_FONT_FILE`] before they are read.
pub(crate) fn read_font_file(path: &Path) -> Result<Vec<u8>, FontRefusal> {
    let unreadable = || FontRefusal::Unreadable { path: path.to_owned() };
    let size = fs::metadata(path).map_err(|_| unreadable())?.len();
    if size > LARGEST_FONT_FILE {
        return Err(FontRefusal::TooBig { path: path.to_owned(), megabytes: size / MIB });
    }
    fs::read(path).map_err(|_| unreadable())
}
