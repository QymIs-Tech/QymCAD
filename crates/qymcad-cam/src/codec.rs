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

/// A file of version 1: its parts kept no place ([`crate::v1`]).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SectionFileV1 {
    #[expect(dead_code, reason = "read by `VersionOnly` first; named here so the file's every field is known")]
    version: u32,
    section: crate::v1::SectionV1,
}

/// A file of version 2: its parts kept no measure, it kept no setup and no operation ([`crate::v2`]).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SectionFileV2 {
    #[expect(dead_code, reason = "read by `VersionOnly` first; named here so the file's every field is known")]
    version: u32,
    section: crate::v2::SectionV2,
}

/// A file of version 3 or 4: every operation held its own cutter ([`crate::v4`]).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SectionFileV4 {
    #[expect(dead_code, reason = "read by `VersionOnly` first; named here so the file's every field is known")]
    version: u32,
    section: crate::v4::SectionV4,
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
/// [`CamRefusal::Unreadable`] for bytes that are no section, or a section that does not hold its invariants;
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
    // the steps of the versions in order: 1 -> 2 -> 3 -> 5 -> 6 -> 7; version 4 added kinds of operation and changed
    // none of version 3, so a file of version 3 is read as one of version 4, and both take the step that puts their
    // cutters in the table of tools
    let section = match head.version {
        1 => {
            let file: SectionFileV1 = ron::de::from_bytes(bytes).map_err(|_| CamRefusal::Unreadable)?;
            file.section.raised().raised()
        }
        2 => {
            let file: SectionFileV2 = ron::de::from_bytes(bytes).map_err(|_| CamRefusal::Unreadable)?;
            file.section.raised()
        }
        3 | 4 => {
            let file: SectionFileV4 = ron::de::from_bytes(bytes).map_err(|_| CamRefusal::Unreadable)?;
            file.section.raised(head.version).map_err(|_| CamRefusal::Unreadable)?
        }
        // version 6 kept a kit with each setup where version 5 kept the id of its controller, and a setup of now with
        // none is written for the machine of the project; version 7 the side a setup cuts from and the curves of a
        // contour and of a pocket where they kept chains of edges: each reads from its stored form ([`crate::Setup`],
        // [`crate::ContourRecord`]) - the controller a kit of no machine, no side the top, one chain a list of one; a
        // manual step among the operations is a row version 7 alone writes, and a file naming no active setup opens on
        // the last made
        5..=SECTION_VERSION => {
            let file: SectionFile = ron::de::from_bytes(bytes).map_err(|_| CamRefusal::Unreadable)?;
            file.section
        }
        _ => return Err(CamRefusal::Unreadable),
    };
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

/// A FIELD AN OLDER VERSION WROTE BARE, read as an option of the stored form of now: the one reading of a field a
/// version step made optional.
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

/// Why a record kept in a file in a stored form is none: the field of now and the field of an older version both, or
/// neither.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StoredFault {
    /// A setup of both a kit and a controller.
    NoKit,
    /// A contour, a pocket or a facing kept by none of its shapes, or by two at once: a facing names its curves or the
    /// part whose top it goes down to.
    NoChains,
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
            StoredFault::NoKit => f.write_str("a setup names both a kit and a controller"),
            StoredFault::NoChains => {
                f.write_str("a contour, a pocket or a facing names none of what it is cut on, or two kinds of it")
            }
            StoredFault::NoSource => f.write_str("curves or holes name neither a copy nor a sketch, or both"),
            StoredFault::NoShape => f.write_str("a part names neither a body nor a sheet, both, or no thickness"),
            StoredFault::NoRow => f.write_str("a row of the plan is neither an operation nor a manual step, or both"),
            StoredFault::BadWords => f.write_str("the words of a manual step are blank or too long"),
            StoredFault::NoFace => f.write_str("a setup sets its parts down on a face of no direction"),
        }
    }
}
