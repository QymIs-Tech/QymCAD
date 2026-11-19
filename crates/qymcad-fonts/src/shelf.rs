//! The faces of the machine: the walk over the font folders, one row per face, and the face a text tool falls back
//! to. The one job owned here is listing faces; their bytes in use are [`crate::FontCache`]'s.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use qymcad_curve2::text::{FaceName, face_name, faces_in};

use crate::FontRefusal;
use crate::refusal::read_font_file;

/// The bundled face of the view cube, axis and dimension labels: Liberation Sans Bold, under the SIL Open Font
/// License beside it in `assets/fonts/`. It is also the face a text tool writes with on a machine with no fonts.
pub const LABEL_FONT: &[u8] = include_bytes!("../../../assets/fonts/LiberationSans-Bold.ttf");

/// The families a text tool falls back to, in order, when the person chose none: the plain sans faces of the common
/// systems. A list of families rather than of file paths, so a face is found wherever the system keeps it.
const FALLBACK_FAMILIES: &[&str] = &["DejaVu Sans", "Open Sans", "Liberation Sans", "Arial", "Noto Sans"];

/// The style of a plain face.
const PLAIN_STYLES: &[&str] = &["Regular", "Book", "Normal"];

/// The file extensions of font files: a font folder also holds licences, caches and notes, which are no error.
const FONT_EXTENSIONS: &[&str] = &["ttf", "otf", "ttc", "otc"];

/// The style of the plain face of a family: the face a family is taken by when only its name is given (the field of
/// the text tool, the row of the window of the fonts written back as a family).
pub const PLAIN_STYLE: &str = "Regular";

/// Where a face's bytes come from.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FontSource {
    /// A font file.
    File {
        /// The file.
        path: PathBuf,
    },
    /// [`LABEL_FONT`], baked into the program.
    Bundled,
}

/// A face a person can write with. A file is not a face: a `.ttc` collection holds several, each its own family and
/// style, so the index travels with the source everywhere.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontFace {
    /// The family the face names itself by.
    pub family: String,
    /// The style ("Bold Italic").
    pub style: String,
    /// Where its bytes are.
    pub source: FontSource,
    /// The face within the file.
    pub index: u32,
    /// What tells the face from a namesake, when one exists: its file name. Two files calling themselves the same
    /// are ordinary (a `.ttf` and an `.otf` edition), and two identical rows tell nothing about which is taken.
    pub note: Option<String>,
}

/// What makes two faces the same: the same names in a file of the same size. Copies of one font in several folders
/// are one row; symbolic links are caught earlier, by the real path of a folder.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Sameness {
    family: String,
    style: String,
    index: u32,
    length: usize,
}

/// The name a namesake shares.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Shared {
    family: String,
    style: String,
}

/// Every face of the machine, sorted by family and style.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FontShelf {
    faces: Vec<FontFace>,
}

impl FontShelf {
    /// Every face under `folders` and the folders inside them, in the order given. Blocking: the walk reads the names
    /// out of every file (measured: 536 ms for 232 faces), so the caller runs it as a job, never inside a frame. A
    /// file that cannot be read or is not a font is passed over: a font folder holds licences and notes too.
    #[must_use]
    pub fn scan(folders: &[PathBuf]) -> FontShelf {
        let mut faces = Vec::new();
        let mut seen_folders: BTreeSet<PathBuf> = BTreeSet::new();
        let mut same: BTreeSet<Sameness> = BTreeSet::new();
        let mut queue: VecDeque<PathBuf> = folders.iter().cloned().collect();
        while let Some(folder) = queue.pop_front() {
            // A font tree is full of symbolic links; a folder reached twice would list its faces twice.
            let real = fs::canonicalize(&folder).unwrap_or_else(|_| folder.clone());
            if !seen_folders.insert(real) {
                continue;
            }
            let Ok(listing) = fs::read_dir(&folder) else { continue };
            let mut paths: Vec<PathBuf> = listing.flatten().map(|item| item.path()).collect();
            paths.sort();
            for path in paths {
                if path.is_dir() {
                    queue.push_back(path);
                } else if is_font_name(&path)
                    && let Ok(bytes) = read_font_file(&path)
                {
                    let found = faces_of(&bytes, &FontSource::File { path });
                    faces.extend(found.into_iter().filter(|face| {
                        same.insert(Sameness {
                            family: face.family.clone(),
                            style: face.style.clone(),
                            index: face.index,
                            length: bytes.len(),
                        })
                    }));
                }
            }
        }
        FontShelf::from_faces(faces)
    }

