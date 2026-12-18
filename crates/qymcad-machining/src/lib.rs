//! The Machining workbench: the work of a part on a machine tool, in setups and operations. The one job owned here:
//! say to the program what the Machining contributes and when it is the workbench worked in. It is an add-on: off until
//! the person ticks it on the page of the add-ons, and then its panel, the ticks of that panel on its page of the
//! settings and its help come with it. It holds its head, its panels "Work plan" and
//! "Tools", its window the parts are brought in from and its window of the libraries.

mod card_fields;
mod chain;
mod chamfer_tool;
mod chamfers;
mod command;
mod cut_tool;
mod cuts;
mod cutter_card;
mod derived;
mod drill_tool;
mod drills;
mod engrave_tool;
mod engraves;
mod entry_fields;
mod find_tool;
mod flats;
mod foot;
mod import_rows;
mod import_window;
mod kept;
mod kit;
mod kit_sample;
mod kit_text;
mod kit_window;
mod laid;
mod lead;
mod let_go;
mod library_desk;
mod library_window;
mod machine_tool;
mod manual_tool;
mod manuals;
mod marks;
mod material_card;
mod menu;
mod named;
mod op_bar;
mod op_choice;
mod op_coolant;
mod op_layout;
mod op_rates;
mod op_setup;
mod output;
mod path_view;
mod picked;
mod plan;
mod rim;
mod row_state;
mod section;
mod setup_tool;
mod setups;
mod sheet;
mod shelved;
mod sim_view;
mod simulate_tool;
mod sketch_rows;
mod stage;
mod start_pick;
mod swept;
mod tab_fields;
mod table;
mod taken;
mod tool_parts;
mod tool_table;
mod tools;
mod wall_fields;
mod window_rows;

use std::sync::Arc;

use qymcad_cam::{OperationEntry, SetupId};
use qymcad_help::{SectionId, WorkbenchHelp};
use qymcad_phrase::{Notice, Phrase, key};
use qymcad_tool::kit::{KitFault, bench_id, builtin};
use qymcad_tool::{
    ActOutcome, ActionCode, AddOnSwitch, BenchAsk, BenchHead, BenchKind, BenchView, CardKey, Claim, DeclaredCard,
    DeclaredPanel, IconId, IconRef, Lit, PanelCode, PanelSlot, PanelSpec, RegisterRefusal, Registrar, SectionUse,
    UiEvent, ViewLayout, ViewOver, WindowRoom, Workbench, WorkbenchId,
};

use crate::command::{BarCommand, CamGroup, action_row};
use crate::kept::OwnSection;
use crate::menu::PlanMenu;
use crate::picked::{OnePicked, PlanPicked};
use crate::row_state::{RowsOf, RowsRead};

/// The code of the Machining: its workbench, its settings, its panels and its section of the document are kept under
/// it.
pub const CODE: &str = "machining";
/// The folder of the Machining's section of the help.
const HELP_SECTION: &str = "machining";
/// The code of the panel of the plan of work: the setups and their operations in the order they are cut.
const PLAN_PANEL: &str = "plan";
/// The code of the panel of the tools: the table of tools of the section.
const TOOLS_PANEL: &str = "tools";
/// The code of the command that opens the window of the libraries.
const KITS: &str = "kits";
/// The head of "Open libraries".
const KITS_HEAD: command::CommandHead = command::CommandHead {
    code: KITS,
    word: key!("cam-kits"),
    icon: IconId::MachiningKits,
    article: "machining/10-machines",
};
/// The code of the command that writes the programs of the active setup.
const WRITE: &str = "write";
/// The head of "Write programs".
const WRITE_HEAD: command::CommandHead = command::CommandHead {
    code: WRITE,
    word: key!("cam-write"),
    icon: IconId::MachiningProgram,
    article: "machining/04-program",
};
/// The place of the Machining's section in the contents of the help: after the Assembly's (4), the reading order.
const HELP_ORDER: u16 = 5;

/// The Machining workbench, as the program's list of built-in workbenches holds it.
#[derive(Debug)]
pub struct MachiningBench {
    id: WorkbenchId,
    help: SectionId,
    plan: PanelCode,
    tools: PanelCode,
    import: import_window::ImportWindow,
    libraries: library_window::LibraryWindow,
    menu: PlanMenu,
    section: OwnSection,
}

/// What a program cut over an old copy of its part does: a command alone never writes one, only the entry of the menu
/// that says so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OldCopy {
    /// It is refused, saying where it is asked for.
    Refused,
    /// It is written.
    Written,
}

