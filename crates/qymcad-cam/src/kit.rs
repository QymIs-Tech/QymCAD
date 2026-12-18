//! THE MACHINE AND THE CONTROLLER THE PROGRAMS ARE WRITTEN FOR: one for the whole project, the copy of their bytes in
//! two side files of the section; or one a setup keeps of its own, as a project made before its machine was the
//! project's holds it. The one job owned here: which kit a setup is written for, the choice of one, and the side files
//! a copy puts and drops. The section reads no machine and no controller: the bytes are checked by their readers where
//! they enter, in the workbench, before they are asked.

use std::sync::Arc;

use qymcad_doc::{SideFile, SideName, SidePut};
use qymcad_home::ResourceId;
use qymcad_math::Bits128;

use crate::records::RecordStep;
use crate::{CamRefusal, CamSection, KitCopy, Made, Setup, SetupId, SetupKit};

/// The bytes of a resource file and the id it gave itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceText {
    /// The id, as the file's reader read it.
    pub id: ResourceId,
    /// The bytes of the file.
    pub bytes: Arc<[u8]>,
}

/// The bytes of a machine and of its controller, asked to be kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KitBytes {
    /// The machine.
    pub machine: ResourceText,
    /// The controller.
    pub controller: ResourceText,
}

/// A MACHINE OR A CONTROLLER CHOSEN for the project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KitAsk {
    /// A machine with its controller, a copy of both kept.
    Machine(KitBytes),
    /// A controller of the shelf alone, no machine checked.
    Controller(ResourceId),
}

/// A file of a copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KitPart {
    /// The machine.
    Machine,
    /// The controller.
    Controller,
}

/// What keeps a kit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KitHome {
    /// The project: every setup with none of its own is written for it.
    Project,
    /// A setup, its own: one of a project whose setups were each given a machine.
    Setup(SetupId),
}

/// The kit something is written for and what keeps it: the side files of its copy are named by both.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KitHeld {
    /// What keeps it.
    pub home: KitHome,
    /// The kit.
    pub kit: SetupKit,
}

/// THE NAME OF THE SIDE FILE OF `part` OF THE COPY `rev` `home` KEEPS: `project-2-machine.ron`, or of a setup's own
/// `setup-3-1-machine.ron`.
#[must_use]
pub fn kit_name(home: KitHome, rev: u32, part: KitPart) -> Option<SideName> {
    let part = match part {
        KitPart::Machine => "machine",
        KitPart::Controller => "controller",
    };
    match home {
        KitHome::Project => SideName::new(&format!("project-{rev}-{part}.ron")),
        KitHome::Setup(setup) => SideName::new(&format!("setup-{}-{rev}-{part}.ron", setup.raw())),
    }
}

impl KitHeld {
    /// The side files of its copy: none for a kit of no machine.
    pub(crate) fn files(&self) -> Result<Vec<SideName>, CamRefusal> {
        match &self.kit {
            SetupKit::Unbound { .. } => Ok(Vec::new()),
            SetupKit::Copied(copy) => [KitPart::Machine, KitPart::Controller]
                .into_iter()
                .map(|part| kit_name(self.home, copy.rev, part).ok_or(CamRefusal::Unwritable))
                .collect(),
        }
    }
}

impl KitBytes {
    /// The copy of these bytes, the `rev`-th its keeper takes.
    pub(crate) fn copy(&self, rev: u32) -> KitCopy {
        let print = |text: &ResourceText| Bits128::of(SideFile::new(Arc::clone(&text.bytes)).digest());
        KitCopy {
            machine: self.machine.id.clone(),
            controller: self.controller.id.clone(),
            rev,
            machine_print: print(&self.machine),
            controller_print: print(&self.controller),
        }
    }

    /// The two side files the copy `rev` of `home` puts.
    pub(crate) fn puts(&self, home: KitHome, rev: u32) -> Result<Vec<SidePut>, CamRefusal> {
        let put = |part, text: &ResourceText| {
            let name = kit_name(home, rev, part).ok_or(CamRefusal::Unwritable)?;
            Ok(SidePut { name, file: SideFile::new(Arc::clone(&text.bytes)) })
        };
        Ok(vec![put(KitPart::Machine, &self.machine)?, put(KitPart::Controller, &self.controller)?])
    }

