//! The CAM section as version 1 wrote it, and its step to version 2. The one job owned here: a section saved before a
//! part kept where its part stood read as a section of version 2. Version 1 kept no place: its copies are laid in the
//! frame of their bodies, where the part stands at the origin of the CAD.

use std::collections::BTreeMap;

use qymcad_doc::Name;
use qymcad_math::Placement;
use serde::Deserialize;

use crate::id::IdCounter;
use crate::v2::{PartV2, SectionV2};
use crate::{Fingerprint, PartCopyId, PartRecord, PartSource};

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
    next: IdCounter<PartRecord>,
}

impl SectionV1 {
    /// THE STEP TO VERSION 2: every part laid in the frame of its body, as version 1 drew none.
    pub(crate) fn raised(self) -> SectionV2 {
        let parts = self
            .parts
            .into_iter()
            .map(|(id, part)| {
                let PartV1 { source, name, print, imports } = part;
                (id, PartV2 { source, name, print, imports, placed: Placement::IDENTITY })
            })
            .collect();
        SectionV2 { parts, next: self.next }
    }
}
