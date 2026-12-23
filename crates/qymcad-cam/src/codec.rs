//! The bytes of the CAM section: the main file of the add-on's section in the bundle. The one job owned here: read and
//! write the section, with a version of its own beside the data, so a change of the CAM's data never raises the schema
//! of the document. Empty bytes are the section of a document that holds none yet.

use qymcad_math::work::{self, WorkKind};
use serde::{Deserialize, Serialize};

use crate::{CamRefusal, CamSection};

/// The version of the section this build writes and reads.
pub const SECTION_VERSION: u32 = 7;

/// The file as written: its version beside the data.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SectionFile {
    version: u32,
    section: CamSection,
}

/// The version of a file alone, read first, so a newer file is refused by its version and not by a field this build
/// lacks.
#[derive(Deserialize)]
struct VersionOnly {
    version: u32,
}

/// The section read from `bytes`.
///
/// # Errors
///
/// [`CamRefusal::Unreadable`] for bytes that are no section of this version, or one that does not hold its invariants;
/// [`CamRefusal::Newer`] for a section of a later version.
pub fn read_section(bytes: &[u8]) -> Result<CamSection, CamRefusal> {
    if bytes.is_empty() {
        return Ok(CamSection::default());
    }
    work::did(WorkKind::SectionRead, 1);
    let head: VersionOnly = ron::de::from_bytes(bytes).map_err(|_| CamRefusal::Unreadable)?;
    if head.version > SECTION_VERSION {
        return Err(CamRefusal::Newer { found: head.version, reads: SECTION_VERSION });
    }
    if head.version < SECTION_VERSION {
        return Err(CamRefusal::Unreadable);
    }
    let SectionFile { section, .. } = ron::de::from_bytes(bytes).map_err(|_| CamRefusal::Unreadable)?;
    // checked once where it enters: a section whose ids, bodies or counts do not hold is no section of this program
    if section.whole() { Ok(section) } else { Err(CamRefusal::Unreadable) }
}

/// The bytes of `section`.
///
/// # Errors
///
/// [`CamRefusal::Unwritable`]: the writer refused the value.
pub fn write_section(section: &CamSection) -> Result<Vec<u8>, CamRefusal> {
    let file = SectionFile { version: SECTION_VERSION, section: section.clone() };
    ron::ser::to_string_pretty(&file, ron::ser::PrettyConfig::default())
        .map(String::into_bytes)
        .map_err(|_| CamRefusal::Unwritable)
}

/// A FIELD OF AN OPTION WRITTEN BARE, with no mark of an option around it: one of the two shapes a record is kept by.
pub(crate) fn bare<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(read: D) -> Result<Option<T>, D::Error> {
    T::deserialize(read).map(Some)
}

/// A field read by [`bare`] written as it is read: with no mark of an option around it.
#[expect(clippy::ref_option, reason = "the shape `serialize_with` calls")]
pub(crate) fn write_bare<S: serde::Serializer, T: Serialize>(field: &Option<T>, write: S) -> Result<S::Ok, S::Error> {
    match field {
        Some(held) => held.serialize(write),
        None => write.serialize_none(),
    }
}

/// A FIELD WRITTEN WITH THE MARK OF AN OPTION around it, though it is always there: read without the mark.
pub(crate) fn marked<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(read: D) -> Result<T, D::Error> {
    Option::deserialize(read)?.ok_or_else(|| serde::de::Error::custom(StoredFault::NoChains))
}

/// A field read by [`marked`] written as it is read.
pub(crate) fn write_marked<S: serde::Serializer, T: Serialize>(field: &T, write: S) -> Result<S::Ok, S::Error> {
    write.serialize_some(field)
}

/// Why a record kept in a file in a stored form is none: two of the shapes it is kept by at once, or neither.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StoredFault {
    /// A contour or a pocket kept with no curves, and a facing kept by neither its curves nor the part whose top it goes
    /// down to, or by both.
    NoChains,
    /// A pocket of bottoms of its takings, not one to each.
    BottomsUnlike,
    /// Curves or holes taken from neither a copy nor a sketch, or from both.
    NoSource,
    /// A part of neither a body nor a sheet, of both, or a sheet of a thickness no sheet has.
    NoShape,
    /// A row of the plan of neither an operation nor a manual step, or both.
    NoRow,
    /// The words of a manual step are none a person could give it.
    BadWords,
    /// A face a setup sets its parts down on whose way out lays no frame.
    NoFace,
}

impl std::fmt::Display for StoredFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StoredFault::NoChains => {
                f.write_str("a contour, a pocket or a facing names none of what it is cut on, or two kinds of it")
            }
            StoredFault::BottomsUnlike => f.write_str("a pocket keeps bottoms of its curves, not one to each"),
            StoredFault::NoSource => f.write_str("curves or holes name neither a copy nor a sketch, or both"),
            StoredFault::NoShape => f.write_str("a part names neither a body nor a sheet, both, or no thickness"),
            StoredFault::NoRow => f.write_str("a row of the plan is neither an operation nor a manual step, or both"),
            StoredFault::BadWords => f.write_str("the words of a manual step are blank or too long"),
            StoredFault::NoFace => f.write_str("a setup sets its parts down on a face of no direction"),
        }
    }
}