    /// Why no copy is taken of them: one of the files holds nothing.
    pub(crate) fn refused(&self) -> Option<CamRefusal> {
        (self.machine.bytes.is_empty() || self.controller.bytes.is_empty()).then_some(CamRefusal::KitEmpty)
    }
}

impl KitAsk {
    /// Why it may not be kept: a machine of no bytes.
    pub(crate) fn refused(&self) -> Option<CamRefusal> {
        match self {
            KitAsk::Machine(bytes) => bytes.refused(),
            KitAsk::Controller(_) => None,
        }
    }

    /// Whether `kit` is what is asked: the same bytes, or the same controller with no machine.
    fn is(&self, kit: &SetupKit) -> bool {
        match (self, kit) {
            (KitAsk::Machine(bytes), SetupKit::Copied(copy)) => bytes.copy(copy.rev) == *copy,
            (KitAsk::Controller(asked), SetupKit::Unbound { controller }) => asked == controller,
            (KitAsk::Machine(_), SetupKit::Unbound { .. }) | (KitAsk::Controller(_), SetupKit::Copied(_)) => false,
        }
    }
}

impl CamSection {
    /// THE KIT OF THE PROJECT: the one chosen; a controller of the first use and no machine until one is.
    #[must_use]
    pub fn project_kit(&self) -> KitHeld {
        let kit = self.kit().cloned();
        let first = || SetupKit::Unbound { controller: Setup::first_controller() };
        KitHeld { home: KitHome::Project, kit: kit.unwrap_or_else(first) }
    }

    /// THE KIT THE SETUP `id` IS WRITTEN FOR: its own where it keeps one, else the project's.
    #[must_use]
    pub fn kit_in(&self, id: SetupId) -> KitHeld {
        let own = self.setup(id).and_then(|setup| setup.kit.clone());
        own.map_or_else(|| self.project_kit(), |kit| KitHeld { home: KitHome::Setup(id), kit })
    }

    /// Why `ask` may not be the kit of the project: a machine of no bytes, or the one every setup is written for
    /// already.
    pub(crate) fn kit_refused(&self, ask: &KitAsk) -> Option<CamRefusal> {
        let held = self.kit().is_some_and(|kit| ask.is(kit));
        let own = self.setups().any(|entry| entry.setup.kit.is_some());
        ask.refused().or_else(|| (held && !own).then_some(CamRefusal::KitUnchanged))
    }

    /// `ask` MADE THE KIT OF THE PROJECT, and of every setup with it: those that kept one of their own let it go. The
    /// files of the copies before are dropped, those of a new one put; the copy kept already stays as it is.
    pub(crate) fn choose_kit(&mut self, ask: &KitAsk) -> Result<RecordStep, CamRefusal> {
        let mut step = RecordStep::of(Made::Nothing);
        for id in self.setups().map(|entry| entry.id).collect::<Vec<_>>() {
            let held = self.kit_in(id);
            if held.home == KitHome::Setup(id) {
                step.drop.extend(held.files()?);
            }
            self.let_kit_go(id);
        }
        if self.kit().is_some_and(|kit| ask.is(kit)) {
            return Ok(step);
        }
        step.drop.extend(self.project_kit().files()?);
        step.put = self.first_kit(ask)?;
        Ok(step)
    }

    /// `ask` made the kit of the project, the setups left as they are: the side files its copy puts.
    pub(crate) fn first_kit(&mut self, ask: &KitAsk) -> Result<Vec<SidePut>, CamRefusal> {
        match ask {
            KitAsk::Machine(bytes) => {
                let rev = self.fresh_kit_rev().ok_or(CamRefusal::NoMoreIds)?;
                self.put_kit(SetupKit::Copied(bytes.copy(rev)));
                bytes.puts(KitHome::Project, rev)
            }
            KitAsk::Controller(controller) => {
                self.put_kit(SetupKit::Unbound { controller: controller.clone() });
                Ok(Vec::new())
            }
        }
    }
}
