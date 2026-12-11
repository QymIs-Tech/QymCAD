//! The Assembly workbench: the work inside an assembly, in 3D. The one job owned here: say to the program what the
//! Assembly contributes - its commands (one row each, the bar of an assembly in the order of the bar), its tools,
//! their contracts, the panel of joints, its switch of the path bar and its help section -
//! and when it is the workbench worked in. Every change of the document it makes goes through an operation request;
//! the workbench holds nothing of the document.
//!
//! The tools stand in groups, one module each under `all`: the components made and brought, the pattern of
//! components, the mirrored part, the section, the joint, the grounding, the mates (group, width, tangent), the
//! relation, the connector made on its own, the interference check, the broken reference and the drag of a component.

mod acts;
mod all;
mod commands;
mod common;
mod declared;
mod glyphs;
mod joint_card;
mod panel;

use std::sync::Arc;

use qymcad_doc::AnyId;
use qymcad_help::SectionId;
use qymcad_phrase::{Notice, key};
use qymcad_tool::{
    ActOutcome, ActionCode, BenchHead, BenchKind, BenchView, CardKey, Claim, DeclaredCard, DeclaredPanel, IconId,
    IconRef, PanelCode, RegisterRefusal, Registrar, SectionUse, UiEvent, ViewLayout, ViewOver, Workbench, WorkbenchId,
};

use qymcad_tool::kit::KitFault;

use crate::common::{assembly_worked_in, builtin};

pub use all::ground::{GroundingTurned, grounding_turned};

/// The folder of the Assembly's section of the help.
const HELP_SECTION: &str = "assembly";

/// The Assembly workbench, as the program's list of built-in workbenches holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssemblyBench {
    id: WorkbenchId,
    help: SectionId,
    rows: declared::Rows,
}

impl AssemblyBench {
    /// The workbench.
    ///
    /// # Errors
    ///
    /// A code of the workbench, of its rows or of its help section that is no code: a fault of this crate's own data,
    /// said rather than panicked on.
    pub fn new() -> Result<AssemblyBench, KitFault> {
        let id = common::bench()?;
        let help = SectionId::new(HELP_SECTION).ok_or(KitFault::Section { name: HELP_SECTION })?;
        let rows = declared::Rows::new(&id)?;
        Ok(AssemblyBench { id, help, rows })
    }

    /// Everything the Assembly registers, or the first fault of its own data.
    fn contribute(&self, reg: &mut Registrar) -> Result<(), KitFault> {
        let group = all::groups();
        if let Some(fault) = group.faults.into_iter().next() {
            return Err(fault);
        }
        for tool in group.tools {
            reg.tool(tool);
        }
        for contract in group.contracts {
            reg.contract(qymcad_tool::kit::with_contexts(contract, qymcad_tool::ContextKind::Subassembly));
        }
        for grab in group.grabs {
            reg.grab(grab);
        }
        for row in commands::rows(&self.id)? {
            reg.command(row);
        }
        declared::register(&self.help, reg)
    }
}

impl Workbench for AssemblyBench {
    fn id(&self) -> WorkbenchId {
        self.id.clone()
    }

    fn kind(&self) -> BenchKind {
        BenchKind::Cad
    }

    fn head(&self) -> BenchHead {
        BenchHead {
            name: builtin(key!("wb-assembly")),
            icon: IconRef::Builtin(IconId::AssemblyNewSubassembly),
            help: self.help.clone(),
        }
    }

    fn register(&self, reg: &mut Registrar) -> Result<(), RegisterRefusal> {
        self.contribute(reg).map_err(|fault| RegisterRefusal { cause: Notice::of(&fault) })
    }

    /// Active when the component worked in is an assembly, no sketch is open and no add-on is chosen on the path bar
    /// (an open sketch is the Sketch's, a chosen add-on is that add-on's); offered on the path bar while in an
    /// assembly otherwise; not offered outside one.
    fn claims(&self, view: &BenchView<'_>) -> Claim {
        if assembly_worked_in(view.doc, view.context).is_none() {
            Claim::No
        } else if view.sketch.is_none() && view.add_on.is_none() {
            Claim::Active
        } else {
            Claim::Available
        }
    }

    fn act(&self, action: &ActionCode, view: &BenchView<'_>, _origin: &qymcad_tool::Origin) -> ActOutcome {
        acts::act(action, view)
    }

    /// The Assembly declares no card: the card of a component is the program's own, read from `qymcad-tree`.
    fn card(&self, _card: &CardKey, _view: &BenchView<'_>) -> DeclaredCard {
        DeclaredCard { title: qymcad_phrase::Phrase::new(qymcad_phrase::key!("wb-assembly")), rows: Vec::new() }
    }

    fn panel(&self, panel: &PanelCode, view: &BenchView<'_>) -> DeclaredPanel {
        declared::panel(panel, view, &self.rows)
    }

    fn ui_event(&self, event: &UiEvent, view: &BenchView<'_>) -> ActOutcome {
        declared::ui_event(event, view, &self.rows)
    }

    /// A CAD workbench keeps no section: its data is the document itself.
    fn section(&self) -> SectionUse {
        SectionUse::None
    }

    fn looks(&self, view: &BenchView<'_>) -> Vec<qymcad_scene::ItemLook> {
        panel::clash_looks(view)
    }

    /// The card of a joint selected: the values of its slots.
    fn record_card(&self, record: AnyId, view: &BenchView<'_>) -> Option<DeclaredCard> {
        joint_card::card(record, view)
    }

    /// The outlines of the sketches and the datums of the parts hidden in an assembly worked in while its switches
    /// "Contours" and "Datums" are off, as the released assembly hid the contours (`contours_switched_off`); the sketch
    /// open and what a tool takes stand, and a datum the part's own tick hides stays hidden with the switch on.
    fn outlines(&self, view: &BenchView<'_>) -> qymcad_scene::HelperOutlines {
        let worked = assembly_worked_in(view.doc, view.context).is_some() && self.claims(view) == Claim::Active;
        let kind = |switch: &str| {
            if worked && !glyphs::switched_on(view, switch) {
                qymcad_scene::Outlines::OnlyInHand
            } else {
                qymcad_scene::Outlines::Shown
            }
        };
        qymcad_scene::HelperOutlines {
            sketches: kind(declared::CONTOURS),
            datums: kind(declared::DATUMS),
            ..qymcad_scene::HelperOutlines::default()
        }
    }

    /// The glyphs of the joints of the assembly worked in, in the 3D view, while the Assembly is worked in.
    fn layouts(&self, view: &BenchView<'_>, over: &ViewOver<'_>) -> Vec<Arc<dyn ViewLayout>> {
        let at = assembly_worked_in(view.doc, view.context).filter(|_| self.claims(view) == Claim::Active);
        let laid = at.and_then(|at| glyphs::JointGlyphs::lay(view, over, at));
        laid.map(|laid| -> Arc<dyn ViewLayout> { Arc::new(laid) }).into_iter().collect()
    }
}
