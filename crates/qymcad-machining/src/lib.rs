//! The Machining workbench: the work of a part on a machine tool, in setups and operations. The one job owned here:
//! say to the program what the Machining contributes and when it is the workbench worked in. It is an add-on: off until
//! the person ticks it on the page of the add-ons, and then its panel, the ticks of that panel on its page of the
//! settings and its help come with it. It holds its head and its panel "Work plan".

use qymcad_help::{SectionId, WorkbenchHelp};
use qymcad_phrase::{Phrase, key};
use qymcad_tool::kit::{KitFault, bench_id, builtin};
use qymcad_tool::{
    ActOutcome, ActionCode, AddOnSwitch, BenchHead, BenchKind, BenchView, CardKey, Claim, DeclaredCard, DeclaredPanel,
    IconId, IconRef, Lit, PanelCode, PanelSlot, PanelSpec, RegisterRefusal, Registrar, SectionUse, UiEvent, UiRow,
    Workbench, WorkbenchId,
};

/// The code of the workbench, which its settings and its panels are kept under.
const BENCH: &str = "machining";
/// The folder of the Machining's section of the help.
const HELP_SECTION: &str = "machining";
/// The code of the panel of the plan of work: the setups and their operations in the order they are cut.
const PLAN_PANEL: &str = "plan";
/// The place of the Machining's section in the contents of the help: after the Assembly's (4), the reading order.
const HELP_ORDER: u16 = 5;

/// The Machining workbench, as the program's list of built-in workbenches holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MachiningBench {
    id: WorkbenchId,
    help: SectionId,
    plan: PanelCode,
}

impl MachiningBench {
    /// The workbench.
    ///
    /// # Errors
    ///
    /// A code of the workbench, of its panel or of its help section that is no code: a fault of this crate's own
    /// data, said rather than panicked on.
    pub fn new() -> Result<MachiningBench, KitFault> {
        let id = bench_id(BENCH)?;
        let help = SectionId::new(HELP_SECTION).ok_or(KitFault::Section { name: HELP_SECTION })?;
        let plan = PanelCode::new(PLAN_PANEL)?;
        Ok(MachiningBench { id, help, plan })
    }

    /// Everything the Machining registers: its panel and its section of the help.
    fn contribute(&self, reg: &mut Registrar) {
        reg.panel(PanelSpec { key: self.plan.clone(), slot: PanelSlot::Left, title: builtin(key!("cam-plan-title")) });
        reg.help(WorkbenchHelp {
            section: self.help.clone(),
            title: builtin(key!("help-section-machining")),
            order: HELP_ORDER,
        });
    }
}

impl Workbench for MachiningBench {
    fn id(&self) -> WorkbenchId {
        self.id.clone()
    }

    /// An add-on, off until the person ticks it: a person who never machines never meets it.
    fn kind(&self) -> BenchKind {
        BenchKind::AddOn(AddOnSwitch { default: Lit::Off })
    }

    fn head(&self) -> BenchHead {
        BenchHead {
            name: builtin(key!("wb-machining")),
            icon: IconRef::Builtin(IconId::MachiningBench),
            help: self.help.clone(),
        }
    }

    fn register(&self, reg: &mut Registrar) -> Result<(), RegisterRefusal> {
        self.contribute(reg);
        Ok(())
    }

    /// Never taking the window by itself: the Machining is worked in when it is the add-on chosen on the path bar, and
    /// offered in every other context.
    fn claims(&self, view: &BenchView<'_>) -> Claim {
        if view.add_on.is_some_and(|chosen| *chosen == self.id) { Claim::Active } else { Claim::Available }
    }

    /// The Machining acts on nothing yet: its commands come with its tools.
    fn act(&self, _action: &ActionCode, _view: &BenchView<'_>, _origin: &qymcad_tool::Origin) -> ActOutcome {
        ActOutcome::default()
    }

    /// The Machining declares no card yet.
    fn card(&self, _card: &CardKey, _view: &BenchView<'_>) -> DeclaredCard {
        DeclaredCard { title: Phrase::new(key!("wb-machining")), rows: Vec::new() }
    }

    /// The plan of work: empty until the first setup is made, and saying so.
    fn panel(&self, panel: &PanelCode, _view: &BenchView<'_>) -> DeclaredPanel {
        if *panel == self.plan {
            DeclaredPanel { rows: vec![UiRow::Note(Phrase::new(key!("cam-plan-empty")))] }
        } else {
            DeclaredPanel { rows: Vec::new() }
        }
    }

    /// The plan of work answers nothing yet: it lists nothing.
    fn ui_event(&self, _event: &UiEvent, _view: &BenchView<'_>) -> ActOutcome {
        ActOutcome::default()
    }

    /// The section of the machining in a project comes with its setups.
    fn section(&self) -> SectionUse {
        SectionUse::None
    }
}
