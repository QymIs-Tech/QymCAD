//! The CAM section as the program holds it: the parts brought in, each a copy of a body of the CAD with where it came
//! from and its fingerprint at the moment it came, the setups that machine them and the operations of the setups, in
//! the order they are cut. The one job owned here: the shape of the section's data and its invariants - one copy per
//! source body, ids never reused, one side file per copy named by [`copy_name`], every setup of parts it holds, every
//! operation of a setup it holds.

use std::collections::BTreeMap;

use qymcad_doc::{BodyRef, ComponentRec, Id, Name, SideName};
use qymcad_math::{Placement, Span3};
use serde::{Deserialize, Serialize};

use crate::id::IdCounter;
use crate::records::ChainAge;
use crate::{
    CamOperation, Fingerprint, OperationEntry, OperationId, OperationRecord, PartCopyId, PartRecord, Setup, SetupEntry,
    SetupId, SetupRecord,
};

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
    /// How far its copy reaches where it is laid: the box a setup's stock is grown from.
    pub extent: PartExtent,
}

/// How far a part reaches in the world where its copy is laid.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum PartExtent {
    /// The box of its copy laid at [`ImportedPart::placed`], taken when it was brought in.
    Measured(Span3),
    /// Kept by a file that measured no part: brought in again, it is measured.
    Unmeasured,
}

impl PartExtent {
    /// Whether it holds what a measure gives: a span of finite numbers, its corners in order. What a file read must
    /// hold.
    fn whole(self) -> bool {
        match self {
            PartExtent::Measured(span) => span.is_whole(),
            PartExtent::Unmeasured => true,
        }
    }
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

/// An operation as the section keeps it: its id beside it, in the order of the plan.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct HeldOperation {
    id: OperationId,
    op: CamOperation,
}

/// The CAM section. The fields are private: one copy per source body, ids never reused, setups of parts it holds and
/// operations of setups it holds are held by [`crate::apply`], the one door that changes a section.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CamSection {
    parts: BTreeMap<PartCopyId, ImportedPart>,
    next: IdCounter<PartRecord>,
    setups: BTreeMap<SetupId, Setup>,
    next_setup: IdCounter<SetupRecord>,
    operations: Vec<HeldOperation>,
    next_operation: IdCounter<OperationRecord>,
}

/// The parts of a section with the next id, as a file of an older version kept them: the section they make holds no
/// setup and no operation.
pub(crate) struct PartsRaw {
    /// The parts, by id.
    pub(crate) parts: BTreeMap<PartCopyId, ImportedPart>,
    /// The counter of the ids of the parts.
    pub(crate) next: IdCounter<PartRecord>,
}

impl CamSection {
    /// A section of the parts of an older file, with no setup and no operation: checked by [`CamSection::whole`] where
    /// it is read.
    pub(crate) fn of_parts(raw: PartsRaw) -> CamSection {
        CamSection { parts: raw.parts, next: raw.next, ..CamSection::default() }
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
        self.next.next()
    }

    /// A fresh id, the next one moved past it; `None` when every id was given.
    pub(crate) fn fresh(&mut self) -> Option<PartCopyId> {
        self.next.fresh()
    }

    /// The setups, by id.
    pub fn setups(&self) -> impl Iterator<Item = SetupEntry<'_>> {
        self.setups.iter().map(|(id, setup)| SetupEntry { id: *id, setup })
    }

    /// One setup.
    #[must_use]
    pub fn setup(&self, id: SetupId) -> Option<&Setup> {
        self.setups.get(&id)
    }

    /// The setups that machine `part`.
    pub fn setups_of(&self, part: PartCopyId) -> impl Iterator<Item = SetupId> + '_ {
        self.setups().filter(move |entry| entry.setup.parts.contains(&part)).map(|entry| entry.id)
    }

    /// The operations, in the order they are cut.
    pub fn operations(&self) -> impl Iterator<Item = OperationEntry<'_>> {
        self.operations.iter().map(|held| OperationEntry { id: held.id, op: &held.op })
    }

    /// One operation.
    #[must_use]
    pub fn operation(&self, id: OperationId) -> Option<&CamOperation> {
        self.operations.iter().find(|held| held.id == id).map(|held| &held.op)
    }

    /// The operations of the setup `setup`, in the order they are cut.
    pub fn operations_of(&self, setup: SetupId) -> impl Iterator<Item = OperationEntry<'_>> {
        self.operations().filter(move |entry| entry.op.setup == setup)
    }

    /// Whether the section holds its invariants: every id given by its counter and given once, one part per body of
    /// the CAD, every part brought in at least once and of a whole measure, every setup as making it checks and kept
    /// with its parts in order, every operation as adding it checks, its chain of this copy or of one before (an
    /// operation stale since its part came in again). What a file read must hold before it is trusted.
    #[must_use]
    pub fn whole(&self) -> bool {
        let mut bodies = std::collections::BTreeSet::new();
        let parts = self.parts().all(|entry| {
            self.next.gave(entry.id)
                && entry.part.imports >= 1
                && entry.part.extent.whole()
                && bodies.insert(entry.part.source.body)
        });
        let setups = self.setups().all(|entry| {
            self.next_setup.gave(entry.id)
                && self.setup_refused(entry.setup).is_none()
                && *entry.setup == entry.setup.kept()
        });
        let mut ids = std::collections::BTreeSet::new();
        let operations = self.operations().all(|entry| {
            self.next_operation.gave(entry.id)
                && ids.insert(entry.id)
                && self.record_refused(entry.op, ChainAge::Kept).is_none()
        });
        parts && setups && operations
    }

    /// Puts `part` under `id`.
    pub(crate) fn insert(&mut self, id: PartCopyId, part: ImportedPart) {
        self.parts.insert(id, part);
    }

    /// Takes the part of `id` out.
    pub(crate) fn take(&mut self, id: PartCopyId) -> Option<ImportedPart> {
        self.parts.remove(&id)
    }

    /// A fresh id of a setup, the next one moved past it; `None` when every id was given.
    pub(crate) fn fresh_setup(&mut self) -> Option<SetupId> {
        self.next_setup.fresh()
    }

    /// Puts `setup` under `id`.
    pub(crate) fn put_setup(&mut self, id: SetupId, setup: Setup) {
        self.setups.insert(id, setup);
    }

    /// Takes the setup of `id` out, and its operations with it.
    pub(crate) fn take_setup(&mut self, id: SetupId) -> Option<Setup> {
        self.operations.retain(|held| held.op.setup != id);
        self.setups.remove(&id)
    }

    /// A fresh id of an operation, the next one moved past it; `None` when every id was given.
    pub(crate) fn fresh_operation(&mut self) -> Option<OperationId> {
        self.next_operation.fresh()
    }

    /// Puts `op` under `id`: in its place when the id is held, after the last otherwise.
    pub(crate) fn put_operation(&mut self, id: OperationId, op: CamOperation) {
        match self.operations.iter_mut().find(|held| held.id == id) {
            Some(held) => held.op = op,
            None => self.operations.push(HeldOperation { id, op }),
        }
    }

    /// Takes the operation of `id` out.
    pub(crate) fn take_operation(&mut self, id: OperationId) -> Option<CamOperation> {
        let at = self.operations.iter().position(|held| held.id == id)?;
        Some(self.operations.remove(at).op)
    }
}