impl OldCopy {
    /// Whether a program over the copy `old` says is old may be written.
    fn held(self, old: Option<Notice>) -> Result<(), qymcad_doc::Refusal> {
        match (self, old) {
            (OldCopy::Refused, Some(old)) => Err(section::told(&output::OutputSaid::OldCopy { why: old.phrase })),
            (OldCopy::Refused, None) | (OldCopy::Written, _) => Ok(()),
        }
    }
}

impl MachiningBench {
    /// The workbench.
    ///
    /// # Errors
    ///
    /// A code of the workbench, of its panel or of its help section that is no code: a fault of this crate's own
    /// data, said rather than panicked on.
    pub fn new() -> Result<MachiningBench, KitFault> {
        let id = bench_id(CODE)?;
        let help = SectionId::new(HELP_SECTION).ok_or(KitFault::Section { name: HELP_SECTION })?;
        let plan = PanelCode::new(PLAN_PANEL)?;
        let tools = PanelCode::new(TOOLS_PANEL)?;
        let section = OwnSection::new()?;
        let import = import_window::ImportWindow::new(&id)?;
        let libraries = library_window::LibraryWindow::new(&id)?;
        let menu = PlanMenu::new(&id)?;
        Ok(MachiningBench { id, help, plan, tools, import, libraries, menu, section })
    }

    /// What a command writes, read off the section by `make`: its files offered to a chooser, or
    /// why nothing is written, said.
    fn written(
        &self,
        view: &BenchView<'_>,
        make: impl FnOnce(&qymcad_cam::CamSection, output::Writing<'_>) -> Result<BenchAsk, qymcad_doc::Refusal>,
    ) -> BenchAsk {
        let asked = self.section.held_in(view.doc).and_then(|section| {
            let sides = view.doc.section(self.section.code());
            make(&section, output::Writing { words: view.words, sides, shelves: view.shelves })
        });
        asked.unwrap_or_else(|refusal| BenchAsk::Say(Notice::of(&refusal)))
    }

    /// Whose rows the plan shows.
    fn rows_of(&self) -> RowsOf<'_> {
        RowsOf { bench: &self.id, own: &self.section }
    }

    /// What of the plan is selected, when the section reads.
    fn picked(&self, view: &BenchView<'_>) -> PlanPicked {
        PlanPicked::of(view.selection.items(), &self.section)
    }

    /// What writes the program of the one thing selected: that of an operation into a file, those of a setup into a
    /// folder; `None` for nothing that is cut.
    fn picked_written(&self, view: &BenchView<'_>, old: OldCopy) -> Option<BenchAsk> {
        match self.picked(view).one()? {
            OnePicked::Part(_) => None,
            OnePicked::Setup(setup) => Some(self.setup_written(view, setup, old)),
            OnePicked::Row(row) => {
                let operation = menu::is_cut(row)?;
                Some(self.written(view, |section, writing| {
                    let file = output::file_of(section, operation, writing)?;
                    let op = section.operation(operation).map(|op| OperationEntry { id: operation, op });
                    let read = RowsRead::of(view, &self.rows_of(), section);
                    old.held(op.and_then(|op| read.old_copy(op))).map(|()| BenchAsk::Export(file))
                }))
            }
        }
    }

    /// What writes the programs of `setup` into a folder.
    fn setup_written(&self, view: &BenchView<'_>, setup: SetupId, old: OldCopy) -> BenchAsk {
        self.written(view, |section, writing| {
            let files = output::files_of(section, setup, writing)?;
            let read = RowsRead::of(view, &self.rows_of(), section);
            old.held(read.old_copy_in(setup)).map(|()| BenchAsk::ExportAll(files))
        })
    }

    /// What "Write programs" writes: the programs of the active setup into a folder.
    fn active_written(&self, view: &BenchView<'_>) -> BenchAsk {
        let section = match self.section.held_in(view.doc) {
            Ok(section) => section,
            Err(refusal) => return BenchAsk::Say(Notice::of(&refusal)),
        };
        match section.active_setup() {
            Some(active) => self.setup_written(view, active.id, OldCopy::Refused),
            None => BenchAsk::Say(Notice::of(&section::told(&output::OutputSaid::EmptySetup))),
        }
    }

