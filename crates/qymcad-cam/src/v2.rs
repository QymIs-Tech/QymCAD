//! The CAM section as version 2 wrote it, and its step to version 3. The one job owned here: a section saved before
//! parts were measured and setups and operations were kept read as a section of now: its parts unmeasured, no setup,
//! no operation.

use std::collections::BTreeMap;

use qymcad_doc::Name;
use qymcad_math::{Placement, Vec3};
use serde::Deserialize;

use crate::id::IdCounter;
use crate::section::PartsRaw;
use crate::{CamSection, Fingerprint, ImportedPart, OwnOutlines, PartCopyId, PartExtent, PartRecord, PartSource};

/// A part as version 2 kept it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PartV2 {
    pub(crate) source: PartSource,
    pub(crate) name: Name,
    pub(crate) print: Fingerprint,
    pub(crate) imports: u32,
    pub(crate) placed: Placement,
}

/// The section as version 2 kept it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SectionV2 {
    pub(crate) parts: BTreeMap<PartCopyId, PartV2>,
    pub(crate) next: IdCounter<PartRecord>,
}

impl SectionV2 {
    /// THE STEP TO VERSION 3: every part unmeasured, as version 2 measured none (a setup of it asks it brought in
    /// again), no setup and no operation.
    pub(crate) fn raised(self) -> CamSection {
        let parts = self
            .parts
            .into_iter()
            .map(|(id, part)| {
                let PartV2 { source, name, print, imports, placed } = part;
                let part = ImportedPart {
                    source,
                    name,
                    print,
                    imports,
                    placed,
                    extent: PartExtent::Unmeasured,
                    outline: Vec::new(),
                    sides: OwnOutlines::default(),
                    laid_by: Vec3::ZERO,
                    turned: qymcad_math::Angle::ZERO,
                    tipped: qymcad_math::Rotation3::IDENTITY,
                };
                (id, part)
            })
            .collect();
        CamSection::of_parts(PartsRaw { parts, next: self.next })
    }
}
