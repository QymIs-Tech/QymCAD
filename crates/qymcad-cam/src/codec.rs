//! The bytes of the CAM section: the main file of the add-on's section in the bundle. The one job owned here: read and
//! write the section, with a version of its own beside the data, so a change of the CAM's data never raises the schema
//! of the document. Empty bytes are the section of a document that holds none yet.

use serde::{Deserialize, Serialize};

use crate::{CamRefusal, CamSection};

/// The version of the section this build writes and reads.
pub const SECTION_VERSION: u32 = 1;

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
/// [`CamRefusal::Unreadable`] for bytes that are no section, or a section that does not hold its invariants; [`CamRefusal::Newer`] for a section of a later version.
pub fn read_section(bytes: &[u8]) -> Result<CamSection, CamRefusal> {
    if bytes.is_empty() {
        return Ok(CamSection::default());
    }
    let head: VersionOnly = ron::de::from_bytes(bytes).map_err(|_| CamRefusal::Unreadable)?;
    if head.version > SECTION_VERSION {
        return Err(CamRefusal::Newer { found: head.version, reads: SECTION_VERSION });
    }
    let file: SectionFile = ron::de::from_bytes(bytes).map_err(|_| CamRefusal::Unreadable)?;
    // checked once where it enters: a section whose ids, bodies or counts do not hold is no section of this program
    if file.section.whole() { Ok(file.section) } else { Err(CamRefusal::Unreadable) }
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