    /// Everything the Machining registers: its panels, its tools, the operations of its section of the document and
    /// its section of the help.
    fn contribute(&self, reg: &mut Registrar) -> Result<(), KitFault> {
        for step in section::CamStep::ALL {
            reg.section_op(Arc::new(section::CamSectionOp::new(step, &self.section)?));
        }
        self.register_commands(reg)?;
        reg.panel(PanelSpec { key: self.plan.clone(), slot: PanelSlot::Left, title: builtin(key!("cam-plan-title")) });
        reg.panel(PanelSpec {
            key: self.tools.clone(),
            // in the place of the cards, after them: a second column on the left would narrow the view
            slot: PanelSlot::Cards,
            title: builtin(key!("cam-tools-title")),
        });
        reg.panel(PanelSpec {
            key: self.libraries.panel.clone(),
            slot: PanelSlot::Window(WindowRoom::Wide),
            title: builtin(key!("cam-kits-title")),
        });
        reg.panel(PanelSpec {
            key: self.import.panel.clone(),
            slot: PanelSlot::Window(WindowRoom::BesideView),
            title: builtin(key!("cam-import-title")),
        });
        reg.help(WorkbenchHelp {
            section: self.help.clone(),
            title: builtin(key!("help-section-machining")),
            order: HELP_ORDER,
        });
        Ok(())
    }

    /// The commands of the Machining in the order of its bar, those of a group together; a tool with its contract.
    fn register_commands(&self, reg: &mut Registrar) -> Result<(), KitFault> {
        let machine = machine_tool::MachineTool::new(&self.id, &self.section)?;
        reg.command(machine.command()?);
        reg.contract(machine.contract()?);
        reg.tool(Arc::new(machine));
        reg.command(self.import.command()?);
        let setup = setup_tool::SetupTool::new(&self.id, &self.section)?;
        reg.command(setup.command()?);
        reg.contract(setup.contract()?);
        reg.tool(Arc::new(setup));
        let manual = manual_tool::ManualTool::new(&self.id, &self.section)?;
        reg.command(manual.command()?);
        reg.contract(manual.contract()?);
        reg.tool(Arc::new(manual));
        for sort in cut_tool::CutTool::SORTS {
            let cut = cut_tool::CutTool::new(&self.id, &self.section, sort)?;
            reg.command(cut.command()?);
            reg.contract(cut.contract()?);
            reg.tool(Arc::new(cut));
        }
        for sort in engraves::LineSort::ALL {
            let engrave = engrave_tool::EngraveTool::new(&self.id, &self.section, sort)?;
            reg.command(engrave.command()?);
            reg.contract(engrave.contract()?);
            reg.tool(Arc::new(engrave));
        }
        let chamfer = chamfer_tool::ChamferTool::new(&self.id, &self.section)?;
        reg.command(chamfer.command()?);
        reg.contract(chamfer.contract()?);
        reg.tool(Arc::new(chamfer));
        let drill = drill_tool::DrillTool::new(&self.id, &self.section)?;
        reg.command(drill.command()?);
        reg.contract(drill.contract()?);
        reg.tool(Arc::new(drill));
        let find = find_tool::FindTool::new(&self.id, &self.section)?;
        reg.command(find.command()?);
        reg.contract(find.contract()?);
        reg.tool(Arc::new(find));
        let simulate = simulate_tool::SimulateTool::new(&self.id, &self.section)?;
        reg.command(simulate.command()?);
        reg.contract(simulate.contract()?);
        reg.tool(Arc::new(simulate));
        let write = BarCommand { head: WRITE_HEAD, hint: key!("cam-write-hint"), group: CamGroup::Output };
        reg.command(action_row(&self.id, &write)?);
        let open = BarCommand { head: KITS_HEAD, hint: key!("cam-kits-hint"), group: CamGroup::Library };
        reg.command(action_row(&self.id, &open)?);
        for command in menu::commands(&self.id)? {
            reg.command(command);
        }
        Ok(())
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
        self.contribute(reg).map_err(|fault| RegisterRefusal { cause: Notice::of(&fault) })
    }

    /// Never taking the window by itself: the Machining is worked in when it is the add-on chosen on the path bar, and
    /// offered in every other context.
    fn claims(&self, view: &BenchView<'_>) -> Claim {
        if view.add_on.is_some_and(|chosen| *chosen == self.id) { Claim::Active } else { Claim::Available }
    }

