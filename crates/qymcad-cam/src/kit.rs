//! THE COPY OF THE MACHINE AND OF THE CONTROLLER A SETUP KEEPS: their bytes asked with a setup, the two side files of
//! the section they are kept in, named by the setup and the time the copy was taken. The one job owned here: the kit
//! the section writes for a setup asked - the copy taken again only when its bytes differ - and the side files that
//! puts and drops. The section reads no machine and no controller: the bytes are checked by their readers where they
//! enter, in the workbench, before they are asked.

use std::sync::Arc;

use qymcad_doc::{SideFile, SideName, SidePut};
use qymcad_home::ResourceId;
use qymcad_math::Bits128;

use crate::{CamRefusal, KitCopy, SetupId, SetupKit};

/// The bytes of a resource file and the id it gave itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceText {
    /// The id, as the file's reader read it.
    pub id: ResourceId,
    /// The bytes of the file.
    pub bytes: Arc<[u8]>,
}

/// The bytes of a machine and of its controller, asked with a setup to be kept with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KitBytes {
    /// The machine.
    pub machine: ResourceText,
    /// The controller.
    pub controller: ResourceText,
}

/// A file of the copy of a setup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KitPart {
    /// The machine.
    Machine,
    /// The controller.
    Controller,
}

/// THE NAME OF THE SIDE FILE OF `part` OF THE COPY `rev` OF THE SETUP `setup`: `setup-3-2-machine.ron`.
#[must_use]
pub fn kit_name(setup: SetupId, rev: u32, part: KitPart) -> Option<SideName> {
    let part = match part {
        KitPart::Machine => "machine",
        KitPart::Controller => "controller",
    };
    SideName::new(&format!("setup-{}-{rev}-{part}.ron", setup.raw()))
}

/// The kit a setup is written with now, and the side files that puts and drops.
pub(crate) struct KitStep {
    /// The kit.
    pub(crate) kit: SetupKit,
    /// The side files put.
    pub(crate) put: Vec<SidePut>,
    /// The side files dropped.
    pub(crate) drop: Vec<SideName>,
}

/// The side files of `kit` of the setup `setup`: none for a setup of no copy.
pub(crate) fn kit_files(setup: SetupId, kit: &SetupKit) -> Result<Vec<SideName>, CamRefusal> {
    match kit {
        SetupKit::Unbound { .. } => Ok(Vec::new()),
        SetupKit::Copied(copy) => [KitPart::Machine, KitPart::Controller]
            .into_iter()
            .map(|part| kit_name(setup, copy.rev, part).ok_or(CamRefusal::Unwritable))
            .collect(),
    }
}

/// What a setup is asked to be written with: the kit asked of it, and the bytes of a copy if one is asked.
pub(crate) struct KitAsked<'a> {
    /// The kit of the setup as asked.
    pub(crate) kit: &'a SetupKit,
    /// The bytes of a copy taken now.
    pub(crate) copy: Option<&'a KitBytes>,
}

/// Why the kit asked cannot be written: a copy named with no bytes, unlike the one the setup keeps.
pub(crate) fn kit_refused(held: Option<&SetupKit>, asked: &KitAsked<'_>) -> Option<CamRefusal> {
    match (asked.copy, asked.kit) {
        (Some(bytes), _) => {
            (bytes.machine.bytes.is_empty() || bytes.controller.bytes.is_empty()).then_some(CamRefusal::KitEmpty)
        }
        (None, SetupKit::Unbound { .. }) => None,
        (None, kit @ SetupKit::Copied(_)) => (held != Some(kit)).then_some(CamRefusal::KitNotHeld),
    }
}

/// THE KIT THE SECTION WRITES FOR THE SETUP `setup`, which kept `held` before: a copy asked whose bytes are those kept
/// stays as it is, no file put; another is taken once more, its two files put and the files of the copy before
/// dropped; a kit asked with no bytes stands as asked, the files of a copy before dropped.
pub(crate) fn kit_step(setup: SetupId, held: Option<&SetupKit>, asked: &KitAsked<'_>) -> Result<KitStep, CamRefusal> {
    let before = held.map_or_else(|| Ok(Vec::new()), |held| kit_files(setup, held))?;
    let Some(bytes) = asked.copy else {
        let drop = if held == Some(asked.kit) { Vec::new() } else { before };
        return Ok(KitStep { kit: asked.kit.clone(), put: Vec::new(), drop });
    };
    let machine = SideFile::new(Arc::clone(&bytes.machine.bytes));
    let controller = SideFile::new(Arc::clone(&bytes.controller.bytes));
    let taken = KitCopy {
        machine: bytes.machine.id.clone(),
        controller: bytes.controller.id.clone(),
        rev: 0,
        machine_print: Bits128::of(machine.digest()),
        controller_print: Bits128::of(controller.digest()),
    };
    let last = match held {
        Some(SetupKit::Copied(copy)) => {
            if (KitCopy { rev: copy.rev, ..taken.clone() }) == *copy {
                return Ok(KitStep { kit: SetupKit::Copied(copy.clone()), put: Vec::new(), drop: Vec::new() });
            }
            copy.rev
        }
        Some(SetupKit::Unbound { .. }) | None => 0,
    };
    let rev = last.checked_add(1).ok_or(CamRefusal::NoMoreIds)?;
    let name = |part| kit_name(setup, rev, part).ok_or(CamRefusal::Unwritable);
    let put = vec![
        SidePut { name: name(KitPart::Machine)?, file: machine },
        SidePut { name: name(KitPart::Controller)?, file: controller },
    ];
    Ok(KitStep { kit: SetupKit::Copied(KitCopy { rev, ..taken }), put, drop: before })
}
