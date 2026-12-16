//! The operations of the CAM section: bring parts in, bring one in again, take one out, and the operations on its
//! setups and operations ([`crate::RecordOp`]). The one job owned here: the check and the write of each, pure - the
//! section and the request in, the change of the add-on's section out (its main bytes and the side files it puts and
//! drops) - so the Machining runs each as one operation of its section and the session makes it one undo step.

use std::sync::Arc;

use qymcad_doc::{Name, SectionChange, SideFile, SideName, SidePut};
use qymcad_math::{Bits128, Placement, Span3};
use qymcad_toolpath::MachineLimits;

use crate::rates::RatesStood;
use crate::section::Thicknesses;
use crate::{
    CamRefusal, CamSection, Drift, Fingerprint, ImportedPart, OperationId, PartCopyId, PartExtent, PartSource, Seen,
    SetupId, copy_name, drift, write_section,
};

/// The copy of the shape of a body to bring in: taken by the program as the operation is applied, not yet while a
/// draft of it is only checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CopyHeld {
    /// Not taken yet: the check judges the sources alone.
    Pending,
    /// The bytes of the shape, as the kernel saved them.
    Taken(Arc<[u8]>),
}

/// A body to bring in: where it is, the name of its part now, the recipe key that left it and the copy of its shape.
#[derive(Clone, Debug, PartialEq)]
pub struct Bring {
    /// Where from.
    pub source: PartSource,
    /// The name of its component now.
    pub name: Name,
    /// The recipe key of the node that leaves it.
    pub recipe: Bits128,
    /// The copy of its shape.
    pub copy: CopyHeld,
    /// Where its part stands in the world of the CAD now: the copy is laid there.
    pub placed: Placement,
    /// The box of the body standing at `placed`: how far its copy reaches.
    pub extent: Span3,
}

impl Bring {
    /// The side file of its copy, once taken.
    fn file(&self) -> Option<SideFile> {
        match &self.copy {
            CopyHeld::Pending => None,
            CopyHeld::Taken(bytes) => Some(SideFile::new(Arc::clone(bytes))),
        }
    }

    /// Whether its copy was taken and holds no shape.
    fn empty(&self) -> bool {
        matches!(&self.copy, CopyHeld::Taken(bytes) if bytes.is_empty())
    }

    /// Its fingerprint, the digest of its shape taken by its side file.
    fn print(&self, file: &SideFile) -> Fingerprint {
        Fingerprint { recipe: self.recipe, shape: Bits128::of(file.digest()) }
    }
}

/// Bring parts in: every body of the list, as one step.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportAsk {
    /// The bodies.
    pub bodies: Vec<Bring>,
}

/// Bring a part in again: its copy replaced by the source as it stands.
#[derive(Clone, Debug, PartialEq)]
pub struct ReimportAsk {
    /// The part.
    pub part: PartCopyId,
    /// The source as it stands.
    pub body: Bring,
}

/// Take a part out of the CAM.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RemoveAsk {
    /// The part.
    pub part: PartCopyId,
}

/// An operation of the CAM section.
#[derive(Clone, Debug, PartialEq)]
pub enum CamOp {
    /// Bring parts in.
    Import(ImportAsk),
    /// Bring one in again.
    Reimport(ReimportAsk),
    /// Take one out.
    Remove(RemoveAsk),
    /// Make, change or remove a setup or an operation ([`crate::RecordOp`]).
    Record(crate::RecordOp),
}

/// What an operation made: the section after it, the change of the add-on's section that writes it, and the record it
/// made or changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Applied {
    /// The section after it.
    pub section: CamSection,
    /// The change of the add-on's section.
    pub change: SectionChange,
    /// The record made or changed, so a tool selects it.
    pub made: Made,
}