    /// "Bring part in" brings in what is selected or opens its window, "Open libraries" opens its
    /// window, "Write programs" writes the active setup, the commands on what is selected write and copy it; every
    /// other command of the Machining takes a tool.
    fn act(&self, action: &ActionCode, view: &BenchView<'_>, _origin: &qymcad_tool::Origin) -> ActOutcome {
        let ask = match action.as_str() {
            import_window::BRING_IN => match self.section.held_in(view.doc) {
                Ok(section) => self.import.asked(view, &section),
                Err(refusal) => Some(BenchAsk::Say(Notice::of(&refusal))),
            },
            KITS => Some(self.libraries.opened()),
            WRITE => Some(self.active_written(view)),
            menu::WRITE_PICKED => self.picked_written(view, OldCopy::Refused),
            menu::WRITE_COPIED => self.picked_written(view, OldCopy::Written),
            menu::DUPLICATE => self.menu.duplicated(&self.picked(view)),
            _ => None,
        };
        ActOutcome { asks: ask.into_iter().collect() }
    }

    /// THE MACHINE COMES FIRST: entered with none ever chosen - not for the project, not by the person before - the
    /// Machining asks for it, its tool in hand; the parts are brought onto its table after.
    fn entered(&self, view: &BenchView<'_>) -> Vec<BenchAsk> {
        let Ok(section) = self.section.held_in(view.doc) else { return Vec::new() };
        let from = kit::KitFrom::of_view(view, &self.section);
        let known = kit::kit_now(&section, from, view.settings).is_some();
        if known { Vec::new() } else { machine_tool::taken().into_iter().collect() }
    }

    /// Why a command is too early: no part brought in, no setup made, no operation to write ([`stage::early`]); a
    /// section that does not read is said by every command but the one of the files of the machines.
    fn lacks(&self, command: &qymcad_value::Code, view: &BenchView<'_>) -> Option<qymcad_doc::Refusal> {
        if command.as_str() == KITS {
            return None;
        }
        let section = match self.section.held_in(view.doc) {
            Ok(section) => section,
            Err(refusal) => return Some(refusal),
        };
        let one = self.picked(view).one();
        let takes = match command.as_str() {
            menu::DUPLICATE => matches!(one, Some(OnePicked::Setup(_) | OnePicked::Row(_))),
            menu::WRITE_PICKED | menu::WRITE_COPIED => match one {
                Some(OnePicked::Row(row)) => menu::is_cut(row).is_some(),
                Some(OnePicked::Setup(_)) => true,
                Some(OnePicked::Part(_)) | None => false,
            },
            other => return stage::early(other, &section),
        };
        (!takes).then(|| section::told(&stage::StageSaid::NotPicked))
    }

    /// The menu of what is selected in the plan ([`PlanMenu::over`]).
    fn view_menu(&self, view: &BenchView<'_>) -> Option<qymcad_tool::ViewMenu> {
        let section = self.section.held_in(view.doc).ok()?;
        let read = RowsRead::of(view, &self.rows_of(), &section);
        self.menu.over(&menu::MenuOver { section: &section, read, picked: &self.picked(view) })
    }

    /// The name of a setup, of an operation or the words of a manual step.
    fn laid_name(&self, item: qymcad_doc::LaidRef, view: &BenchView<'_>) -> Option<Phrase> {
        menu::name_shown(&*self.section.held_in(view.doc).ok()?, item)
    }

    fn laid_renamed(&self, named: &qymcad_tool::LaidNamed, view: &BenchView<'_>) -> Option<BenchAsk> {
        self.menu.renamed(&*self.section.held_in(view.doc).ok()?, named)
    }

    fn laid_deleted(&self, view: &BenchView<'_>) -> Vec<BenchAsk> {
        let Ok(section) = self.section.held_in(view.doc) else { return Vec::new() };
        self.menu.deleted(&section, &self.picked(view))
    }

    /// The Machining declares no card yet.
    fn card(&self, _card: &CardKey, _view: &BenchView<'_>) -> DeclaredCard {
        DeclaredCard { title: Phrase::new(key!("wb-machining")), rows: Vec::new() }
    }

    /// The plan of work: the parts brought in, each with its mark, or a word of what to do while there is none; the
    /// table of tools.
    fn panel(&self, panel: &PanelCode, view: &BenchView<'_>) -> DeclaredPanel {
        if *panel == self.plan {
            DeclaredPanel { rows: plan::rows(view, &self.id, &self.section) }
        } else if *panel == self.tools {
            DeclaredPanel { rows: tool_table::rows(view, &self.section) }
        } else if *panel == self.libraries.panel || *panel == self.import.panel {
            let rows = match self.section.held_in(view.doc) {
                Ok(section) if *panel == self.import.panel => self.import.rows(view, &section),
                Ok(section) => self.libraries.rows(view, &section),
                Err(refusal) => vec![qymcad_tool::UiRow::Say(Notice::of(&refusal))],
            };
            DeclaredPanel { rows }
        } else {
            DeclaredPanel { rows: Vec::new() }
        }
    }

