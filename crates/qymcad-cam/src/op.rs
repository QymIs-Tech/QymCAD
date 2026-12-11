//! The operations of the CAM section: bring parts in, bring one in again, take one out. The one job owned here: the
//! check and the write of each, pure - the section and the request in, the change of the add-on's section out (its
//! main bytes and the side files it puts and drops) - so the Machining runs each as one operation of its section and
//! the session makes it one undo step.

use std::sync::Arc;

use qymcad_doc::{Name, SectionChange, SideFile, SidePut};
use qymcad_math::Bits128;

use crate::{
    CamRefusal, CamSection, Drift, Fingerprint, ImportedPart, PartCopyId, PartSource, Seen, copy_name, drift,
    write_section,
};

/// A body to bring in: where it is, the name of its part now, the recipe key that left it and the copy of its shape
/// the program made before the operation runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bring {
    /// Where from.
    pub source: PartSource,
    /// The name of its component now.
    pub name: Name,
    /// The recipe key of the node that leaves it.
    pub recipe: Bits128,
    /// The bytes of its shape, as the kernel saved them.
    pub copy: Arc<[u8]>,
}

impl Bring {
    /// The side file of its copy.
    fn file(&self) -> SideFile {
        SideFile::new(Arc::clone(&self.copy))
    }

    /// Its fingerprint, the digest of its shape taken by its side file.
    fn print(&self, file: &SideFile) -> Fingerprint {
        Fingerprint { recipe: self.recipe, shape: Bits128::of(file.digest()) }
    }
}

/// Bring parts in: every body of the list, as one step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportAsk {
    /// The bodies.
    pub bodies: Vec<Bring>,
}

/// Bring a part in again: its copy replaced by the source as it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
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
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CamOp {
    /// Bring parts in.
    Import(ImportAsk),
    /// Bring one in again.
    Reimport(ReimportAsk),
    /// Take one out.
    Remove(RemoveAsk),
}

/// What an operation made: the section after it, the change of the add-on's section that writes it, and the parts it
/// brought in or in again (none for a removal).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applied {
    /// The section after it.
    pub section: CamSection,
    /// The change of the add-on's section.
    pub change: SectionChange,
    /// The parts brought in or in again.
    pub made: Vec<PartCopyId>,
}

/// Why `op` may not run on `section`, or `None` when it may.
#[must_use]
pub fn check(section: &CamSection, op: &CamOp) -> Option<CamRefusal> {
    match op {
        CamOp::Import(ask) => {
            if ask.bodies.is_empty() {
                return Some(CamRefusal::NothingToImport);
            }
            for (place, bring) in ask.bodies.iter().enumerate() {
                if bring.copy.is_empty() {
                    return Some(CamRefusal::NoShape);
                }
                if let Some(part) = section.part_of(bring.source.body) {
                    return Some(CamRefusal::AlreadyImported { part });
                }
                if ask.bodies.iter().take(place).any(|before| before.source.body == bring.source.body) {
                    return Some(CamRefusal::Twice);
                }
            }
            None
        }
        CamOp::Reimport(ask) => {
            let Some(held) = section.part(ask.part) else { return Some(CamRefusal::NoSuchPart { part: ask.part }) };
            if ask.body.copy.is_empty() {
                return Some(CamRefusal::NoShape);
            }
            // the source as it stands now may be another body of the CAD, but never one another part holds
            if let Some(other) = section.part_of(ask.body.source.body).filter(|other| *other != ask.part) {
                return Some(CamRefusal::AlreadyImported { part: other });
            }
            // the one door of the check: a source rebuilt only, or of the same recipe, is no change
            match drift(held.print, Seen::Shape(ask.body.print(&ask.body.file()))) {
                Drift::Same | Drift::Rebuilt => Some(CamRefusal::Unchanged { part: ask.part }),
                Drift::Changed | Drift::AskShape | Drift::SourceGone => None,
            }
        }
        CamOp::Remove(ask) => section.part(ask.part).is_none().then_some(CamRefusal::NoSuchPart { part: ask.part }),
    }
}

/// The section after `op`, and the change of the add-on's section that writes it.
///
/// # Errors
///
/// The refusal of [`check`], or [`CamRefusal::Unwritable`]; nothing changes.
pub fn apply(section: &CamSection, op: &CamOp) -> Result<Applied, CamRefusal> {
    if let Some(refusal) = check(section, op) {
        return Err(refusal);
    }
    let mut after = section.clone();
    let mut put = Vec::new();
    let mut drop = Vec::new();
    let mut made = Vec::new();
    match op {
        CamOp::Import(ask) => {
            for bring in &ask.bodies {
                let part = after.fresh().ok_or(CamRefusal::NoMoreIds)?;
                let file = bring.file();
                let print = bring.print(&file);
                put.push(SidePut { name: copy_name(part, 1).ok_or(CamRefusal::Unwritable)?, file });
                after.insert(part, ImportedPart { source: bring.source, name: bring.name.clone(), print, imports: 1 });
                made.push(part);
            }
        }
        CamOp::Reimport(ask) => {
            let mut held = after.take(ask.part).ok_or(CamRefusal::NoSuchPart { part: ask.part })?;
            drop.push(copy_name(ask.part, held.imports).ok_or(CamRefusal::Unwritable)?);
            held.imports = held.imports.checked_add(1).ok_or(CamRefusal::NoMoreIds)?;
            let file = ask.body.file();
            held.print = ask.body.print(&file);
            held.name = ask.body.name.clone();
            held.source = ask.body.source;
            put.push(SidePut { name: copy_name(ask.part, held.imports).ok_or(CamRefusal::Unwritable)?, file });
            after.insert(ask.part, held);
            made.push(ask.part);
        }
        CamOp::Remove(ask) => {
            let held = after.take(ask.part).ok_or(CamRefusal::NoSuchPart { part: ask.part })?;
            drop.push(copy_name(ask.part, held.imports).ok_or(CamRefusal::Unwritable)?);
        }
    }
    let main = Arc::from(write_section(&after)?);
    Ok(Applied { section: after, change: SectionChange { main, put, drop }, made })
}
