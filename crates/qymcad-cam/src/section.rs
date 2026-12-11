//! The CAM section as the program holds it: the parts brought in, each a copy of a body of the CAD with where it came
//! from and its fingerprint at the moment it came. The one job owned here: the shape of the section's data and its
//! invariants - one copy per source body, ids never reused, one side file per copy, named by [`copy_name`].

use std::collections::BTreeMap;

use qymcad_doc::{BodyRef, ComponentRec, Id, Name, SideName};
use qymcad_math::Placement;
use serde::{Deserialize, Serialize};

use crate::Fingerprint;

/// The id of a part brought into the CAM. Given by the section and never reused: an operation of a later step that
/// names a removed part names nothing rather than another part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PartCopyId {
    raw: u64,
}

impl PartCopyId {
    /// The number of the id.
    #[must_use]
    pub fn raw(self) -> u64 {
        self.raw
    }
}

/// Where a part came from: the component of the CAD and the body of it that was copied.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartSource {
    /// The part of the CAD.
    pub component: Id<ComponentRec>,
    /// The body of it copied.
    pub body: BodyRef,
}

/// A part brought into the CAM.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImportedPart {
    /// Where it came from.
    pub source: PartSource,
    /// The name of its component when it came, shown when the source is gone.
    pub name: Name,
    /// The fingerprint of the source when it was copied.
    pub print: Fingerprint,
    /// How many times it was brought in: 1 after the import, one more by every bringing in again. The side file of its
    /// copy is named by it ([`copy_name`]).
    pub imports: u32,
    /// Where its part stood in the world of the CAD when it was last brought in: its copy is laid there, and stays
    /// there when the part moves in the CAD.
    pub placed: Placement,
}

/// The name of the side file that holds the shape of the `imports`-th copy of `part`: a copy brought in again writes a
/// file of a new name, so the step before it, undone, finds its own copy where it left it. Digits, dashes and a dot:
/// a name by the rules of a side file for every id and count.
#[must_use]
pub fn copy_name(part: PartCopyId, imports: u32) -> Option<SideName> {
    SideName::new(&format!("part-{}-{imports}.brep", part.raw()))
}

/// One part of the section with its id.
#[derive(Clone, Copy, Debug)]
pub struct PartEntry<'a> {
    /// The id.
    pub id: PartCopyId,
    /// The part.
    pub part: &'a ImportedPart,
}

/// The CAM section. The fields are private: one copy per source body and ids never reused are held by
/// [`crate::apply`], the one door that changes a section.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CamSection {
    parts: BTreeMap<PartCopyId, ImportedPart>,
    next: u64,
}

impl CamSection {
    /// A section of `parts` with `next` the next id, as a file kept them: checked by [`CamSection::whole`] where it is
    /// read.
    pub(crate) fn of_raw(parts: BTreeMap<PartCopyId, ImportedPart>, next: u64) -> CamSection {
        CamSection { parts, next }
    }

    /// The parts brought in, by id.
    pub fn parts(&self) -> impl Iterator<Item = PartEntry<'_>> {
        self.parts.iter().map(|(id, part)| PartEntry { id: *id, part })
    }

    /// One part.
    #[must_use]
    pub fn part(&self, id: PartCopyId) -> Option<&ImportedPart> {
        self.parts.get(&id)
    }

    /// The part copied from the body `body`, if one is.
    #[must_use]
    pub fn part_of(&self, body: BodyRef) -> Option<PartCopyId> {
        self.parts().find(|entry| entry.part.source.body == body).map(|entry| entry.id)
    }

    /// The id the next part brought in takes: past every id the section ever gave.
    #[must_use]
    pub fn next(&self) -> PartCopyId {
        PartCopyId { raw: self.next }
    }

    /// A fresh id, the next one moved past it; `None` when every id was given.
    pub(crate) fn fresh(&mut self) -> Option<PartCopyId> {
        let id = self.next();
        self.next = self.next.checked_add(1)?;
        Some(id)
    }

    /// Whether the section holds its invariants: every id below the next one, one part per body of the CAD, every part
    /// brought in at least once. What a file read must hold before it is trusted.
    #[must_use]
    pub fn whole(&self) -> bool {
        let mut bodies = std::collections::BTreeSet::new();
        self.parts()
            .all(|entry| entry.id < self.next() && entry.part.imports >= 1 && bodies.insert(entry.part.source.body))
    }

    /// Puts `part` under `id`.
    pub(crate) fn insert(&mut self, id: PartCopyId, part: ImportedPart) {
        self.parts.insert(id, part);
    }

    /// Takes the part of `id` out.
    pub(crate) fn take(&mut self, id: PartCopyId) -> Option<ImportedPart> {
        self.parts.remove(&id)
    }
}