    /// A shelf of faces found elsewhere (files the person chose), sorted and with namesakes noted.
    #[must_use]
    pub fn from_faces(mut faces: Vec<FontFace>) -> FontShelf {
        faces.sort_by_cached_key(shelf_place);
        let mut namesakes: BTreeMap<Shared, usize> = BTreeMap::new();
        for face in &faces {
            *namesakes.entry(Shared { family: face.family.clone(), style: face.style.clone() }).or_default() += 1;
        }
        for face in &mut faces {
            let shared = Shared { family: face.family.clone(), style: face.style.clone() };
            if namesakes.get(&shared).is_some_and(|count| *count > 1) {
                face.note = file_name(&face.source);
            }
        }
        FontShelf { faces }
    }

    /// The faces, by family and then style, ignoring case.
    #[must_use]
    pub fn faces(&self) -> &[FontFace] {
        &self.faces
    }

    /// The faces of one file the person chose. The family comes out of the file, not its name: a label keeps the
    /// family it was written in, and that is what is looked for again on another machine.
    ///
    /// # Errors
    ///
    /// [`FontRefusal`] when the file cannot be read, is too big, or holds no face.
    pub fn read_file(path: &Path) -> Result<Vec<FontFace>, FontRefusal> {
        let bytes = read_font_file(path)?;
        let faces = faces_of(&bytes, &FontSource::File { path: path.to_owned() });
        if faces.is_empty() { Err(FontRefusal::NotAFont { path: path.to_owned() }) } else { Ok(faces) }
    }

    /// The face a text tool writes with when the person chose none: the first plain face of the fallback families,
    /// else the first plain face of the shelf, else its first face, else the bundled label face, so a machine with
    /// no fonts still writes. Chosen from the scanned list, so finding it starts no process.
    #[must_use]
    pub fn fallback(&self) -> FontFace {
        let plain = |face: &&FontFace| PLAIN_STYLES.contains(&face.style.as_str());
        FALLBACK_FAMILIES
            .iter()
            .find_map(|family| self.faces.iter().filter(plain).find(|face| face.family == *family))
            .or_else(|| self.faces.iter().find(plain))
            .or_else(|| self.faces.first())
            .cloned()
            .unwrap_or_else(label_face)
    }
}

/// The bundled label face.
fn label_face() -> FontFace {
    let name = face_name(LABEL_FONT, 0)
        .unwrap_or_else(|| FaceName { family: "Liberation Sans".to_owned(), style: "Bold".to_owned() });
    FontFace { family: name.family, style: name.style, source: FontSource::Bundled, index: 0, note: None }
}

/// Every face a parser reads in `bytes`.
fn faces_of(bytes: &[u8], source: &FontSource) -> Vec<FontFace> {
    (0..faces_in(bytes))
        .filter_map(|index| {
            let name = face_name(bytes, index)?;
            Some(FontFace { family: name.family, style: name.style, source: source.clone(), index, note: None })
        })
        .collect()
}

/// True for a file named like a font.
fn is_font_name(path: &Path) -> bool {
    path.extension()
        .and_then(OsStr::to_str)
        .is_some_and(|extension| FONT_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str()))
}

/// The file name of a face's source.
fn file_name(source: &FontSource) -> Option<String> {
    match source {
        FontSource::File { path } => path.file_name().map(|name| name.to_string_lossy().into_owned()),
        FontSource::Bundled => None,
    }
}

/// Where a face stands on the shelf: family, then style, ignoring case; then the source, so the order is the same on
/// every run. The fields compare in the order they are written.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct ShelfPlace {
    family: String,
    style: String,
    source: FontSource,
    index: u32,
}

/// The place of a face on the shelf.
fn shelf_place(face: &FontFace) -> ShelfPlace {
    ShelfPlace {
        family: face.family.to_lowercase(),
        style: face.style.to_lowercase(),
        source: face.source.clone(),
        index: face.index,
    }
}