impl Applied {
    /// THE OPERATION APPLIED WITH THE RATES THAT FOLLOW FROM IT: the rates the program offers worked out again for
    /// every operation of `before` whose material, machine or cutter it changed ([`crate::offered_rates`]), in the same
    /// step; `limits` gives what the machine of a setup holds the rates by.
    ///
    /// # Errors
    ///
    /// [`CamRefusal::Unwritable`].
    pub fn rated(
        mut self,
        before: &CamSection,
        limits: &dyn Fn(SetupId) -> MachineLimits,
    ) -> Result<Applied, CamRefusal> {
        match crate::rates::rates_again(before, &mut self.section, limits) {
            RatesStood::AsTheyWere => Ok(self),
            RatesStood::Again => {
                self.change.main = Arc::from(write_section(&self.section)?);
                Ok(self)
            }
        }
    }
}

/// The records an operation made or changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Made {
    /// The parts brought in or in again.
    Parts(Vec<PartCopyId>),
    /// A setup made or changed.
    Setup(SetupId),
    /// An operation added or changed.
    Operation(OperationId),
    /// Operations added as one step, in their order.
    Operations(Vec<OperationId>),
    /// A tool of the table changed.
    Tool(crate::CamToolId),
    /// Nothing: a record was taken out.
    Nothing,
}

/// Why `op` may not run on `section`, or `None` when it may.
#[must_use]
pub fn check(section: &CamSection, op: &CamOp) -> Option<CamRefusal> {
    match op {
        CamOp::Import(ask) => import_refused(section, ask),
        CamOp::Reimport(ask) => reimport_refused(section, ask),
        CamOp::Remove(ask) => remove_refused(section, *ask),
        CamOp::Record(op) => crate::records::refused(section, op),
    }
}

/// Why the part of `ask` may not be taken out: none such, or a setup machines it - the setup would be left with a part
/// no longer there, so the setup goes first.
fn remove_refused(section: &CamSection, ask: RemoveAsk) -> Option<CamRefusal> {
    if section.part(ask.part).is_none() {
        return Some(CamRefusal::NoSuchPart { part: ask.part });
    }
    section.setups_of(ask.part).next().map(|setup| CamRefusal::PartInSetup { part: ask.part, setup })
}

/// Why the bodies of `ask` may not come in: none given, a copy that holds no shape, a body brought in already, one
/// body named twice.
fn import_refused(section: &CamSection, ask: &ImportAsk) -> Option<CamRefusal> {
    if ask.bodies.is_empty() {
        return Some(CamRefusal::NothingToImport);
    }
    ask.bodies.iter().enumerate().find_map(|(place, bring)| {
        if bring.empty() {
            return Some(CamRefusal::NoShape);
        }
        if let Some(part) = section.part_of(bring.source.shape.of()) {
            return Some(CamRefusal::AlreadyImported { part });
        }
        let same = |before: &Bring| before.source.shape.of() == bring.source.shape.of();
        ask.bodies.iter().take(place).any(same).then_some(CamRefusal::Twice)
    })
}

/// Why the part of `ask` may not come in again: no such part, a copy that holds no shape, a body another part holds,
/// or a source that did not change (told once the copy is taken).
fn reimport_refused(section: &CamSection, ask: &ReimportAsk) -> Option<CamRefusal> {
    let Some(held) = section.part(ask.part) else { return Some(CamRefusal::NoSuchPart { part: ask.part }) };
    if ask.body.empty() {
        return Some(CamRefusal::NoShape);
    }
    // the source as it stands now may be another body of the CAD, but never one another part holds
    if let Some(other) = section.part_of(ask.body.source.shape.of()).filter(|other| *other != ask.part) {
        return Some(CamRefusal::AlreadyImported { part: other });
    }
    // with the copy not taken yet, the change is told when it is; the one door of the check: a source rebuilt only, or
    // of the same recipe, is no change
    let file = ask.body.file()?;
    match drift(held.print, Seen::Shape(ask.body.print(&file))) {
        Drift::Same | Drift::Rebuilt => Some(CamRefusal::Unchanged { part: ask.part }),
        Drift::Changed | Drift::AskShape | Drift::SourceGone => None,
    }
}

