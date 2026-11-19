//! The Part workbench: the work inside a part, in 3D. The one job owned here: say to the program what the Part
//! contributes - its commands (one row each, the bar of a part in the order of the bar), its tools, their contracts,
//! its cards of the properties, its switch of the path bar and its help section - and when it is the workbench worked
//! in. Every change of the document its tools make goes through an operation request; the workbench holds nothing.
//!
//! The tools stand in three groups, one module each:
//! - `profile`: what starts a body or stands beside it - a new sketch, the shapes made from a sketch (extrude,
//!   revolve, sweep, loft), the six primitives and the datums.
//! - `dress`: what works the faces and edges of the body there is - fillet, chamfer, shell, hole, draft, the face
//!   and surface tools, recognition of a mesh, the splits and the thread.
//! - `body`: what works whole bodies - their boolean, mirror and patterns, a piece made a part, the section of the
//!   view, the measure in 3D and the gizmo's step and drag.

mod body;
mod commands;
mod common;
mod declared;
mod dress;
mod profile;

use qymcad_doc::ComponentKind;
use qymcad_help::SectionId;
use qymcad_phrase::{MessageKey, Notice, key};
use qymcad_tool::kit::{self, KitFault};
use qymcad_tool::{
    ActOutcome, ActionCode, BenchHead, BenchKind, BenchView, CardKey, Claim, ContextKind, DeclaredCard, DeclaredPanel,
    IconId, IconRef, PanelCode, RegisterRefusal, Registrar, SectionUse, UiEvent, Workbench, WorkbenchId,
};

pub use common::PartFault;

/// The folder of the Part's section of the help.
const HELP_SECTION: &str = "part";

/// The Part workbench, as the program's list of built-in workbenches holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartBench {
    id: WorkbenchId,
    help: SectionId,
}

impl PartBench {
    /// The workbench.
    ///
    /// # Errors
    ///
    /// A code of the workbench or of its help section that is no code: a fault of this crate's own data, said rather
    /// than panicked on.
    pub fn new() -> Result<PartBench, PartFault> {
        let id = common::bench()?;
        let help = SectionId::new(HELP_SECTION).ok_or(KitFault::Section { name: HELP_SECTION })?;
        Ok(PartBench { id, help })
    }

    /// Everything the Part registers, or the first fault of its own data.
    fn contribute(&self, reg: &mut Registrar) -> Result<(), PartFault> {
        for group in [profile::group(), dress::group(), body::group()] {
            if let Some(fault) = group.faults.into_iter().next() {
                return Err(fault);
            }
            for tool in group.tools {
                reg.tool(tool);
            }
            for contract in group.contracts {
                reg.contract(kit::with_contexts(contract, ContextKind::PartInAssembly));
            }
            for grab in group.grabs {
                reg.grab(grab);
            }
        }
        for row in commands::rows(&self.id)? {
            reg.command(row);
        }
        declared::register(&self.help, reg)
    }
}

impl Workbench for PartBench {
    fn id(&self) -> WorkbenchId {
        self.id.clone()
    }

    fn kind(&self) -> BenchKind {
        BenchKind::Cad
    }

    fn head(&self) -> BenchHead {
        BenchHead {
            name: MessageKey::Builtin(key!("wb-part")),
            icon: IconRef::Builtin(IconId::PartBox),
            help: self.help.clone(),
        }
    }

    fn register(&self, reg: &mut Registrar) -> Result<(), RegisterRefusal> {
        self.contribute(reg).map_err(|fault| RegisterRefusal { cause: Notice::of(&fault) })
    }

    /// Through the near faces as the setting of the Part asks while a tool waits for a face in a part: always (the
    /// factory), never, or while the key of seeing through is held.
    fn faces_seen(&self, view: &BenchView<'_>, key: qymcad_tool::KeyHeld) -> qymcad_pick::space::FacesSeen {
        declared::faces_seen(view, key)
    }

    /// Active when the component worked in is a part, no sketch is open and no add-on is chosen on the path bar (an
    /// open sketch is the Sketch's, a chosen add-on is that add-on's); offered on the path bar while in a part
    /// otherwise; not offered outside a part.
    fn claims(&self, view: &BenchView<'_>) -> Claim {
        let component = qymcad_ops::component_worked_in(view.doc, view.context);
        let in_part = view.doc.component(component).is_some_and(|c| c.kind == ComponentKind::Part);
        if !in_part {
            Claim::No
        } else if view.sketch.is_none() && view.add_on.is_none() {
            Claim::Active
        } else {
            Claim::Available
        }
    }

    /// The Part has no command that runs an action: every row of it takes a tool.
    fn act(&self, _action: &ActionCode, _view: &BenchView<'_>, _origin: &qymcad_tool::Origin) -> ActOutcome {
        ActOutcome::default()
    }

    fn card(&self, card: &CardKey, view: &BenchView<'_>) -> DeclaredCard {
        declared::card(card, view)
    }

    /// The Part registers no panel: the timeline, the tree and the properties are the shell's.
    fn panel(&self, _panel: &PanelCode, _view: &BenchView<'_>) -> DeclaredPanel {
        DeclaredPanel { rows: Vec::new() }
    }

    /// The cards of the Part hold no row that answers an event yet.
    fn ui_event(&self, _event: &UiEvent, _view: &BenchView<'_>) -> ActOutcome {
        ActOutcome::default()
    }

    /// A CAD workbench keeps no section: its data is the document itself.
    fn section(&self) -> SectionUse {
        SectionUse::None
    }
}