    /// The button of the row of a setup makes it the active one, a double click on a row of the plan reopens its tool,
    /// a row let go on another is carried there; the button of the row of a tool updates it from its library, its cross
    /// takes it out of the table.
    fn ui_event(&self, event: &UiEvent, view: &BenchView<'_>) -> ActOutcome {
        if let Some(asks) = self.libraries.event(event, view, &self.id) {
            return ActOutcome { asks };
        }
        let held = || self.section.held_in(view.doc).ok();
        if let Some(ask) = held().and_then(|section| sketch_rows::event(event, view, &section)) {
            return ActOutcome { asks: vec![ask] };
        }
        if let Some(asks) = held().and_then(|section| self.import.event(event, view, &section)) {
            return ActOutcome { asks };
        }
        let ask = match event {
            UiEvent::ListPressed(picked) => tool_table::update_asked(&self.id, picked)
                .or_else(|| plan::setup_activated(&*held()?, &self.id, picked)),
            UiEvent::ListDeleted(picked) => tool_table::remove_asked(&self.id, picked),
            UiEvent::ListOpened(picked) => plan::record_opened(picked),
            UiEvent::ListCarried(carry) => held().and_then(|section| named::carried(&self.id, &section, carry)),
            UiEvent::ListPicked(_)
            | UiEvent::ListChosen(_)
            | UiEvent::ListCarriedOut(_)
            | UiEvent::ListTicked(_)
            | UiEvent::Button(_)
            | UiEvent::ChoiceMade(_)
            | UiEvent::Toggled(_)
            | UiEvent::Renamed(_)
            | UiEvent::TextGiven(_) => None,
            UiEvent::Numbered(numbered) => tool_table::number_asked(&self.id, numbered),
        };
        ActOutcome { asks: ask.into_iter().collect() }
    }

    /// The CAD stands aside while the Machining is worked in: it shows what it lays itself.
    fn outlines(&self, view: &BenchView<'_>) -> qymcad_scene::HelperOutlines {
        let ours = self.claims(view) == Claim::Active;
        let cad = if ours { qymcad_scene::CadBodies::Aside } else { qymcad_scene::CadBodies::Shown };
        qymcad_scene::HelperOutlines { cad, ..qymcad_scene::HelperOutlines::default() }
    }

    /// The sketches of the parts brought in, standing on their copies while the CAD stands aside, so their curves are
    /// seen and picked by any operation; each hidden by its tick, as one an operation of the CAD is made of is.
    fn looks(&self, view: &BenchView<'_>) -> Vec<qymcad_scene::ItemLook> {
        if self.claims(view) != Claim::Active {
            return Vec::new();
        }
        self.section.held_in(view.doc).map(|section| sketch_rows::looks(view, &section)).unwrap_or_default()
    }

    /// The copies of the parts brought in and the table under them, in place of the CAD; nothing while the CAD is
    /// worked in.
    fn laid(&self, view: &BenchView<'_>) -> qymcad_tool::BenchLaid {
        if self.claims(view) == Claim::Active {
            laid::laid(view, &self.section)
        } else {
            qymcad_tool::BenchLaid::default()
        }
    }

    /// The stock and the zero of every setup, laid over the copies; nothing while the CAD stands.
    fn layouts(&self, view: &BenchView<'_>, over: &ViewOver<'_>) -> Vec<Arc<dyn ViewLayout>> {
        let laid =
            (self.claims(view) == Claim::Active).then(|| marks::SetupMarks::lay(view, over, &self.section)).flatten();
        laid.map(|laid| -> Arc<dyn ViewLayout> { Arc::new(laid) }).into_iter().collect()
    }

    /// A part brought in whose source changed in the CAD, or is gone from it; an engraving whose sketch changed.
    fn after_rebuild(&self, view: &BenchView<'_>, shapes: &dyn qymcad_tool::ShapeDoor) -> Vec<qymcad_tool::Watched> {
        plan::watched(view, &self.section, shapes)
    }

    /// The parts brought in, kept in the Machining's own section of the document.
    fn section(&self) -> SectionUse {
        SectionUse::Own(self.section.key().clone())
    }

    /// The parts brought in, the setups, the operations and the manual steps the section holds; none for bytes that do
    /// not read.
    fn section_records(&self, section: &qymcad_doc::Section) -> u32 {
        self.section.held(section).map_or(0, |held| {
            let count = held.parts().count() + held.setups().count() + held.rows().count();
            qymcad_value::count32(count)
        })
    }
}