/// The section after `op`, and the change of the add-on's section that writes it.
///
/// # Errors
///
/// The refusal of [`check`]; [`CamRefusal::NoShape`] for a body whose copy is not taken; [`CamRefusal::Unwritable`];
/// nothing changes.
pub fn apply(section: &CamSection, op: &CamOp) -> Result<Applied, CamRefusal> {
    if let Some(refusal) = check(section, op) {
        return Err(refusal);
    }
    let mut step = Step { after: section.clone(), put: Vec::new(), drop: Vec::new(), made: Made::Nothing };
    match op {
        CamOp::Import(ask) => import(&mut step, ask)?,
        CamOp::Reimport(ask) => reimport(&mut step, ask)?,
        CamOp::Remove(ask) => {
            let held = step.after.take(ask.part).ok_or(CamRefusal::NoSuchPart { part: ask.part })?;
            step.drop.push(copy_name(ask.part, held.imports).ok_or(CamRefusal::Unwritable)?);
        }
        CamOp::Record(op) => {
            let record = crate::records::applied(&mut step.after, op)?;
            step.made = record.made;
            step.put.extend(record.put);
            step.drop.extend(record.drop);
        }
    }
    let Step { after, put, drop, made } = step;
    let main = Arc::from(write_section(&after)?);
    Ok(Applied { section: after, change: SectionChange { main, put, drop }, made })
}

/// What an operation makes as it is applied: the section after it, the side files it puts and drops, the parts it made.
struct Step {
    after: CamSection,
    put: Vec<SidePut>,
    drop: Vec<SideName>,
    made: Made,
}

/// Every body of `ask` brought in as a part of its own, its copy its first side file.
fn import(step: &mut Step, ask: &ImportAsk) -> Result<(), CamRefusal> {
    let mut made = Vec::new();
    for bring in &ask.bodies {
        let part = step.after.fresh().ok_or(CamRefusal::NoMoreIds)?;
        let file = bring.file().ok_or(CamRefusal::NoShape)?;
        let print = bring.print(&file);
        step.put.push(SidePut { name: copy_name(part, 1).ok_or(CamRefusal::Unwritable)?, file });
        let kept = ImportedPart {
            source: bring.source,
            name: bring.name.clone(),
            print,
            imports: 1,
            placed: bring.placed,
            extent: PartExtent::Measured(bring.extent),
        };
        step.after.insert(part, kept);
        made.push(part);
    }
    step.made = Made::Parts(made);
    Ok(())
}

/// The part of `ask` brought in again: its old copy dropped, the new one put under the next count of its imports; of a
/// sheet as thick otherwise, the cuts that went through it go through it still ([`CamSection::cut_through`]).
fn reimport(step: &mut Step, ask: &ReimportAsk) -> Result<(), CamRefusal> {
    let mut held = step.after.take(ask.part).ok_or(CamRefusal::NoSuchPart { part: ask.part })?;
    step.drop.push(copy_name(ask.part, held.imports).ok_or(CamRefusal::Unwritable)?);
    held.imports = held.imports.checked_add(1).ok_or(CamRefusal::NoMoreIds)?;
    let file = ask.body.file().ok_or(CamRefusal::NoShape)?;
    held.print = ask.body.print(&file);
    held.name = ask.body.name.clone();
    if let (Some(was), Some(now)) = (held.source.shape.sheet(), ask.body.source.shape.sheet()) {
        step.after.cut_through(ask.part, Thicknesses { was: was.thickness(), now: now.thickness() });
    }
    held.source = ask.body.source;
    held.placed = ask.body.placed;
    held.extent = PartExtent::Measured(ask.body.extent);
    step.put.push(SidePut { name: copy_name(ask.part, held.imports).ok_or(CamRefusal::Unwritable)?, file });
    step.after.insert(ask.part, held);
    step.made = Made::Parts(vec![ask.part]);
    Ok(())
}
