//! The CAM section as version 1 wrote it, and its step to the version this build writes. The one job owned here: a
//! section saved before a part kept where its part stood read as a section of now. Version 1 kept no place: its copies
//! are laid in the frame of their bodies, where the part stands at the origin of the CAD.

use std::collections::BTreeMap;

use qymcad_doc::Name;
use qymcad_math::Placement;
use serde::Deserialize;

use crate::{CamSection, Fingerprint, ImportedPart, PartCopyId, PartSource};

/// A part as version 1 kept it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PartV1 {
    source: PartSource,
    name: Name,
    print: Fingerprint,
    imports: u32,
}

/// The section as version 1 kept it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SectionV1 {
    parts: BTreeMap<PartCopyId, PartV1>,
    next: u64,
}

impl SectionV1 {
    /// THE STEP TO VERSION 2: every part laid in the frame of its body, as version 1 drew none.
    pub(crate) fn raised(self) -> CamSection {
        let parts = self
            .parts
            .into_iter()
            .map(|(id, part)| {
                let PartV1 { source, name, print, imports } = part;
                (id, ImportedPart { source, name, print, imports, placed: Placement::IDENTITY })
            })
            .collect();
        CamSection::of_raw(parts, self.next)
    }
}
